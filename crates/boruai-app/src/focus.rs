//! Low-latency panel. This path never starts the foreground agent loop.
use super::*;
use boruai_agent::background::focus::{Local, Preview};
use boruai_core::{SpeechModel, turkish};
use boruai_providers::{TurnDelta, byok::FreePool};
use std::sync::atomic::Ordering;
use tokio::{runtime::Runtime, sync::mpsc};

#[cfg(any(windows, test))]
mod settings;

#[derive(Default, clap::Args)]
pub struct Options {
    /// Run commands in order without opening the panel.
    #[arg(long, action=clap::ArgAction::Append)]
    pub ask: Vec<String>,
    /// Read the session credentials from stdin instead of the environment.
    #[arg(long)]
    pub keys_stdin: bool,
}

const HELP: &str = "BörüAI  ·  Komutlar\nSteam ve Discord aç  ·  Not al süt\nHatırla adım: Deniz  ·  Hatırlat adım\nKayda başla sabah  ·  Kaydı bitir\nGörev sabah  ·  Hareket öğren sabah\nBu ne?  ·  Dur  ·  Uyandırmayı öğret  ·  API durumu  ·  Ayarlar";

pub fn run(rt: Runtime, opts: Options) -> Result<()> {
    let pool = if opts.keys_stdin {
        let map: std::collections::HashMap<String, String> =
            serde_json::from_reader(std::io::stdin().lock())?;
        FreePool::new(|k| map.get(k).cloned().unwrap_or_default())
    } else {
        FreePool::new(|k| std::env::var(k).unwrap_or_default())
    };
    let mut local = Local::open()?;
    if !opts.ask.is_empty() {
        let (send, _) = mpsc::unbounded_channel();
        for raw in opts.ask {
            let started = std::time::Instant::now();
            let answer = rt.block_on(command(
                &mut local,
                &pool,
                &raw,
                Preview::default(),
                &send,
                None,
            ))?;
            println!("{answer}");
            eprintln!("{} µs", started.elapsed().as_micros());
        }
        return Ok(());
    }
    #[cfg(not(windows))]
    anyhow::bail!("Üst panel Windows içindir. Komut satırında focus --ask kullan.");
    #[cfg(windows)]
    panel(rt, pool, local)
}

type Output = mpsc::UnboundedSender<TurnDelta>;

async fn command(
    local: &mut Local,
    pool: &FreePool,
    raw: &str,
    preview: Preview,
    send: &Output,
    ui: Option<&notch::NotchShared>,
) -> Result<String> {
    let text = turkish::addressed(raw).unwrap_or(raw).trim();
    let key = text
        .trim_end_matches(['.', '!', '?'])
        .replace('İ', "i")
        .to_lowercase();
    if turkish::is_stop(text) {
        return Ok("Durduruldu.".into());
    }
    match key.as_str() {
        "yardım" | "yardim" | "komutlar" => return Ok(HELP.into()),
        "ayarlar" | "ayarları aç" | "hafıza ayarları" => {
            let ui = ui.ok_or_else(|| anyhow::anyhow!("Paneli aç."))?;
            ui.open_companion.store(true, Ordering::Release);
            return Ok("Ayarlar açılıyor…".into());
        }
        "api durumu" => return Ok(format!("{} ücretsiz model tanımlı.", pool.len())),
        "ses durumu" => {
            let state = ui.map(|s| s.voice.ui_state()).unwrap_or_default();
            return Ok(if state.monitoring {
                "BörüAI dinlemeye hazır."
            } else if state.ready {
                "Mikrofon kapalı veya kullanılamıyor."
            } else {
                "Türkçe tanıma için ses kur yaz."
            }
            .into());
        }
        "börü öğret" | "uyandırmayı öğret" => {
            let ui = ui.ok_or_else(|| anyhow::anyhow!("Paneli aç."))?;
            anyhow::ensure!(ui.voice.ui_state().monitoring, "Önce mikrofonu aç.");
            ui.hub.train_wake.store(true, Ordering::Release);
            return Ok("Aralarda birer saniye bekleyerek üç kez Börü de.".into());
        }
        "ses kur" => {
            if boruai_voice::panel::portable_dir().is_some() {
                return Ok("Türkçe tanıma pakete dahil. Mikrofon için ses durumu yaz.".into());
            }
            let dir = install::folder()?;
            let mut last = 0;
            install::download(&dir, SpeechModel::WhisperTurkish, |n| {
                if n / 5 > last {
                    last = n / 5;
                    let _ = send.send(TurnDelta::Text(format!(" %{n}")));
                }
            })
            .await
            .map_err(|_| {
                anyhow::anyhow!(
                    "Ses paketi indirilemedi. Bağlantını kontrol edip ses kur komutunu tekrarla."
                )
            })?;
            if let Some(ui) = ui {
                ui.voice.reload(ui.config.read().voice.clone());
            }
            return Ok("Türkçe ses paketi kuruldu.".into());
        }
        _ => {}
    }
    #[cfg(windows)]
    let launch = AppCatalog::panel_launch_request(text);
    #[cfg(not(windows))]
    let launch = false;
    // Preserve structured local commands such as "not al Steam aç".
    if !(launch && boruai_agent::background::prefixed(text)) {
        if let Some(out) = local.handle(text, preview).await? {
            return Ok(out);
        }
    }
    #[cfg(windows)]
    if launch || text.len() <= 256 {
        let request = text.to_string();
        if let Some(answer) = tokio::task::spawn_blocking(move || {
            panel_apps().panel_launch(&request)
        }).await?? {
            return Ok(answer);
        }
    }
    pool.ask(text, send).await
}

