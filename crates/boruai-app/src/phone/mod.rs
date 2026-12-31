//! Opt-in companion, reachable via loopback (USB reverse forwarding or a trusted HTTPS proxy).
use axum::{
    Json, Router,
    body::Bytes,
    extract::{DefaultBodyLimit, Request, State},
    http::{HeaderMap, StatusCode as Code, header},
    middleware::{self, Next},
    response::{Html, Response},
    routing::{get, post},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use boruai_core::SteeringHub;
use boruai_cursor as input;
use boruai_voice::VoiceEngine;
use parking_lot::Mutex;
use ring::rand::{SecureRandom, SystemRandom};
use serde::Deserialize;
use std::{
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};

#[derive(clap::Args, Default)]
pub struct Options {
    /// Enable the paired phone controller on 127.0.0.1 only.
    #[arg(long)]
    phone: bool,
    /// Open a local hand-tracking dashboard and a separate camera pairing endpoint.
    #[arg(long, requires = "phone")]
    vision: bool,
    #[arg(long, default_value_t = 8789, requires = "phone")]
    phone_port: u16,
    /// Trust one additional, exact HTTPS origin, e.g. a private Tailscale Serve URL.
    #[arg(long, requires = "phone")]
    phone_origin: Option<String>,
    /// Optionally enable incoming photos and text files in this directory.
    #[arg(long, requires = "phone")]
    phone_inbox: Option<PathBuf>,
    /// Allow remembered devices for 30 days. Stores only hashes in this file.
    #[arg(long, requires = "phone")]
    phone_trust: Option<PathBuf>,
    /// Allow two-step shutdown on Windows.
    #[arg(long, requires = "phone")]
    phone_power: bool,
    /// Accept short microphone clips for local voice commands.
    #[arg(long, requires = "phone")]
    phone_voice: bool,
    /// Optional offline Whisper test backend (Python + sherpa-onnx).
    #[arg(long, requires = "phone_voice")]
    phone_onnx_dir: Option<PathBuf>,
}

mod pairing;
mod speech;
mod vision;
use pairing::Pairing;
fn random<const N: usize>() -> [u8; N] {
    let mut bytes = [0; N];
    SystemRandom::new().fill(&mut bytes).expect("system RNG");
    bytes
}
struct Desktop {
    studio: Option<vision::Studio>,
    hub: SteeringHub,
    voice: VoiceEngine,
    apps: input::AppCatalog,
    inbox: Option<PathBuf>,
    pairing: Mutex<Pairing>,
    power: bool,
    remember: bool,
    recognition: Option<Mutex<speech::Recognizer>>,
    gate: Arc<tokio::sync::Semaphore>,
    upload: Arc<tokio::sync::Semaphore>,
}
type Shared = Arc<Desktop>;

fn token(headers: &HeaderMap) -> Result<&str, Code> {
    headers
        .get(header::AUTHORIZATION)
        .and_then(|h| h.to_str().ok())
        .and_then(|s| s.strip_prefix("Bearer "))
        .ok_or(Code::UNAUTHORIZED)
}
#[derive(Deserialize)]
struct Pin {
    code: String,
    #[serde(default)]
    remember: bool,
}
async fn pair(
    State(s): State<Shared>,
    Json(pin): Json<Pin>,
) -> Result<Json<serde_json::Value>, Code> {
    let token = s.pairing.lock().pair(&pin.code, pin.remember)?;
    eprintln!("BörüAI • Telefon bağlandı.");
    let mut status = s.status(&token)?;
    status["token"] = token.into();
    Ok(Json(status))
}
impl Desktop {
    fn status(&self, token: &str) -> Result<serde_json::Value, Code> {
        let seq = self.pairing.lock().authorize(token)?.seq;
        Ok(
            serde_json::json!({"seq":seq, "photos":self.inbox.is_some(), "voice":self.recognition.is_some(), "power":self.power, "remember":self.remember, "media":cfg!(windows)}),
        )
    }
}

#[derive(Deserialize, Debug)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Action {
    Move { dx: i32, dy: i32 },
    Left,
    Right,
    Up,
    Down,
    Media { key: MediaKey },
    Calculator,
    Notepad,
    Chrome,
    Spotify,
    Whatsapp,
    Capcut,
    Stop,
    Disconnect,
    Shutdown { id: String },
}
// Fixed Windows APPCOMMAND values. Do not forward arbitrary message IDs.
#[derive(Deserialize, Debug)]
#[serde(rename_all = "snake_case")]
enum MediaKey {
    Mute = 8,
    Quieter = 9,
    Louder = 10,
    Next = 11,
    Previous = 12,
    PlayPause = 14,
}

