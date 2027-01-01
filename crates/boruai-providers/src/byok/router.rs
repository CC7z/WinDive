//! Local routing for explicitly configured cloud accounts. No LLM runs here.
use super::*;
use std::sync::{LazyLock, Mutex as Lock};

#[derive(Clone)]
struct Route {
    account: u64,
    fallback: bool,
    provider: &'static str,
    model: String,
    vision: bool,
    strong: bool,
    api: ByokConfig,
}

#[derive(Default)]
struct Metric {
    first_ms: Option<u64>,
    failures: u32,
    until: Option<Instant>,
}

#[derive(Default)]
struct Router {
    used: usize,
    stats: HashMap<(u64, &'static str, String), Metric>,
}

// Shared even by short-lived callers (connection tests and compaction).
// A route is consent for one origin. Do not redirect transcripts, images or keys.
static TRANSPORT: LazyLock<WarmByokClient> =
    LazyLock::new(|| WarmByokClient::build(STREAM_IDLE_TIMEOUT, reqwest::redirect::Policy::none()));
static ROUTER: LazyLock<Lock<Router>> = LazyLock::new(Default::default);

fn routes(get: impl Fn(&str) -> String) -> Vec<Route> {
    let paid = get("BORU_ALLOW_PAID") == "1";
    let mut routes = Vec::new();
    for (provider, url) in [
        ("GEMINI", "https://generativelanguage.googleapis.com"),
        ("OPENROUTER", "https://openrouter.ai/api/v1"),
        ("NVIDIA", "https://integrate.api.nvidia.com/v1"),
        ("XAI", "https://api.x.ai/v1"),
    ] {
        let var = |suffix: &str| get(&format!("BORU_{provider}_{suffix}"));
        let key = var("KEY");
        if key.trim().is_empty() {
            continue;
        }
        for strong in [false, true] {
            let model = var(if strong { "STRONG_MODEL" } else { "MODEL" });
            let model = model.trim();
            if model.is_empty()
                || !model
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"._-/:".contains(&c))
            {
                continue;
            }
            let gemini = provider == "GEMINI";
            if gemini && (model.contains('/') || model.contains(':')) {
                continue;
            }
            let free = match provider {
                "OPENROUTER" => model.ends_with(":free") || model == "openrouter/free",
                // Only for a project whose billing has been disabled by its owner.
                "GEMINI" => var("UNBILLED") == "1",
                _ => false,
            };
            if !paid && !free {
                continue;
            }
            let mut api = ByokConfig::default();
            if gemini {
                api.gemini_api_key = key.clone();
                api.gemini_base_url = url.into();
            } else {
                api.openai_api_key = key.clone();
                api.openai_base_url = url.into();
            }
            let vision = var(if strong { "STRONG_VISION" } else { "VISION" }) == "1";
            routes.push(Route {
                account: 0,
                fallback: false,
                provider,
                model: model.into(),
                vision,
                strong,
                api,
            });
        }
    }
    routes
}

fn configured() -> Vec<Route> {
    routes(|key| std::env::var(key).unwrap_or_default())
}

fn limit() -> usize {
    std::env::var("BORU_REQUEST_LIMIT").map_or(100, |s| s.parse().unwrap_or(0))
}

impl Router {
    fn rank(&self, candidates: &mut Vec<Route>, vision: bool, complex: bool) {
        let now = Instant::now();
        let stat = |r: &Route| self.stats.get(&(r.account, r.provider, r.model.clone()));
        candidates.retain(|r| {
            (!vision || r.vision) && !stat(r).and_then(|m| m.until).is_some_and(|t| now < t)
        });
        candidates.sort_by_key(|r| {
            let m = stat(r);
            let latency = m.and_then(|m| m.first_ms).unwrap_or(1200);
            let penalty = m.map_or(0, |m| u64::from(m.failures) * 1000);
            (r.fallback, r.strong != complex, latency + penalty)
        });
    }

    fn reserve(&mut self, limit: usize) -> Result<usize> {
        anyhow::ensure!(
            self.used < limit,
            "BörüAI router request limit reached ({limit})"
        );
        self.used += 1;
        Ok(self.used)
    }

    fn record(&mut self, route: &Route, latency: u64, error: Option<&str>) {
        let stat = self
            .stats
            .entry((route.account, route.provider, route.model.clone()))
            .or_default();
        if let Some(error) = error {
            stat.failures = (stat.failures + 1).min(5);
            let secs = if error.starts_with("HTTP 429") {
                60
            } else if error.starts_with("HTTP 401") || error.starts_with("HTTP 403") {
                300
            } else {
                5 * u64::from(stat.failures)
            };
            stat.until = Some(Instant::now() + Duration::from_secs(secs));
        } else {
            stat.first_ms = Some(stat.first_ms.map_or(latency, |old| (old * 3 + latency) / 4));
            stat.failures = 0;
            stat.until = None;
        }
    }
}