#[cfg(windows)]
fn panel_apps() -> &'static AppCatalog {
    static APPS: std::sync::OnceLock<AppCatalog> = std::sync::OnceLock::new();
    APPS.get_or_init(AppCatalog::new_indexed)
}

#[cfg(windows)]
fn panel(rt: Runtime, pool: FreePool, local: Local) -> Result<()> {
    let Some(instance) = instance::claim(&AppConfig::config_path()) else {
        return Ok(());
    };
    rt.spawn_blocking(panel_apps);
    let mut config = AppConfig::load();
    config.notch_mode = boruai_core::NotchMode::Compact;
    config.floating_notch = true;
    config.bottom_notch = false;
    config.hide_notch = false;
    install::configure(
        &mut config.voice,
        &install::folder()?,
        SpeechModel::WhisperTurkish,
    );
    let setup = if let Some(dir) = boruai_voice::panel::portable_dir() {
        config.voice.vad_model_path = dir.join("silero_vad.onnx").display().to_string();
        false
    } else {
        !Path::new(&config.voice.stt_model_path).is_file()
            || !Path::new(&config.voice.transcribe_dll_path).is_file()
    };
    config.voice.always_listening = false;
    config.voice.wake_on_hey_dive = true;
    config.voice.contextual_correction = false;
    config.voice.feedback_mode = boruai_core::VoiceFeedbackMode::Brief;
    config.voice.steer_word_stride = 1;
    config.voice.vad_silence_ms = 400;
    config.voice.n_threads =
        std::thread::available_parallelism().map_or(4, |n| n.get().clamp(2, 6)) as i32;
    let mut hub = SteeringHub::new().with_point_reader(|s| {
        if boruai_core::steer::pointing_question(s) {
            boruai_cursor::lens::user_pointer()
        } else {
            None
        }
    });
    hub.focus = true;
    let rx = hub.subscribe();
    let voice = VoiceEngine::start(config.voice.clone(), hub.clone());
    let uia = UiaEngine::start()?;
    let executor = ToolExecutor::new(uia.clone(), None, AppCatalog::default());
    let harness = AgentHarness::new(
        ProviderEngine::new(),
        executor,
        TraceStore::new(),
        hub.clone(),
    );
    if setup {
        harness.live_status.write().publish_reply(
            "Türkçe mikrofon için “ses kur” yaz.\nKomutları görmek için “yardım” yaz.",
        );
    }
    let ui = Arc::new(notch::NotchShared {
        harness,
        voice: voice.clone(),
        hub,
        config: Arc::new(RwLock::new(config)),
        open_companion: Arc::new(AtomicBool::new(false)),
        quit: Arc::new(AtomicBool::new(false)),
    });
    notch::spawn_dynamic_notch(ui.clone())?;
    #[cfg(target_arch = "x86_64")]
    let speaker = crate::tts::Speaker::start(&rt, voice.clone());
    rt.block_on(dispatch(&ui, rx, &uia, &instance, pool, local, |answer| {
        #[cfg(target_arch = "x86_64")]
        match answer {
            Some(answer) => speaker.read(answer, true),
            None => speaker.stop(),
        }
    }));
    notch::release_shortcut();
    instance.release();
    voice.shutdown();
    Ok(())
}

#[cfg(any(windows, test))]
type Pending<'a> = std::pin::Pin<Box<dyn std::future::Future<Output = Result<String>> + 'a>>;

