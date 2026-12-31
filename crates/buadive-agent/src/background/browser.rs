//! Only the disposable Chromium child we started is controlled. No desktop inputs,
//! shared profile directories, existing debugging sessions or arbitrary script tools.
use super::WebStep;
use anyhow::{Context, Result, bail, ensure};
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use std::{path::PathBuf, process::Stdio, time::Duration};
use tokio::{
    net::TcpStream,
    process::{Child, Command},
    time::sleep,
};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, tungstenite::Message};

fn browser_path() -> Result<PathBuf> {
    if let Some(path) = std::env::var_os("BORU_BROWSER") {
        let path = PathBuf::from(path);
        ensure!(
            path.is_absolute() && path.is_file(),
            "BORU_BROWSER tam dosya yolu olmalı"
        );
        return Ok(path);
    }
    #[cfg(windows)]
    for root in ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"]
        .iter()
        .filter_map(std::env::var_os)
    {
        for name in [
            r"Microsoft\Edge\Application\msedge.exe",
            r"Google\Chrome\Application\chrome.exe",
        ] {
            let path = PathBuf::from(&root).join(name);
            if path.is_file() {
                return Ok(path);
            }
        }
    }
    #[cfg(target_os = "macos")]
    for name in [
        "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
        "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
    ] {
        let path = PathBuf::from(name);
        if path.is_file() {
            return Ok(path);
        }
    }
    #[cfg(target_os = "linux")]
    for root in std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()) {
        for name in [
            "chromium",
            "chromium-browser",
            "google-chrome",
            "microsoft-edge",
        ] {
            let path = root.join(name);
            if path.is_absolute() && path.is_file() {
                return Ok(path);
            }
        }
    }
    bail!("Edge veya Chrome bulunamadı. BORU_BROWSER ayarını kontrol edin.")
}

struct Browser {
    child: Child,
    socket: WebSocketStream<MaybeTlsStream<TcpStream>>,
    next: u64,
}

impl Browser {
    async fn start(dir: &std::path::Path) -> Result<Self> {
        let mut profile = std::ffi::OsString::from("--user-data-dir=");
        profile.push(dir);
        let mut cmd = Command::new(browser_path()?);
        #[cfg(windows)]
        cmd.creation_flags(0x08000000);
        let mut child = cmd
            .arg(profile)
            .args([
                "--headless=new",
                "--remote-debugging-port=0",
                "--remote-debugging-address=127.0.0.1",
                "--no-first-run",
                "--no-default-browser-check",
                "--disable-extensions",
                "--disable-sync",
                "--disable-background-networking",
                "--disable-gpu",
                "--mute-audio",
                "about:blank",
            ])
            .kill_on_drop(true)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        let client = reqwest::Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(2))
            .build()?;
        let addr_file = dir.join("DevToolsActivePort");
        let socket = loop {
            ensure!(child.try_wait()?.is_none(), "Tarayıcı başlatılamadı");
            sleep(Duration::from_millis(80)).await;
            let Ok(data) = tokio::fs::read_to_string(&addr_file).await else {
                continue;
            };
            let Some(port) = data.lines().next().and_then(|p| p.parse::<u16>().ok()) else {
                continue;
            };
            let base = format!("127.0.0.1:{port}");
            let Ok(response) = client.get(format!("http://{base}/json/list")).send().await else {
                continue;
            };
            let pages: Vec<Value> = response.error_for_status()?.json().await?;
            let Some(endpoint) = pages
                .iter()
                .find(|p| p["type"] == "page" && p["url"] == "about:blank")
                .and_then(|p| p["webSocketDebuggerUrl"].as_str())
            else {
                continue;
            };
            ensure!(
                endpoint.starts_with(&format!("ws://{base}/devtools/page/")),
                "Geçersiz tarayıcı adresi"
            );
            break tokio_tungstenite::connect_async(endpoint).await?.0;
        };
        Ok(Self {
            child,
            socket,
            next: 0,
        })
    }

    async fn call(&mut self, method: &str, params: Value) -> Result<Value> {
        self.next += 1;
        let msg = json!({"id":self.next,"method":method,"params":params});
        self.socket
            .send(Message::Text(msg.to_string().into()))
            .await?;
        loop {
            let data = self.socket.next().await.context("Tarayıcı kapandı")??;
            if !data.is_text() {
                continue;
            }
            let mut v: Value = serde_json::from_str(data.to_text()?)?;
            if v["id"] != self.next {
                continue;
            }
            ensure!(
                v.get("error").is_none(),
                "Tarayıcı komutu başarısız: {method}"
            );
            return Ok(v["result"].take());
        }
    }

    async fn run(&mut self, url: &str, steps: &[WebStep]) -> Result<String> {
        self.call("Page.enable", json!({})).await?;
        self.call("Browser.setDownloadBehavior", json!({"behavior":"deny"}))
            .await?;
        let nav = self.call("Page.navigate", json!({"url":url})).await?;
        ensure!(nav.get("errorText").is_none(), "Sayfa yüklenemedi");
        let mut output = Vec::new();
        for step in steps {
            let mut done = false;
            for _ in 0..80 {
                // Selectors and values are serialized as data. Only this fixed function runs.
                let expression = format!(
                    "({})({})",
                    include_str!("page.js"),
                    serde_json::to_string(step)?
                );
                let result = self
                    .call(
                        "Runtime.evaluate",
                        json!({"expression":expression,"returnByValue":true}),
                    )
                    .await?;
                ensure!(
                    result.get("exceptionDetails").is_none(),
                    "Öğe kullanılamıyor veya seçici geçersiz"
                );
                let value = &result["result"]["value"];
                if let Some(t) = value.as_str() {
                    if !t.is_empty() {
                        output.push(t.to_owned())
                    }
                    done = true;
                    break;
                }
                sleep(Duration::from_millis(100)).await;
            }
            ensure!(done, "Beklenen sayfa öğesi bulunamadı");
        }
        Ok(if output.is_empty() {
            "Tarayıcı adımları uygulandı.".into()
        } else {
            output.join("\n")
        })
    }
}

pub(super) struct Prepared(Browser, tempfile::TempDir);

pub(super) async fn prepare() -> Result<Prepared> {
    let dir = tempfile::Builder::new().prefix("boru-browser-").tempdir()?;
    Ok(Prepared(Browser::start(dir.path()).await?, dir))
}

pub(super) async fn run(url: &str, steps: &[WebStep]) -> Result<String> {
    run_prepared(prepare().await?, url, steps).await
}

pub(super) async fn run_prepared(Prepared(mut browser, _dir): Prepared, url: &str, steps: &[WebStep]) -> Result<String> {
    let result = browser.run(url, steps).await;
    let _ = tokio::time::timeout(Duration::from_secs(2), async {
        let _ = browser.call("Browser.close", json!({})).await;
        let _ = browser.child.wait().await;
    })
    .await;
    result
}