#[cfg(windows)]
fn media(key: MediaKey) -> anyhow::Result<()> {
    use windows::Win32::{
        Foundation::{LPARAM, WPARAM},
        UI::WindowsAndMessaging::*,
    };
    // No focus change or synthetic keyboard input. Bound waits for a hung shell.
    unsafe {
        let shell = GetShellWindow();
        anyhow::ensure!(!shell.0.is_null(), "No Windows shell");
        let sent = SendMessageTimeoutW(
            shell,
            WM_APPCOMMAND,
            WPARAM(shell.0 as usize),
            LPARAM((key as isize) << 16),
            SMTO_ABORTIFHUNG,
            300,
            None,
        );
        anyhow::ensure!(sent.0 != 0, "Media command failed");
    }
    Ok(())
}
impl Desktop {
    fn execute(&self, action: Action) -> anyhow::Result<()> {
        anyhow::ensure!(
            input::confirm_dialog_hwnd() == 0,
            "Waiting for local confirmation"
        );
        match action {
            Action::Move { dx, dy } => {
                anyhow::ensure!(
                    dx.unsigned_abs() <= 240 && dy.unsigned_abs() <= 240,
                    "Move out of bounds"
                );
                input::relative_move(0, dx, dy, 16, input::EaseCurve::Linear, || false)?;
            }
            Action::Left | Action::Right | Action::Up | Action::Down => {
                let (x, y) = input::cursor_pos().ok_or_else(|| anyhow::anyhow!("No cursor"))?;
                match action {
                    Action::Up => input::mouse_scroll(0, (x, y), "up", 2)?,
                    Action::Down => input::mouse_scroll(0, (x, y), "down", 2)?,
                    _ => input::mouse_click(0, x, y, matches!(action, Action::Right), false)?,
                }
            }
            Action::Media { key } => {
                #[cfg(windows)]
                media(key)?;
                #[cfg(not(windows))]
                anyhow::bail!("Media key {key:?} requires Windows");
            }
            other => {
                let app = match other {
                    Action::Calculator => "calc",
                    Action::Notepad => "notepad",
                    Action::Chrome => "Google Chrome",
                    Action::Spotify => "Spotify",
                    Action::Whatsapp => "WhatsApp",
                    Action::Capcut => "CapCut",
                    _ => anyhow::bail!("Unsupported input"),
                };
                self.apps.launch_shortcut(app)?;
            }
        }
        Ok(())
    }
}
#[derive(Deserialize)]
struct Event {
    seq: u64,
    action: Action,
}
async fn event(
    State(s): State<Shared>,
    headers: HeaderMap,
    Json(ev): Json<Event>,
) -> Result<Code, Code> {
    {
        let mut pairing = s.pairing.lock();
        let auth = token(&headers)?;
        let device = pairing.authorize(auth)?;
        device.advance(ev.seq)?;
        if let Action::Shutdown { id } = &ev.action {
            if !s.power {
                return Err(Code::FORBIDDEN);
            }
            device.confirm(id)?;
            shutdown()?;
            return Ok(Code::NO_CONTENT);
        }
        if matches!(ev.action, Action::Disconnect) {
            pairing.disconnect(auth)?;
            return Ok(Code::NO_CONTENT);
        }
        if matches!(ev.action, Action::Stop) {
            s.hub.request_cancel();
            s.voice.speech_guard().cancel_on_barge_in();
            return Ok(Code::NO_CONTENT);
        }
    }
    let permit = s
        .gate
        .clone()
        .try_acquire_owned()
        .map_err(|_| Code::TOO_MANY_REQUESTS)?;
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        s.execute(ev.action)
    })
    .await
    .map_err(|_| Code::INTERNAL_SERVER_ERROR)?
    .map_err(|_| Code::UNPROCESSABLE_ENTITY)?;
    Ok(Code::NO_CONTENT)
}