impl WarmByokClient {
    pub(super) async fn route_turn(
        &self,
        req: &TurnRequest,
        history: &[(String, String)],
        session: &str,
        output: Option<&mpsc::UnboundedSender<TurnDelta>>,
    ) -> Result<(String, String)> {
        self.try_routes(
            configured(),
            req,
            history,
            session,
            output,
            &ROUTER,
            limit(),
        )
        .await
    }

    async fn try_routes(
        &self,
        mut candidates: Vec<Route>,
        req: &TurnRequest,
        history: &[(String, String)],
        session: &str,
        output: Option<&mpsc::UnboundedSender<TurnDelta>>,
        state: &Lock<Router>,
        limit: usize,
    ) -> Result<(String, String)> {
        let complex = req.prefer_strong
            || matches!(req.effort, ReasoningEffort::High | ReasoningEffort::XHigh);
        state
            .lock()
            .unwrap()
            .rank(&mut candidates, !req.images.is_empty(), complex);
        anyhow::ensure!(
            !candidates.is_empty(),
            "BörüAI: no eligible cloud route. Check BORU_* keys, models, vision flags, budget and cooldown."
        );
        let mut errors = Vec::new();
        for route in candidates {
            let used = state.lock().unwrap().reserve(limit)?;
            let mut turn = req.clone();
            turn.model.clone_from(&route.model);
            let start = Instant::now();
            let (tx, mut rx) = mpsc::unbounded_channel();
            let ask = async {
                if route.provider == "GEMINI" {
                    TRANSPORT
                        .send_gemini(&route.api, &turn, history, Some(&tx))
                        .await
                } else {
                    TRANSPORT
                        .send_openai(&route.api, &turn, history, session, Some(&tx))
                        .await
                }
            };
            let timeout = tokio::time::sleep(Duration::from_secs(if complex { 20 } else { 8 }));
            tokio::pin!(ask, timeout);
            let mut first = None;
            let mut acted = false;
            let mut forward = |d: TurnDelta| {
                if let TurnDelta::Text(ref text) = d {
                    acted |= !text.is_empty();
                }
                if let Some(out) = output {
                    let _ = out.send(d);
                }
            };
            let result = loop {
                tokio::select! {
                    biased;
                    Some(d) = rx.recv() => {
                        first.get_or_insert(start.elapsed());
                        forward(d);
                    }
                    answer = &mut ask => {
                        while let Ok(d) = rx.try_recv() { forward(d); }
                        break answer;
                    }
                    _ = &mut timeout, if first.is_none() => break Err(anyhow!("no first token")),
                }
            };
            let latency = first.unwrap_or_else(|| start.elapsed()).as_millis() as u64;
            let result = result.and_then(|pair| {
                anyhow::ensure!(!pair.0.trim().is_empty(), "empty reply");
                Ok(pair)
            });
            let reason = result.as_ref().err().map(ToString::to_string);
            state
                .lock()
                .unwrap()
                .record(&route, latency, reason.as_deref());
            let id = format!("{} / {}", route.provider, route.model);
            if result.is_ok() {
                let note = format!(
                    "BörüAI → {id} · {latency} ms · {used}/{limit} requests · {} fallback(s)",
                    errors.len()
                );
                *self.handover.lock().unwrap() = Some(note);
                return result;
            }
            // Never replay a streamed action on a second provider.
            if acted {
                return result;
            }
            errors.push(format!("{id}: {}", reason.unwrap_or_default()));
        }
        Err(anyhow!("BörüAI: {}", errors.join(" | ")))
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{gemini_server, openai_turn, spawn_mock_http};
    use super::*;

    fn pool(paid: bool) -> Vec<Route> {
        routes(|key| {
            match key {
                "BORU_GEMINI_KEY" | "BORU_OPENROUTER_KEY" | "BORU_XAI_KEY" | "BORU_NVIDIA_KEY" => {
                    "test"
                }
                "BORU_GEMINI_UNBILLED" | "BORU_GEMINI_VISION" => "1",
                "BORU_GEMINI_MODEL" => "gemini-test",
                "BORU_OPENROUTER_MODEL" => "org/test:free",
                "BORU_XAI_STRONG_MODEL" => "grok-test",
                "BORU_NVIDIA_MODEL" => "vendor/nim-test",
                "BORU_ALLOW_PAID" if paid => "1",
                _ => "",
            }
            .into()
        })
    }

    #[test]
    fn cost_vision_complexity_and_live_latency() {
        let mut r = Router::default();
        let mut free = pool(false);
        assert_eq!(free.len(), 2);
        r.record(&free[0], 930, None);
        r.record(&free[1], 230, None);
        r.rank(&mut free, false, false);
        assert_eq!(free[0].provider, "OPENROUTER");
        r.rank(&mut free, true, false);
        assert_eq!(free.len(), 1);
        assert_eq!(free[0].provider, "GEMINI");
        let mut paid = pool(true);
        assert_eq!(paid.len(), 4);
        r.rank(&mut paid, false, true);
        assert_eq!(paid[0].provider, "XAI");
        assert!(r.reserve(0).is_err());
        assert_eq!(r.reserve(1).unwrap(), 1);
        assert!(r.reserve(1).is_err());
        assert!(routes(|_| String::new()).is_empty());
    }

    #[tokio::test]
    async fn quota_switches_vendor_without_leaking_keys_or_losing_history() {
        let (mut google, seen) = gemini_server(|_| Some(("429 Too Many Requests", "{}"))).await;
        google.gemini_free_key = false;
        let reply = r#"{"choices":[{"message":{"content":"ok"}}]}"#;
        let (base, server) = spawn_mock_http(vec![("application/json", reply.into())]).await;
        let (other, req) = openai_turn(base);
        let mut choices = pool(false);
        choices[0].api = google;
        choices[1].api = other;
        let state = Lock::new(Router::default());
        let client = WarmByokClient::new();
        let past = [("previous turn".into(), "done".into())];
        let answer = client
            .try_routes(choices, &req, &past, "test", None, &state, 2)
            .await
            .unwrap();
        assert_eq!(answer.0, "ok");
        let request = server.await.unwrap().remove(0);
        assert!(request.contains("previous turn") && request.contains("org/test:free"));
        assert!(request.contains("Bearer sk-test") && !request.contains("AIza-test"));
        let google = seen.lock().await;
        assert_eq!(google.len(), 1);
        assert!(!google[0].1.contains("sk-test"));
        let mut next = pool(false);
        let mut r = state.lock().unwrap();
        r.rank(&mut next, false, false);
        assert_eq!(next.len(), 1);
        assert_eq!(next[0].provider, "OPENROUTER");
        assert!(r.reserve(2).is_err());
    }

    #[tokio::test]
    async fn broken_stream_after_text_cannot_replay_an_action() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let (api, req) = openai_turn(format!("http://{}", listener.local_addr().unwrap()));
        let server = tokio::spawn(async move {
            let (mut sock, _) = listener.accept().await.unwrap();
            sock.read(&mut [0; 4096]).await.unwrap();
            sock.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: 999\r\n\r\ndata: {\"choices\":[{\"delta\":{\"content\":\"action\"}}]}\n\n").await.unwrap();
            sock.shutdown().await.unwrap();
        });
        let mut choices = pool(false);
        choices.swap(0, 1);
        choices[0].api = api;
        choices[1].api.gemini_base_url = "http://127.0.0.1:1".into();
        let state = Lock::new(Router::default());
        let (tx, mut output) = mpsc::unbounded_channel();
        let result = WarmByokClient::new()
            .try_routes(choices, &req, &[], "test", Some(&tx), &state, 2)
            .await;
        server.await.unwrap();
        assert!(result.is_err());
        assert!(matches!(output.try_recv(), Ok(TurnDelta::Text(t)) if t == "action"));
        assert_eq!(state.lock().unwrap().used, 1);
    }

