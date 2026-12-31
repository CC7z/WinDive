//! Offline, one-utterance-per-WAV smoke test. No desktop action unless explicitly enabled.
use super::*;
use anyhow::{Context, ensure};
use std::io::Write;
use std::process::{Command, Stdio};

#[derive(clap::Args)]
pub struct Options {
    /// PCM16 recordings, processed in sequence.
    #[arg(required = true)]
    wav: Vec<String>,
    /// Use the resident model, wake templates and VAD shipped with the Windows panel.
    #[arg(long, conflicts_with="onnx_dir")]
    panel: bool,
    /// Start in wake-word standby.
    #[arg(long)]
    standby: bool,
    /// Run recognized background commands with --execute. Never launches desktop apps.
    #[arg(long, requires = "execute")]
    background: bool,
    /// Allow an exact Turkish calculator or text editor command to open the app.
    #[arg(long)]
    execute: bool,
    /// Use the optional sherpa-onnx Whisper Small test backend instead of installed transcribe.cpp.
    #[arg(long)]
    onnx_dir: Option<std::path::PathBuf>,
}

// The child receives only PCM, not the filename or any expected transcript.
pub(super) fn onnx(dir: &Path, frames: &[f32]) -> Result<String> {
    let mut child = Command::new("python")
        .args(["-c", include_str!("replay_whisper.py")])
        .arg(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .context("Start Python with sherpa-onnx and numpy installed")?;
    let pcm: Vec<u8> = frames.iter().flat_map(|v| v.to_le_bytes()).collect();
    let write = child.stdin.take().unwrap().write_all(&pcm);
    let out = child.wait_with_output()?;
    ensure!(out.status.success(), "Whisper ONNX recognition failed");
    write?;
    Ok(String::from_utf8(out.stdout)?.trim().to_owned())
}

pub async fn run(opts: Options) -> Result<()> {
    let mut cfg = AppConfig::load().voice;
    let wake=opts.panel.then(buadive_voice::wake::Wake::load);
    if opts.panel {
        let dir=buadive_voice::panel::portable_dir().context("Taşınabilir ses paketi bulunamadı")?;
        cfg.vad_model_path=dir.join("silero_vad.onnx").display().to_string();
        cfg.vad_silence_ms=400;
        cfg.n_threads=4;
    }
    let verifier = speaker::verifier(&cfg);
    let mut native = match opts.onnx_dir {
        None => Some(buadive_voice::panel::Decoder::load(&cfg,opts.panel)?),
        Some(_) => None,
    };
    let mut awake = !opts.standby;
    for file in opts.wav {
        let (pcm, _, _) = load_pcm16_wav_resampled(&file)?;
        ensure!(
            !pcm.is_empty() && pcm.len() <= 30 * 16000,
            "Expected 0–30 seconds of speech"
        );
        let mut vad = buadive_voice::VadEngine::load_or_fallback(
            Path::new(&cfg.vad_model_path),
            cfg.vad_silence_ms,
            32,
        );
        let mut heard = false;
        let mut end = pcm.len();
        let mut steerer = buadive_voice::IncrementalWordSteerer::new(cfg.steer_word_stride);
        let mut last = String::new();
        for (i, frame) in pcm.chunks_exact(512).enumerate() {
            let (voiced, _, _, ended) = vad.process(frame);
            if !heard && voiced {
                heard = true;
                if let Some(engine) = &mut native {
                    engine.begin_stream()?;
                    let lead = &pcm[i.saturating_sub(12) * 512..i * 512];
                    if !lead.is_empty() {
                        engine.feed_voiced(lead, true)?;
                    }
                }
            }
            if heard && let Some(engine) = &mut native {
                let partial = engine.feed_voiced(frame, voiced)?;
                if !partial.is_empty() && partial != last {
                    if awake {
                        steerer.on_partial_adaptive(&partial, false);
                    }
                    last = partial;
                }
            }
            if ended && heard {
                end = (i + 1) * 512;
                break;
            }
        }
        let text = if heard && wake.as_ref().is_some_and(|w|w.matches(&pcm[..end])) {
            "Börü".to_owned()
        } else if !heard {
            String::new()
        } else if let Some(dir) = &opts.onnx_dir {
            onnx(dir, &pcm[..end])?
        } else {
            let final_text = native.as_mut().unwrap().finalize()?;
            if !opts.panel && final_text.trim().is_empty() {
                last
            } else {
                final_text
            }
        };
        let addressed = buadive_core::turkish::addressed(&text);

        let command = addressed.unwrap_or(&text);
        let signal = buadive_voice::classify_speech_signal(command);
        let accepted = verifier.verify(&pcm[..end], signal == SteerSignal::Stop).should_accept_for_capture();
        awake |= accepted && addressed.is_some();
        let mut launched = None;
        let mut output = None;
        let action = if !heard {
            "silence"
        } else if !accepted {
            "speaker_rejected"
        } else if !awake {
            "standby"
        } else if addressed.is_some() && command.is_empty() {
            "wake"
        } else if signal == SteerSignal::Stop {
            "stop"
        } else if opts.background {
            let result = buadive_agent::background::execute(command, None, None).await;
            let ok = result.is_ok();
            output = Some(result.unwrap_or_else(|err| format!("{err:#}")));
            if ok { "background" } else { "rejected" }
        } else if let Some((app, false)) = buadive_core::turkish::launch(command) {
            if opts.execute && matches!(app, "notepad" | "calc") {
                launched = Some(AppCatalog::new_indexed().launch_shortcut(app)?);
            }
            app
        } else {
            "no_local_action"
        };
        if opts.panel && opts.standby {awake=action=="wake";}
        println!(
            "{}",
            serde_json::json!({
                "wav": file, "vad": vad.label(), "audio_ms": pcm.len()/16,
                "backend": if opts.panel {"panel"} else if native.is_some() { "transcribe.cpp" } else { "sherpa-onnx" },
                "transcript": text, "action": action, "launched": launched, "output": output,
                "steer": format!("{:?}", steerer.on_final(command)), "signal": format!("{signal:?}")
            })
        );
    }
    Ok(())
}