async fn arm(State(s): State<Shared>, headers: HeaderMap) -> Result<String, Code> {
    if !s.power {
        return Err(Code::FORBIDDEN);
    }
    Ok(s.pairing.lock().authorize(token(&headers)?)?.arm())
}
#[cfg(windows)]
fn shutdown() -> Result<(), Code> {
    let root = std::env::var_os("SystemRoot").ok_or(Code::INTERNAL_SERVER_ERROR)?;
    // A nonzero /t implies /f on Windows. Never force applications to close.
    std::process::Command::new(PathBuf::from(root).join("System32").join("shutdown.exe"))
        .args(["/s", "/t", "0"])
        .spawn()
        .map_err(|_| Code::INTERNAL_SERVER_ERROR)?;
    Ok(())
}
#[cfg(not(windows))]
fn shutdown() -> Result<(), Code> {
    Err(Code::FORBIDDEN)
}

fn save_photo(dir: &std::path::Path, data: &[u8]) -> anyhow::Result<String> {
    use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, Limits};
    use std::io::Cursor;
    let format = image::guess_format(data)?;
    anyhow::ensure!(
        matches!(format, ImageFormat::Jpeg | ImageFormat::Png),
        "JPEG or PNG required"
    );
    let mut reader = ImageReader::with_format(Cursor::new(data), format);
    let mut limits = Limits::default();
    limits.max_image_width = Some(6000);
    limits.max_image_height = Some(6000);
    limits.max_alloc = Some(110_000_000);
    reader.limits(limits);
    let mut decoder = reader.into_decoder()?;
    let orientation = decoder.orientation()?;
    let mut image = DynamicImage::from_decoder(decoder)?;
    image.apply_orientation(orientation);
    // Discard metadata, filenames and non-image payloads. Never auto-open an upload.
    let mut buf = Cursor::new(Vec::new());
    image.write_to(&mut buf, format)?;
    let ext = if format == ImageFormat::Png {
        "png"
    } else {
        "jpg"
    };
    save_bytes(dir, &buf.into_inner(), ext)
}

fn save_bytes(dir: &std::path::Path, bytes: &[u8], ext: &str) -> anyhow::Result<String> {
    use std::io::Write;
    let name = format!("Boru-{}.{}", URL_SAFE_NO_PAD.encode(random::<12>()), ext);
    let path = dir.join(&name);
    let mut file = std::fs::File::create_new(&path)?;
    if let Err(e) = file.write_all(bytes) {
        drop(file);
        let _ = std::fs::remove_file(path);
        return Err(e.into());
    }
    Ok(name)
}

async fn photo(State(s): State<Shared>, headers: HeaderMap, data: Bytes) -> Result<String, Code> {
    let dir = s.inbox.clone().ok_or(Code::NOT_FOUND)?;
    let permit = s
        .upload
        .clone()
        .try_acquire_owned()
        .map_err(|_| Code::TOO_MANY_REQUESTS)?;
    {
        let mut p = s.pairing.lock();
        let device = p.authorize(token(&headers)?)?;
        if device.files >= 30 {
            return Err(Code::TOO_MANY_REQUESTS);
        }
        device.files += 1;
    }
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        if headers
            .get(header::CONTENT_TYPE)
            .is_some_and(|h| h == "text/plain")
        {
            anyhow::ensure!(!data.is_empty() && !data.contains(&0), "empty or binary");
            std::str::from_utf8(&data)?;
            save_bytes(&dir, &data, "txt")
        } else {
            save_photo(&dir, &data)
        }
    })
    .await
    .map_err(|_| Code::INTERNAL_SERVER_ERROR)?
    .map_err(|_| Code::UNPROCESSABLE_ENTITY)
}

async fn guard(
    State((s, origins)): State<(Shared, Vec<String>)>,
    req: Request,
    next: Next,
) -> Result<Response, Code> {
    if req.method() == axum::http::Method::POST {
        let origin = req
            .headers()
            .get(header::ORIGIN)
            .and_then(|v| v.to_str().ok());
        if !origins.iter().any(|o| Some(o.as_str()) == origin) {
            return Err(Code::FORBIDDEN);
        }
        if req.uri().path() == "/visual/desktop" && origin != Some(origins[0].as_str()) {
            return Err(Code::FORBIDDEN);
        }
        if !matches!(
            req.uri().path(),
            "/pair" | "/visual/desktop" | "/visual/camera"
        ) {
            s.pairing.lock().authorize(token(req.headers())?)?;
        }
    }
    let camera = req.uri().path() == "/kamera";
    let mut response = next.run(req).await;
    let h = response.headers_mut();
    h.insert(header::CACHE_CONTROL, "no-store".parse().unwrap());
    h.insert(
        header::CONTENT_SECURITY_POLICY,
        "default-src 'self'; img-src 'self' blob:; frame-ancestors 'none'; base-uri 'none'; form-action 'none'"
            .parse()
            .unwrap(),
    );
    if camera {
        h.insert(header::CONTENT_SECURITY_POLICY, "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; img-src 'self' blob:; media-src 'self' blob:; frame-ancestors 'none'; base-uri 'none'; form-action 'none'".parse().unwrap());
    }
    h.insert(header::X_CONTENT_TYPE_OPTIONS, "nosniff".parse().unwrap());
    Ok(response)
}

