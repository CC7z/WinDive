//! Local enrollment only. No recordings are written by the microphone path.
use super::*;
use anyhow::ensure;
use boruai_voice::{SpeakerProfile, SpeakerVerifier};

#[derive(clap::Subcommand)]
pub enum Command {
    /// Read three prompts into the default microphone, or supply at least three PCM16 WAVs.
    Enroll {
        wav: Vec<String>,
        #[arg(long, default_value_t = 0.50)]
        threshold: f32,
    },
    /// Compare a microphone sample or WAVs without executing commands.
    Check { wav: Vec<String> },
    /// Delete the local voice profile and switch filtering off.
    Forget,
}

fn mic(phrase: &str) -> Result<Vec<f32>> {
    eprintln!("Enter'a basıp 4 saniye içinde söyleyin\n  {phrase}");
    ensure!(
        std::io::stdin().read_line(&mut String::new())? > 0,
        "Giriş kapandı"
    );
    boruai_voice::capture::record_sample()
}
pub fn verifier(cfg: &boruai_core::VoiceConfig) -> SpeakerVerifier {
    SpeakerVerifier::new(
        cfg.speaker_filter_enabled,
        cfg.speaker_threshold,
        SpeakerProfile::load(&SpeakerProfile::default_path()),
    )
}
pub fn run(cmd: Command) -> Result<()> {
    let path = SpeakerProfile::default_path();
    let mut cfg = AppConfig::load();
    match cmd {
        Command::Enroll { wav, threshold } => {
            ensure!(
                (0.50..=0.95).contains(&threshold),
                "Eşik 0.50–0.95 aralığında olmalı"
            );
            let mut v = SpeakerVerifier::new(true, threshold, None);
            if wav.is_empty() {
                for phrase in [
                    "Börü, hesap makinesini aç.",
                    "Bugün hava çok güzel.",
                    "Börü, bana notlarımı oku.",
                ] {
                    v.enroll_neural("BörüAI", &mic(phrase)?)?;
                }
            } else {
                ensure!(wav.len() >= 3, "En az üç farklı kayıt gerekli");
                for file in wav {
                    v.enroll_neural("BörüAI", &load_pcm16_wav_resampled(&file)?.0)?;
                }
            }
            v.profile().unwrap().save(&path)?;
            cfg.voice.speaker_filter_enabled = true;
            cfg.voice.speaker_threshold = threshold;
            cfg.save()?;
            println!(
                "Ses filtresi açık. Profil {}. BörüAI'yü yeniden başlatın.",
                path.display()
            );
        }
        Command::Check { wav } => {
            let v = verifier(&cfg.voice);
            ensure!(
                cfg.voice.speaker_filter_enabled && v.profile().is_some(),
                "Önce speaker enroll çalıştırın"
            );
            if wav.is_empty() {
                println!("{:?}", v.verify(&mic("Börü, bu bir ses denemesi.")?, false));
            }
            for file in wav {
                println!(
                    "{file} {:?}",
                    v.verify(&load_pcm16_wav_resampled(&file)?.0, false)
                );
            }
        }
        Command::Forget => {
            SpeakerProfile::delete(&path)?;
            cfg.voice.speaker_filter_enabled = false;
            cfg.save()?;
            println!("Profil silindi. BörüAI'yü yeniden başlatın.");
        }
    }
    Ok(())
}
