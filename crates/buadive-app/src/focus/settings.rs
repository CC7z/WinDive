//! Short-lived settings surface. Only the fragment-bearing browser tab can call the API.
use super::*;
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, State},
    http::{HeaderMap, StatusCode},
    response::Html,
    routing::{get, post},
};
use buadive_agent::background::focus::ModelProfile;
use ring::rand::{SecureRandom, SystemRandom};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use tokio::sync::Mutex;

struct Account {
    provider: String,
    key: String,
    routes: FreePool,
}

#[derive(Clone)]
pub(super) struct Settings {
    pub local: Arc<Mutex<Local>>,
    pool: Arc<RwLock<FreePool>>,
    initial: FreePool,
    accounts: Arc<Mutex<BTreeMap<String, Account>>>,
    generation: Arc<std::sync::atomic::AtomicU64>,
}

#[derive(serde::Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
enum Change {
    Read,
    Fact {
        name: String,
        value: Option<String>,
    },
    Profile {
        name: String,
        provider: String,
        key: String,
        models: Vec<String>,
        unbilled: bool,
    },
    Remove {
        name: String,
    },
}

impl Settings {
    pub fn new(local: Local, initial: FreePool) -> Self {
        Self {
            local: Arc::new(Mutex::new(local)),
            pool: Arc::new(RwLock::new(initial.clone())),
            initial,
            accounts: Default::default(),
            generation: Default::default(),
        }
    }
    pub fn snapshot(&self) -> FreePool {
        self.pool.read().clone()
    }

    async fn change(&self, edit: Change) -> Result<Value> {
        let local = self
            .local
            .try_lock()
            .map_err(|_| anyhow::anyhow!("Görev sürüyor. Bitince tekrar dene."))?;
        let mut accounts = self.accounts.lock().await;
        match edit {
            Change::Read => {}
            Change::Fact { name, value } => local.change_fact(&name, value.as_deref())?,
            Change::Remove { name } => {
                local.change_profile(name.clone(), None)?;
                accounts.remove(&name);
            }
            Change::Profile {
                name,
                provider,
                key,
                models,
                unbilled,
            } => {
                let name = name.trim().to_owned();
                anyhow::ensure!(
                    (1..=48).contains(&name.chars().count())
                        && !name.starts_with("AQ.")
                        && !name.starts_with("AIza")
                        && !name.starts_with("sk-"),
                    "Geçersiz API kaydı."
                );
                let key = if key.is_empty() {
                    accounts
                        .get(&name)
                        .filter(|a| a.provider == provider)
                        .map(|a| a.key.clone())
                        .unwrap_or_default()
                } else {
                    key.trim().to_owned()
                };
                anyhow::ensure!(
                    !key.is_empty()
                        && key.len() <= 1024
                        && key.bytes().all(|b| b.is_ascii_graphic()),
                    "API anahtarını gir."
                );
                anyhow::ensure!(
                    name != key
                        && !models.contains(&key)
                        && models.iter().all(|m| !m.starts_with("AQ.")
                            && !m.starts_with("AIza")
                            && !m.starts_with("sk-")),
                    "Anahtarı yalnızca gizli alana gir."
                );
                anyhow::ensure!(
                    !accounts.iter().any(|(id, a)| id != &name && a.key == key),
                    "Bu anahtar zaten etkin. Model seçimini listeden düzenle."
                );
                let routes = FreePool::account(&provider, &key, &models, unbilled)?;
                local.change_profile(
                    name.clone(),
                    Some(ModelProfile {
                        provider: provider.clone(),
                        models,
                    }),
                )?;
                accounts.insert(
                    name,
                    Account {
                        key,
                        provider,
                        routes,
                    },
                );
            }
        }
        let mut pool = self.initial.clone();
        for a in accounts.values() {
            pool.extend(&a.routes);
        }
        let (facts, profiles) = local.settings()?;
        let response = json!({"facts":facts,"profiles":profiles,"active":accounts.keys().collect::<Vec<_>>(),"count":pool.len(),"initial":self.initial.len()});
        *self.pool.write() = pool;
        Ok(response)
    }

    pub async fn serve(&self) -> Result<(String, tokio::task::JoinHandle<()>)> {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let host = listener.local_addr()?.to_string();
        let mut bytes = [0u8; 32];
        SystemRandom::new()
            .fill(&mut bytes)
            .map_err(|_| anyhow::anyhow!("Oturum oluşturulamadı"))?;
        let token = bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();
        let url = format!("http://{host}/#{token}");
        let session = Session {
            settings: self.clone(),
            host,
            token,
            generation: self.generation.fetch_add(1, Ordering::AcqRel) + 1,
            expires: std::time::Instant::now() + Duration::from_secs(900),
        };
        let app = Router::new()
            .route("/", get(page))
            .route(
                "/wolf",
                get(|| async {
                    let png = include_bytes!(concat!(env!("OUT_DIR"), "/wolf-128.png"));
                    ([("content-type", "image/png")], png.as_slice())
                }),
            )
            .route("/api", post(handle))
            .layer(DefaultBodyLimit::max(32768))
            .with_state(Arc::new(session));
        let task = tokio::spawn(async move {
            let server = axum::serve(listener, app);
            let _ = tokio::time::timeout(
                Duration::from_secs(900),
                std::future::IntoFuture::into_future(server),
            )
            .await;
        });
        Ok((url, task))
    }
}

async fn page() -> impl axum::response::IntoResponse {
    let policy = concat!(
        "default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; ",
        "img-src 'self'; connect-src 'self'; frame-ancestors 'none'; form-action 'none'; base-uri 'none'"
    );
    (
        [
            ("cache-control", "no-store"),
            ("referrer-policy", "no-referrer"),
            ("content-security-policy", policy),
        ],
        Html(include_str!("settings.html")),
    )
}

struct Session {
    settings: Settings,
    host: String,
    token: String,
    generation: u64,
    expires: std::time::Instant,
}

async fn handle(
    State(session): State<Arc<Session>>,
    headers: HeaderMap,
    Json(edit): Json<Change>,
) -> Result<([(&'static str, &'static str); 1], Json<Value>), StatusCode> {
    let Session {
        settings,
        host,
        token,
        generation,
        expires,
    } = session.as_ref();
    if std::time::Instant::now() >= *expires
        || settings.generation.load(Ordering::Acquire) != *generation
        || headers.get("host").is_none_or(|v| v != host.as_str())
        || headers
            .get("origin")
            .is_none_or(|v| v != format!("http://{host}").as_str())
        || headers.get("x-boru").is_none_or(|v| v != token.as_str())
    {
        return Err(StatusCode::FORBIDDEN);
    }
    let result = settings
        .change(edit)
        .await
        .unwrap_or_else(|e| json!({"error":e.to_string()}));
    Ok(([("cache-control", "no-store")], Json(result)))
}

#[cfg(test)]
#[tokio::test]
async fn settings_reject_unauthenticated_changes() -> Result<()> {
    let panel = Settings::new(Local::open()?, FreePool::new(|_| String::new()));
    let (url, task) = panel.serve().await?;
    let (base, token) = url.split_once("/#").unwrap();
    let client = reqwest::Client::builder().no_proxy().build()?;
    for (origin, key) in [(base, "invalid"), ("http://example.org", token)] {
        let response = client
            .post(format!("{base}/api"))
            .header("Origin", origin)
            .header("x-boru", key)
            .json(&json!({"action":"read"}))
            .send()
            .await?;
        assert_eq!(response.status(), StatusCode::FORBIDDEN);
    }
    task.abort();
    Ok(())
}
