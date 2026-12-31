//! Mobile speech never runs arbitrary transcripts. Return a preview for explicit confirmation.
use super::*;
use buadive_core::{AppConfig, turkish};
use buadive_voice::{SpeakerVerifier, TranscribeEngine};

pub(super) struct Recognizer {
    speaker: SpeakerVerifier,
    native: Option<TranscribeEngine>,
    test_model: Option<PathBuf>,
}
impl Recognizer {
    pub fn new(test_model: Option<PathBuf>) -> Self {
        Self {
            speaker: crate::speaker::verifier(&AppConfig::load().voice),
            native: None,
            test_model,
        }
    }
    fn transcribe(&mut self, samples: &[f32]) -> anyhow::Result<String> {
        if let Some(dir) = &self.test_model {
            return crate::replay::onnx(dir, samples);
        }
        if self.native.is_none() {
            self.native = Some(TranscribeEngine::load_for_voice(&AppConfig::load().voice)?);
        }
        let engine = self.native.as_mut().unwrap();
        engine.begin_stream()?;
        let partial = engine.feed(samples)?;
        let text = engine.finalize()?;
        Ok(if text.trim().is_empty() {
            partial
        } else {
            text
        })
    }
}
fn preview(text: &str) -> serde_json::Value {
    let op = match turkish::launch(text) {
        Some(("calc", false)) => Some("calculator"),
        Some(("notepad", false)) => Some("notepad"),
        Some(("Google Chrome", false)) => Some("chrome"),
        Some(("CapCut", false)) => Some("capcut"),
        Some(("WhatsApp", false)) => Some("whatsapp"),
        Some(("Spotify", false)) => Some("spotify"),
        _ if turkish::is_stop(text) => Some("stop"),
        _ => None,
    };
    let command = turkish::addressed(text)
        .unwrap_or(text)
        .trim()
        .to_lowercase();
    let result = command
        .strip_prefix("hesapla ")
        .and_then(|expr| buadive_agent::background::calc(expr).ok());
    serde_json::json!({"text":text,"op":op,"result":result})
}
pub(super) async fn recognize(
    State(s): State<Shared>,
    headers: HeaderMap,
    data: Bytes,
) -> Result<Json<serde_json::Value>, Code> {
    if data.len() < 8000 || data.len() % 2 != 0 {
        return Err(Code::BAD_REQUEST);
    }
    let result = tokio::task::spawn_blocking(move || {
        let mut r = s
            .recognition
            .as_ref()
            .ok_or(Code::NOT_FOUND)?
            .try_lock()
            .ok_or(Code::TOO_MANY_REQUESTS)?;
        let samples: Vec<_> = data
            .chunks_exact(2)
            .map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.)
            .collect();
        if samples.iter().all(|v| v.abs() < 0.004) {
            return Err(Code::BAD_REQUEST);
        }
        let text = r.transcribe(&samples).map_err(|err| {
            tracing::warn!("Mobile transcription failed: {err}");
            Code::SERVICE_UNAVAILABLE
        })?;
        if !r
            .speaker
            .verify(&samples, turkish::is_stop(&text))
            .should_accept_for_capture()
        {
            return Err(Code::UNPROCESSABLE_ENTITY);
        }
        s.pairing.lock().authorize(token(&headers)?)?;
        Ok(preview(&text))
    })
    .await
    .map_err(|_| Code::INTERNAL_SERVER_ERROR)??;
    Ok(Json(result))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn speech_limited_to_shortcuts_and_arithmetic() {
        assert_eq!(preview("Börü, CapCut'ı aç.")["op"], "capcut");
        assert_eq!(preview("Hesapla 7 + 5.")["result"], "12");
        for text in ["PC'yi kapat", "Chrome'u açma", "Spotify'ı aç ve sil"] {
            assert!(preview(text)["op"].is_null());
        }
    }
}