    #[test]
    fn selection_benchmark() {
        let r = Router::default();
        let mut times = Vec::new();
        for _ in 0..1000 {
            let start = Instant::now();
            let mut candidates = pool(true);
            r.rank(&mut candidates, false, true);
            times.push(start.elapsed().as_nanos());
            assert_eq!(candidates[0].provider, "XAI");
        }
        times.sort_unstable();
        println!(
            "4 profiles / 1000 local selections: p50={} ns p95={} ns",
            times[499], times[949]
        );
    }
}

/// A snapshot made once per panel session. Never inherit paid-mode consent.
#[derive(Clone)]
pub struct FreePool(Vec<Route>);

impl FreePool {
    pub fn new(get: impl Fn(&str) -> String) -> Self {
        let mut free = routes(|key| match key {
            "BORU_ALLOW_PAID" => String::new(),
            "BORU_OPENROUTER_MODEL" => {
                let id = get(key);
                if id.is_empty() {
                    "openrouter/free".into()
                } else {
                    id
                }
            }
            _ => get(key),
        });
        free.retain(|r| {
            r.provider == "GEMINI"
                || (r.provider == "OPENROUTER"
                    && (r.model == "openrouter/free"
                        || r.model.strip_suffix(":free").is_some_and(|m| {
                            !m.contains(':')
                                && m.split('/').count() == 2
                                && m.split('/').all(|s| !s.is_empty() && !s.starts_with('.'))
                        })))
        });
        Self(free)
    }