pub fn start(
    rt: &tokio::runtime::Runtime,
    opts: Options,
    hub: SteeringHub,
    voice: VoiceEngine,
    apps: input::AppCatalog,
) -> anyhow::Result<()> {
    if !opts.phone {
        return Ok(());
    }
    let listener = rt.block_on(tokio::net::TcpListener::bind((
        std::net::Ipv4Addr::LOCALHOST,
        opts.phone_port,
    )))?;
    let port = listener.local_addr()?.port();
    let mut origins = vec![
        format!("http://127.0.0.1:{port}"),
        format!("http://localhost:{port}"),
    ];
    if let Some(url) = opts.phone_origin {
        let parsed = reqwest::Url::parse(&url)?;
        anyhow::ensure!(
            parsed.scheme() == "https" && parsed.origin().ascii_serialization() == url,
            "Provide a canonical HTTPS origin without path or trailing slash"
        );
        origins.push(url);
    }
    if let Some(dir) = &opts.phone_inbox {
        std::fs::create_dir_all(dir)?;
    }
    let studio = opts
        .vision
        .then(|| vision::Studio::new(origins.last().unwrap()))
        .transpose()?;
    let s = Arc::new(Desktop {
        studio,
        hub,
        voice,
        apps,
        inbox: opts.phone_inbox,
        remember: opts.phone_trust.is_some(),
        pairing: Mutex::new(Pairing::new(opts.phone_trust)?),
        power: cfg!(windows) && opts.phone_power,
        recognition: opts
            .phone_voice
            .then(|| Mutex::new(speech::Recognizer::new(opts.phone_onnx_dir))),
        gate: Arc::new(tokio::sync::Semaphore::new(1)),
        upload: Arc::new(tokio::sync::Semaphore::new(1)),
    });
    eprintln!("BörüAI • Telefon adresi: {}", origins.last().unwrap());

    let routes = Router::new()
        .route("/", get(|| async { Html(include_str!("index.html")) }))
        .route(
            "/app.js",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
                    include_str!("app.js"),
                )
            }),
        )
        .route(
            "/style.css",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
                    include_str!("style.css"),
                )
            }),
        )
        .route("/pair", post(pair))
        .route(
            "/status",
            post(|State(s): State<Shared>, headers: HeaderMap| async move {
                s.status(token(&headers)?).map(Json)
            }),
        )
        .route("/arm", post(arm))
        .route("/event", post(event))
        .layer(DefaultBodyLimit::max(1024))
        .route(
            "/photo",
            post(photo).layer(DefaultBodyLimit::max(8 * 1024 * 1024)),
        )
        .route(
            "/voice",
            post(speech::recognize).layer(DefaultBodyLimit::max(320000)),
        )
        .merge(if opts.vision {
            vision::routes()
        } else {
            Router::new()
        })
        .layer(middleware::from_fn_with_state((s.clone(), origins), guard))
        .with_state(s.clone());
    if let Some(studio) = &s.studio {
        studio.launch(port);
    }
    rt.spawn(async move {
        let mut timer = tokio::time::interval(Duration::from_secs(10));
        loop {
            timer.tick().await;
            s.pairing.lock().tick();
            if let Some(studio) = &s.studio {
                studio.tick();
            }
        }
    });
    rt.spawn(async move {
        if let Err(e) = axum::serve(listener, routes).await {
            tracing::error!("Phone server stopped: {e}")
        }
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_known_controls_and_images() {
        for text in [
            r#"{"op":"run","path":"/tmp"}"#,
            r#"{"op":"media","key":1234}"#,
            r#"{"op":"move","dx":1,"dy":2,"args":"other"}"#,
        ] {
            assert!(serde_json::from_str::<Action>(text).is_err());
        }
        assert!(save_photo(std::path::Path::new("."), b"not an image").is_err());
    }
}
