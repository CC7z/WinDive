//! The optional portable Turkish backend keeps the model resident in one child.
//! Only one decode is in flight. Partial decoding never stalls mic ingestion.
use crate::TranscribeEngine;
use anyhow::{Context, Result, ensure};
use buadive_core::VoiceConfig;
use std::{
    io::{Read, Write},
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::mpsc,
    time::Duration,
};

pub fn portable_dir() -> Option<PathBuf> {
    let dir = std::env::current_exe().ok()?.with_file_name("ses");
    [
        "boru-ses.exe",
        "sherpa-onnx-c-api.dll",
        "onnxruntime.dll",
        "small-encoder.int8.onnx",
        "small-decoder.int8.onnx",
        "small-tokens.txt",
    ]
    .iter()
    .all(|p| dir.join(p).is_file())
    .then_some(dir)
}

pub enum Decoder {
    Installed(Box<TranscribeEngine>),
    Portable(Worker),
}

impl Decoder {
    pub fn load(cfg: &VoiceConfig, portable: bool) -> Result<Self> {
        if portable && let Some(dir) = portable_dir() {
            return Ok(Self::Portable(Worker::start(dir, cfg.n_threads)?));
        }
        Ok(Self::Installed(Box::new(TranscribeEngine::load_for_voice(
            cfg,
        )?)))
    }
    pub fn label(&self) -> String {
        match self {
            Self::Portable(_) => "Whisper Small · Türkçe · ONNX".into(),
            Self::Installed(t) => format!("{} (transcribe.cpp {})", t.model_label(), t.version()),
        }
    }
    pub(crate) fn allows_fuzzy_names(&self) -> bool {
        matches!(self,Self::Installed(t) if t.allows_fuzzy_names())
    }
    #[cfg(target_os = "linux")]
    pub(crate) fn decoded_through_pause(&self) -> bool {
        matches!(self,Self::Installed(t) if t.decoded_through_pause())
    }
    pub fn reset(&mut self) {
        match self {
            Self::Installed(t) => t.reset(),
            Self::Portable(w) => w.reset(),
        }
    }
    pub fn begin_stream(&mut self) -> Result<()> {
        match self {
            Self::Installed(t) => t.begin_stream(),
            Self::Portable(w) => {
                w.reset();
                Ok(())
            }
        }
    }
    pub fn feed_voiced(&mut self, pcm: &[f32], voiced: bool) -> Result<String> {
        match self {
            Self::Installed(t) => t.feed_voiced(pcm, voiced),
            Self::Portable(w) => w.feed(pcm, voiced),
        }
    }
    pub fn finalize(&mut self) -> Result<String> {
        match self {
            Self::Installed(t) => t.finalize(),
            Self::Portable(w) => w.finish(),
        }
    }
}

pub struct Worker {
    child: Child,
    replies: mpsc::Receiver<String>,
    pcm: Vec<f32>,
    voiced_end: usize,
    pending: bool,
    requested: usize,
    last: String,
}

fn read_text(input: &mut impl Read) -> Result<String> {
    let mut size = [0; 4];
    input.read_exact(&mut size)?;
    let n = u32::from_le_bytes(size) as usize;
    ensure!(n <= 65536, "Invalid voice response");
    let mut bytes = vec![0; n];
    input.read_exact(&mut bytes)?;
    Ok(String::from_utf8(bytes)?.trim().into())
}

impl Worker {
    fn start(dir: PathBuf, threads: i32) -> Result<Self> {
        let mut cmd = Command::new(dir.join("boru-ses.exe"));
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        let mut child = cmd
            .current_dir(dir)
            .arg(threads.clamp(1, 8).to_string())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let mut input = child.stdout.take().context("Ses çıkışı yok")?;
        let (tx, replies) = mpsc::channel();
        std::thread::spawn(move || {
            while let Ok(text) = read_text(&mut input) {
                if tx.send(text).is_err() {
                    break;
                }
            }
        });
        let worker = Self {
            child,
            replies,
            pcm: Vec::new(),
            voiced_end: 0,
            pending: false,
            requested: 0,
            last: String::new(),
        };
        ensure!(
            worker.replies.recv_timeout(Duration::from_secs(60))? == "tr",
            "Türkçe model açılamadı"
        );
        Ok(worker)
    }

    fn reset(&mut self) {
        self.pcm.clear();
        self.last.clear();
        self.voiced_end = 0;
        // Leave pending set to drain a cancelled utterance before reusing this pipe.
        self.requested = 0;
    }

    fn send(&mut self) -> Result<()> {
        ensure!(
            !self.pending && !self.pcm.is_empty() && self.pcm.len() <= 480000,
            "Ses sınırı aşıldı"
        );
        let mut data = Vec::with_capacity(4 + self.pcm.len() * 4);
        data.extend_from_slice(&(self.pcm.len() as u32).to_le_bytes());
        for v in &self.pcm {
            data.extend_from_slice(&v.to_le_bytes());
        }
        let pipe = self.child.stdin.as_mut().context("Ses kanalı kapalı")?;
        pipe.write_all(&data)?;
        pipe.flush()?;
        self.pending = true;
        self.requested = self.pcm.len();
        Ok(())
    }

    fn receive(&mut self, wait: bool) -> Result<()> {
        if !self.pending {
            return Ok(());
        }
        let msg = if wait {
            self.replies.recv_timeout(Duration::from_secs(20))?
        } else {
            match self.replies.try_recv() {
                Ok(v) => v,
                Err(mpsc::TryRecvError::Empty) => return Ok(()),
                Err(e) => return Err(e.into()),
            }
        };
        self.pending = false;
        if self.requested != 0 {
            self.last = msg;
        }
        Ok(())
    }

    fn feed(&mut self, pcm: &[f32], voiced: bool) -> Result<String> {
        self.pcm.extend_from_slice(pcm);
        let n = self.pcm.len();
        if voiced {
            self.voiced_end = n;
        }
        self.receive(false)?;
        // Decode while VAD waits for the end. Reuse that result only if no further
        // speech arrived. Longer clauses get bounded speculative updates.
        let tail = self.voiced_end + 2560;
        let pause = n >= tail && self.requested < tail;
        let partial = voiced && n >= 17600 && n.saturating_sub(self.requested) >= 12800;
        if !self.pending && (pause || partial) {
            self.send()?;
        }
        Ok(self.last.clone())
    }

    fn finish(&mut self) -> Result<String> {
        self.receive(true)?;
        if self.requested < self.voiced_end || self.requested == 0 || self.last.is_empty() {
            self.send()?;
            self.receive(true)?;
        }
        Ok(std::mem::take(&mut self.last))
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