    /// First choice for short prompts, second for complex ones, then fallbacks.
    pub fn account(provider: &str, key: &str, models: &[String], unbilled: bool) -> Result<Self> {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let account = NEXT.fetch_add(1, Ordering::Relaxed);
        anyhow::ensure!(
            matches!(provider, "GEMINI" | "OPENROUTER") && (1..=24).contains(&models.len()),
            "Sağlayıcı veya model sayısı geçersiz."
        );
        let mut result = Vec::new();
        for (index, model) in models.iter().enumerate() {
            anyhow::ensure!(
                !model.is_empty() && model.len() <= 128 && !models[..index].contains(model),
                "Geçersiz veya tekrarlanan model."
            );
            let prefix = format!("BORU_{provider}_");
            let single = Self::new(|name| match name.strip_prefix(&prefix) {
                Some("KEY") => key.into(),
                Some("UNBILLED") if unbilled => "1".into(),
                Some("MODEL") => model.clone(),
                _ => String::new(),
            });
            let mut route = single
                .0
                .into_iter()
                .next()
                .ok_or_else(|| anyhow!("Ücretsiz model veya faturalandırma onayı gerekli."))?;
            route.account = account;
            route.strong = index == 1;
            route.fallback = index >= 2;
            result.push(route);
        }
        Ok(Self(result))
    }

    pub fn extend(&mut self, other: &Self) {
        self.0.extend_from_slice(&other.0);
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub async fn ask(
        &self,
        prompt: &str,
        out: &mpsc::UnboundedSender<TurnDelta>,
    ) -> Result<String> {
        anyhow::ensure!(
            !self.is_empty(),
            "Ücretsiz API ayarlanmadı. Yerel komutlar için yardım yaz."
        );
        let words = prompt.split_whitespace().count();
        let lower = prompt.to_lowercase();
        let req = TurnRequest {
            prompt: prompt.into(), model: String::new(), images: vec![],
            system_prompt: concat!(
                "BörüAI Windows panelinin sohbet bileşenisin. Kısa ve doğrudan Türkçe yanıt ver. ",
                "Panel kurulu uygulamaları ve Steam oyunlarını yerel olarak başlatabilir, not alabilir, ",
                "hesap yapabilir ve kaydedilmiş görevleri çalıştırabilir. Bu mesaj sohbet aşamasına geldi. ",
                "İşlem sonucu veya ekran verisi almadın. Bir işlemi yaptığını veya uygulamanın kurulu olduğunu varsayma. ",
                "Uygulama açılması istenirse tam adını sor veya 'CapCut aç' gibi bir panel komutu öner. ",
                "BörüAI'ın bilgisayara erişimi olmadığını söyleme. Desteklenmeyen işlemlerde sınırı açıkça belirt."
            ).into(),
            effort: ReasoningEffort::Low, codex_fast:false, new_session:true,
            prefer_strong: words > 40 || ["analiz et","karşılaştır","ayrıntılı","kod yaz","planla"].iter().any(|s| lower.contains(s)),
        };
        TRANSPORT
            .try_routes(
                self.0.clone(),
                &req,
                &[],
                "boru-focus",
                Some(out),
                &ROUTER,
                limit(),
            )
            .await
            .map(|r| r.0)
            .map_err(|_| {
                anyhow!("Ücretsiz model yanıt vermedi. Anahtar, kota ve bağlantıyı kontrol et.")
            })
    }
}

#[test]
fn focus_never_inherits_paid_overrides() {
    for (model, allowed) in [
        ("openrouter/free", 1),
        ("test/model:free", 1),
        ("test/model:paid:free", 0),
        ("openrouter/auto", 0),
    ] {
        let pool = FreePool::new(|k| {
            match k {
                "BORU_ALLOW_PAID" => "1",
                "BORU_OPENROUTER_MODEL" => model,
                k if k.ends_with("_KEY") => "fake",
                k if k.ends_with("_MODEL") => "paid",
                _ => "",
            }
            .into()
        });
        assert_eq!(pool.len(), allowed);
    }
}

#[test]
fn independent_panel_accounts() {
    let models = [
        "gemini-4-hydrogen".into(),
        "gemini-3.8-flash".into(),
        "custom".into(),
    ];
    assert!(FreePool::account("GEMINI", "fake", &models, false).is_err());
    assert!(FreePool::account("OPENROUTER", "fake", &models, true).is_err());
    let mut pool = FreePool::account("GEMINI", "first", &models, true).unwrap();
    pool.extend(&FreePool::account("GEMINI", "second", &models[..1], true).unwrap());
    let mut router = Router::default();
    router.record(&pool.0[0], 0, Some("HTTP 429"));
    router.rank(&mut pool.0, false, true);
    assert_eq!(pool.len(), 3);
    assert_eq!(pool.0[0].model, models[1]);
    assert_eq!(pool.0[1].api.gemini_api_key, "second");
    assert_eq!(pool.0[2].model, "custom");
}
