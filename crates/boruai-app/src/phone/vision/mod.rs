//! A dedicated camera session can only send landmarks. Only the desktop can arm a target.
mod gesture;
mod targets;

use super::*;
use gesture::{Detector, Hand};
use serde_json::{Value, json};
use std::collections::VecDeque;

const MODEL_FILES: &[&str] = &[
    "hands.js",
    "hands.binarypb",
    "hand_landmark_full.tflite",
    "hand_landmark_lite.tflite",
    "hands_solution_packed_assets.data",
    "hands_solution_packed_assets_loader.js",
    "hands_solution_simd_wasm_bin.data",
    "hands_solution_simd_wasm_bin.js",
    "hands_solution_simd_wasm_bin.wasm",
    "hands_solution_wasm_bin.js",
    "hands_solution_wasm_bin.wasm",
];

pub(super) struct Studio {
    secret: String,
    assets: PathBuf,
    url: String,
    state: Mutex<Tracking>,
}
#[derive(Default)]
enum Mode {
    #[default]
    Preview,
    Files(Vec<String>, usize),
    Window(boruai_uia::WindowInfo),
}
struct Tracking {
    pin: String,
    issued: Instant,
    attempts: u8,
    camera: Option<String>,
    seen: Instant,
    frame: Option<Instant>,
    heartbeat: Option<Instant>,
    deadline: Option<Instant>,
    seq: u64,
    hand: Option<Hand>,
    detector: Detector,
    mode: Mode,
    log: VecDeque<String>,
    revision: u64,
}
fn code() -> String {
    format!("{:08}", u64::from_le_bytes(random()) % 100_000_000)
}
fn key() -> String {
    URL_SAFE_NO_PAD.encode(random::<32>())
}
impl Tracking {
    fn new() -> Self {
        Self {
            pin: code(),
            issued: Instant::now(),
            attempts: 0,
            camera: None,
            seen: Instant::now(),
            frame: None,
            heartbeat: None,
            deadline: None,
            seq: 0,
            hand: None,
            detector: Detector::default(),
            mode: Mode::Preview,
            log: VecDeque::new(),
            revision: 0,
        }
    }
    fn log(&mut self, text: impl Into<String>) {
        self.revision += 1;
        self.log.push_front(text.into());
        self.log.truncate(5);
    }
    fn stop(&mut self) {
        self.mode = Mode::Preview;
        self.detector.reset();
        if self.deadline.take().is_some() {
            self.log("Kontrol durdu");
        }
    }
    fn revoke(&mut self) {
        self.stop();
        self.hand = None;
        self.frame = None;
        self.seq = 0;
        self.camera = None;
        self.pin = code();
        self.issued = Instant::now();
        self.attempts = 0;
        self.log("Kamera bağlantısı kapatıldı");
    }
    fn live(&self) -> bool {
        self.frame
            .is_some_and(|t| t.elapsed() < Duration::from_secs(2))
    }
    fn tick(&mut self) {
        if self.camera.is_some() && self.seen.elapsed() > Duration::from_secs(300) {
            self.revoke();
        }
        if self.camera.is_none() && self.issued.elapsed() >= Duration::from_secs(300) {
            self.attempts = 0;
            self.pin = code();
            self.issued = Instant::now();
        }
        if !self.live() {
            self.hand = None;
            self.detector.reset();
        }
        if !self.live()
            || self.deadline.is_some_and(|t| Instant::now() >= t)
            || self
                .heartbeat
                .is_none_or(|t| t.elapsed() > Duration::from_secs(3))
        {
            self.stop();
        }
    }
    fn pair(&mut self, pin: &str) -> Result<String, Code> {
        if self.camera.is_some() || self.attempts >= 5 {
            return Err(Code::LOCKED);
        }
        self.attempts += 1;
        if self.pin != pin {
            return Err(Code::FORBIDDEN);
        }
        let id = key();
        self.camera = Some(id.clone());
        self.seen = Instant::now();
        self.log("Kamera eşleşti");
        Ok(id)
    }
    fn push(&mut self, f: Frame, dir: Option<&std::path::Path>) -> Result<(), Code> {
        if f.seq <= self.seq {
            return Err(Code::CONFLICT);
        }
        if f.hand.as_ref().is_some_and(|h| !gesture::valid(h)) {
            return Err(Code::BAD_REQUEST);
        }
        self.seq = f.seq;
        self.seen = Instant::now();
        self.hand = f.hand;
        self.frame = Some(self.seen);
        if let Some(d) = self.detector.feed(self.hand.as_ref(), self.seen) {
            let result = match &mut self.mode {
                Mode::Preview => Ok(format!("{} · Deneme", d.name())),
                Mode::Window(info) => targets::window(info, d),
                Mode::Files(items, index) => {
                    targets::file(dir.ok_or(Code::NOT_FOUND)?, items, index, d)
                }
            };
            match result {
                Ok(message) => self.log(message),
                Err(e) => {
                    self.stop();
                    self.log(format!("İşlem durdu · {e}"));
                }
            }
        }
        Ok(())
    }
}
impl Studio {
    pub fn new(origin: &str) -> anyhow::Result<Self> {
        let assets = std::env::current_exe()?.with_file_name("vision");
        for asset in MODEL_FILES {
            anyhow::ensure!(
                assets.join(asset).is_file(),
                "Eksik dosya {asset}. scripts/prepare-vision.py ile vision klasörünü kurun."
            );
        }
        Ok(Self {
            secret: key(),
            assets,
            url: format!("{origin}/kamera"),
            state: Mutex::new(Tracking::new()),
        })
    }
    pub fn launch(&self, port: u16) {
        let link = format!("http://127.0.0.1:{port}/hud#{}", self.secret);
        eprintln!("BörüAI • Görsel kontrol (yalnız PC): {link}");
        eprintln!("BörüAI • Kamera adresi: {}", self.url);
        #[cfg(windows)]
        {
            use windows::{
                Win32::{
                    Foundation::HWND,
                    UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
                },
                core::{PCWSTR, w},
            };
            let url: Vec<u16> = link.encode_utf16().chain([0]).collect();
            unsafe {
                let _ = ShellExecuteW(
                    HWND::default(),
                    w!("open"),
                    PCWSTR(url.as_ptr()),
                    PCWSTR::null(),
                    PCWSTR::null(),
                    SW_SHOWNORMAL,
                );
            }
        }
    }
    pub fn tick(&self) {
        self.state.lock().tick();
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Frame {
    seq: u64,
    hand: Option<Hand>,
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Camera {
    Pair { code: String },
    Frame(Frame),
    Pause,
    Disconnect,
}

async fn camera(
    State(s): State<Shared>,
    headers: HeaderMap,
    Json(req): Json<Camera>,
) -> Result<Json<Value>, Code> {
    tokio::task::spawn_blocking(move || {
        let mut t = s.studio.as_ref().ok_or(Code::NOT_FOUND)?.state.lock();
        t.tick();
        if let Camera::Pair { code } = req {
            return Ok(Json(json!({"token":t.pair(&code)?})));
        }
        if t.camera.as_deref() != Some(token(&headers)?) {
            return Err(Code::UNAUTHORIZED);
        }
        match req {
            Camera::Frame(f) => t.push(f, s.inbox.as_deref())?,
            Camera::Pause => {
                t.hand = None;
                t.frame = None;
                t.stop();
            }
            Camera::Disconnect => t.revoke(),
            _ => unreachable!(),
        }
        Ok(Json(
            json!({"armed":t.deadline.is_some(),"pinch":t.detector.gripping()}),
        ))
    })
    .await
    .map_err(|_| Code::INTERNAL_SERVER_ERROR)?
}
#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Control {
    Status,
    Targets,
    Files,
    Window { hwnd: String },
    Stop,
    Revoke,
}

async fn desktop(
    State(s): State<Shared>,
    headers: HeaderMap,
    Json(command): Json<Control>,
) -> Result<Json<Value>, Code> {
    let studio = s.studio.as_ref().ok_or(Code::NOT_FOUND)?;
    if token(&headers)? != studio.secret {
        return Err(Code::UNAUTHORIZED);
    }
    tokio::task::spawn_blocking(move || {
        let studio=s.studio.as_ref().unwrap();
        if matches!(command,Control::Targets){
            let windows:Vec<_>=targets::windows().iter().map(|w|json!({"id":w.hwnd.to_string(),"name":w.title})).collect();
            return Ok(Json(json!({"windows":windows})));
        }
        let mut t=studio.state.lock();
        t.tick();
        t.heartbeat=Some(Instant::now());
        match command {
            Control::Window{..}|Control::Files=>{
                t.stop();
                if !t.live(){return Err(Code::CONFLICT);}
                t.mode=if let Control::Window{hwnd}=command {
                    let w=targets::windows().into_iter().find(|w| w.hwnd.to_string()==hwnd).ok_or(Code::NOT_FOUND)?;
                    Mode::Window(w)
                } else {
                    let list=targets::files(s.inbox.as_deref().ok_or(Code::NOT_FOUND)?).map_err(|_|Code::NOT_FOUND)?;
                    if list.is_empty(){return Err(Code::UNPROCESSABLE_ENTITY);}
                    Mode::Files(list,0)
                };
                t.deadline=Some(Instant::now()+Duration::from_secs(90));
                t.log("Kontrol etkin");
            }
            Control::Stop=>t.stop(),
            Control::Revoke=>t.revoke(),
            _=>{}
        }
        let (mode,target)=match &t.mode{
            Mode::Files(files,index)=>("files",format!("{} / {} · {}",index+1,files.len(),files[*index])),
            Mode::Window(w)=>("window",w.title.clone()),
            Mode::Preview=>("preview",String::new()),
        };
        Ok(Json(json!({"url":studio.url,"code":t.camera.is_none().then_some(&t.pin),
            "live":t.live(),"points":t.hand,"pinch":t.detector.gripping(),"mode":mode,"target":target,
            "remaining":t.deadline.map(|end|end.saturating_duration_since(Instant::now()).as_secs()+1),
            "log":t.log,"revision":t.revision,"files":s.inbox.is_some()})))
    }).await.map_err(|_|Code::INTERNAL_SERVER_ERROR)?
}

async fn asset(
    State(s): State<Shared>,
    axum::extract::Path(name): axum::extract::Path<String>,
) -> Result<impl axum::response::IntoResponse, Code> {
    if !MODEL_FILES.contains(&name.as_str()) {
        return Err(Code::NOT_FOUND);
    }
    let mime = if name.ends_with(".js") {
        "text/javascript"
    } else if name.ends_with(".wasm") {
        "application/wasm"
    } else {
        "application/octet-stream"
    };
    let path = s.studio.as_ref().ok_or(Code::NOT_FOUND)?.assets.join(name);
    let data = tokio::fs::read(path).await.map_err(|_| Code::NOT_FOUND)?;
    Ok(([(header::CONTENT_TYPE, mime)], data))
}
pub(super) fn routes() -> Router<Shared> {
    Router::new()
        .route(
            "/kamera",
            get(|| async { Html(include_str!("camera.html")) }),
        )
        .route("/hud", get(|| async { Html(include_str!("hud.html")) }))
        .route(
            "/visual/camera.js",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
                    include_str!("camera.js"),
                )
            }),
        )
        .route(
            "/visual/hud.js",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
                    include_str!("hud.js"),
                )
            }),
        )
        .route(
            "/visual/style.css",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
                    include_str!("style.css"),
                )
            }),
        )
        .route("/visual/lib/{name}", get(asset))
        .route("/visual/camera", post(camera))
        .route("/visual/desktop", post(desktop))
        .layer(DefaultBodyLimit::max(2048))
}