#[cfg(any(windows, test))]
async fn next(job: &mut Option<Pending<'_>>) -> Result<String> {
    match job {
        Some(task) => task.await,
        None => std::future::pending().await,
    }
}

#[cfg(any(windows, test))]
async fn dispatch(
    ui: &notch::NotchShared,
    mut rx: tokio::sync::broadcast::Receiver<SteerEvent>,
    uia: &UiaEngine,
    instance: &instance::Instance,
    pool: FreePool,
    local: Local,
    speak: impl Fn(Option<&str>),
) {
    use boruai_core::SteerSource;
    let state = &ui.harness.live_status;
    let mut tick = tokio::time::interval(Duration::from_millis(150));
    let settings = settings::Settings::new(local, pool);
    let local = &settings.local;
    let mut server: Option<tokio::task::JoinHandle<()>> = None;
    let mut job: Option<Pending> = None;
    let mut side: Option<Pending> = None;
    let mut preview = Preview::default();
    let mut expires = None;
    let mut stream: Option<mpsc::UnboundedReceiver<TurnDelta>> = None;
    let mut draft = String::new();
    let mut spoken = false;
    let mut last_mic = None;
    let mut epoch = ui.hub.cancel_epoch();
    loop {
        tokio::select! {
            biased;
            event=rx.recv()=>{
                let ev=match event {
                    Ok(e)=>e,
                    Err(tokio::sync::broadcast::error::RecvError::Closed)=>break,
                    Err(_)=>{ui.hub.request_cancel();continue}
                };
                if ev.queued_epoch.is_some_and(|e|e!=ui.hub.cancel_epoch()) {continue}
                if ev.signal==SteerSignal::Stop || turkish::is_stop(&ev.text) {
                    if ev.signal!=SteerSignal::Stop {ui.hub.request_cancel();continue}
                    epoch=ui.hub.cancel_epoch();
                    job=None; side=None; stream=None;
                    preview=Preview::default(); expires=None;
                    speak(None);
                    *state.write()=Default::default();
                    notch::wake();
                    continue
                }
                if ev.signal==SteerSignal::PrepareSession {
                    if !ev.text.is_empty() {state.write().publish_reply(&ev.text);}
                    notch::wake();continue
                }
                if !ev.is_user_intent() {continue}
                let voice=matches!(ev.source,SteerSource::VoiceFinal|SteerSource::VoicePartial);
                if voice && ui.hub.mic_muted.load(Ordering::Acquire) {continue}
                speak(None);
                if !ev.is_final {
                    if let Some(answer)=preview.start(&ev.text) {state.write().publish_reply(&answer);}
                    expires=Some(std::time::Instant::now()+Duration::from_secs(12));
                    notch::wake();
                    continue
                }
                if ev.text.trim().is_empty() {continue}
                ui.hub.reset_for_run();
                epoch=ui.hub.cancel_epoch();
                expires=None;
                let prepared=std::mem::take(&mut preview);
                if boruai_core::steer::pointing_question(&ev.text) {
                    let cfg=ui.config.read().clone();
                    side=Some(Box::pin(async move {
                        let p=ev.pointer.or_else(boruai_cursor::lens::user_pointer);
                        if let Some(p)=p {
                            if let Ok(Some(label))=tokio::time::timeout(Duration::from_millis(450),
                                boruai_agent::point::label(p,&cfg,uia)).await {return Ok(label)}
                        }
                        Ok("İşaret ettiğin öğeyi okuyamadım.".into())
                    }));
                    continue
                }
                side=None;
                spoken=voice;
                let input=ev.text;
                {
                    let mut status=state.write();
                    *status=Default::default();
                    status.running=true;
                    if input.to_lowercase().starts_with("hareket") {status.publish_reply("Şimdi fareyle çiz · 2 saniye");}
                }
                notch::wake();
                let (tx,receiver)=mpsc::unbounded_channel::<TurnDelta>();
                stream=Some(receiver);
                draft.clear();
                let pool=settings.snapshot();
                job=Some(Box::pin(async move {
                    let mut local=local.lock().await;
                    let limit=if input.to_lowercase().starts_with("ses kur") {900} else {90};
                    tokio::time::timeout(Duration::from_secs(limit),command(&mut local,&pool,&input,prepared,&tx,Some(ui)))
                        .await.map_err(|_|anyhow::anyhow!("Süre doldu."))?
                }));
            }
            result=next(&mut side)=>{
                side=None;
                if epoch==ui.hub.cancel_epoch() {
                    state.write().publish_reply(&result.unwrap_or_else(|e|e.to_string()));
                    notch::wake();
                }
            }
            result=next(&mut job)=>{
                job=None;stream=None;
                if epoch!=ui.hub.cancel_epoch(){continue}
                let answer=result.unwrap_or_else(|e|e.to_string());
                {
                    let mut status=state.write();
                    status.running=false;
                    status.publish_reply(&answer);
                }
                notch::wake();
                if spoken {speak(Some(&answer));}
            }
            Some(delta)=async {match &mut stream {Some(rx)=>rx.recv().await,None=>std::future::pending().await}}=>{
                if let TurnDelta::Text(t)=delta {
                    draft.push_str(&t);
                    if draft.len()<=8192 && epoch==ui.hub.cancel_epoch(){
                        state.write().publish_reply(&draft);
                        notch::wake();
                    }
                }
            }
            _=tick.tick()=>{
                if ui.quit.load(Ordering::Acquire){speak(None);break}
                if instance.open_requested() || ui.open_companion.swap(false,Ordering::AcqRel){
                    if let Some(old)=server.take(){old.abort();}
                    let opened = match settings.serve().await {
                        Ok((url, task)) => {
                            server=Some(task);
                            AppCatalog::open_url(&url).is_ok()
                        }
                        Err(_) => false
                    };
                    state.write().publish_reply(if opened {"Ayarlar tarayıcıda açıldı."} else {"Ayarlar açılamadı."});
                    notch::wake();
                }
                let s=ui.voice.ui_state();
                let mic=(s.monitoring,s.listening,s.ready);
                if last_mic!=Some(mic){last_mic=Some(mic);notch::wake();}
                if expires.is_some_and(|end|std::time::Instant::now()>end){
                    expires=None;preview=Preview::default();
                    if job.is_none(){state.write().output_updated_at=None;notch::wake();}
                }
            }
        }
    }
}

#[cfg(test)]
#[tokio::test]
async fn panel_interrupts_and_drops_late_speech() -> Result<()> {
    let mut hub = SteeringHub::new();
    hub.focus = true;
    let rx = hub.subscribe();
    let mut config = AppConfig::default();
    config.voice.enabled = false;
    config.voice.always_listening = false;
    let voice = VoiceEngine::start(config.voice.clone(), hub.clone());
    let uia = UiaEngine::start()?;
    let executor = ToolExecutor::new(uia.clone(), None, AppCatalog::default());
    let harness = AgentHarness::new(
        ProviderEngine::new(),
        executor,
        TraceStore::new(),
        hub.clone(),
    );
    let ui = notch::NotchShared {
        harness,
        voice,
        hub: hub.clone(),
        config: Arc::new(RwLock::new(config)),
        open_companion: Arc::new(AtomicBool::new(false)),
        quit: Arc::new(AtomicBool::new(false)),
    };
    let instance = instance::claim(&std::env::temp_dir().join("boru-panel-test")).unwrap();
    let spoken = std::cell::RefCell::new(vec![]);
    let runner = dispatch(
        &ui,
        rx,
        &uia,
        &instance,
        FreePool::new(|_| String::new()),
        Local::open()?,
        |line| {
            if let Some(text) = line {
                spoken.borrow_mut().push(text.to_owned())
            }
        },
    );
    let simulate = async {
        let wait = || tokio::time::sleep(Duration::from_millis(30));
        hub.send(SteerEvent::voice_partial("hesapla 2+2", "2", 2));
        wait().await;
        assert_eq!(ui.harness.status().output_text, "≈ 4");
        hub.send(SteerEvent::text_final("hareket", 1));
        wait().await;
        assert!(ui.harness.status().running);
        let mut stale = SteerEvent::voice_final("hesapla 1+1", 2);
        stale.queued_epoch = Some(hub.cancel_epoch());
        hub.request_cancel();
        hub.send(stale);
        wait().await;
        assert!(!ui.harness.status().running);
        assert!(ui.harness.status().output_text.is_empty());
        hub.send(SteerEvent::voice_final("hesapla 6 x 7", 4));
        wait().await;
        assert_eq!(ui.harness.status().output_text, "42");
        ui.hub.mic_muted.store(true, Ordering::Release);
        hub.send(SteerEvent::voice_final("hesapla 7+7", 2));
        wait().await;
        ui.quit.store(true, Ordering::Release);
    };
    tokio::join!(runner, simulate);
    assert_eq!(spoken.into_inner(), ["42"]);
    ui.voice.shutdown();
    Ok(())
}
