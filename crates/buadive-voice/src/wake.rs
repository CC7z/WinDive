//! A short, isolated wake word can be hard for generative ASR. Compare its
//! spectral envelope locally before waiting for transcription. A match only
//! arms the next phrase and never authorizes an action or bypasses verification.
use buadive_core::{SteerEvent, SteeringHub};
use std::{f32::consts::PI, path::PathBuf, sync::atomic::Ordering};

type Pattern = Vec<[f32; 16]>;

fn pattern(samples: &[f32]) -> Option<Pattern> {
    if samples.len() > 32_000 {
        return None;
    }
    let peak = samples.iter().fold(0.0f32, |p, x| p.max(x.abs()));
    if peak < 0.008 {
        return None;
    }
    let start = samples.iter().position(|x| x.abs() > peak * 0.09)?;
    let end = samples.iter().rposition(|x| x.abs() > peak * 0.09)?;
    if !(2400..=19200).contains(&(end - start)) {
        return None;
    }
    let pcm = &samples[start.saturating_sub(160)..(end + 160).min(samples.len())];
    let mut frames = vec![];
    // Log-power filter bank at 16 kHz. Normalization suppresses mic gain.
    let coeff: [f32; 48] = std::array::from_fn(|i| {
        let hz = 130. * 1.083f32.powi(i as i32);
        2. * (2. * PI * hz / 16000.).cos()
    });
    for frame in pcm.windows(400).step_by(240) {
        let mut bins = [0f32; 16];
        for (i, &c) in coeff.iter().enumerate() {
            let (mut a, mut b) = (0., 0.);
            for pair in frame.windows(2) {
                let next = pair[1] - 0.94 * pair[0] + c * a - b;
                b = a;
                a = next;
            }
            bins[i / 3] += (a * a + b * b - c * a * b).max(0.);
        }
        for v in &mut bins {
            *v = (*v + peak * peak * 0.001).ln()
        }
        let avg = bins.iter().sum::<f32>() / 16.;
        let norm = bins
            .iter()
            .map(|x| (x - avg).powi(2))
            .sum::<f32>()
            .sqrt()
            .max(0.01);
        frames.push(bins.map(|x| (x - avg) / norm));
    }
    Some(frames)
}

fn distance(a: &Pattern, b: &Pattern) -> f32 {
    if a.len().min(b.len()) * 2 < a.len().max(b.len()) || b.is_empty() {
        return 1.;
    }
    let mut row = vec![f32::INFINITY; b.len() + 1];
    row[0] = 0.;
    for v in a {
        let mut before = row[0];
        row[0] = f32::INFINITY;
        for (j, w) in b.iter().enumerate() {
            let cost = 1. - v.iter().zip(w).map(|(x, y)| x * y).sum::<f32>();
            let old = row[j + 1];
            row[j + 1] = cost + before.min(0.05 + row[j].min(old));
            before = old;
        }
    }
    row[b.len()] / a.len().max(b.len()) as f32
}

fn path() -> Option<PathBuf> {
    Some(
        buadive_core::paths::local_data_root()?
            .join("Boru")
            .join("uyandirma.json"),
    )
}

#[derive(Default)]
pub struct Wake {
    patterns: Vec<Pattern>,
    training: Vec<Pattern>,
}

impl Wake {
    pub fn load() -> Self {
        let user = path()
            .filter(|p| p.metadata().is_ok_and(|m| m.len() < 65536))
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|data| serde_json::from_slice::<Vec<Pattern>>(&data).ok());
        Self {
            patterns: user.unwrap_or_else(|| {
                serde_json::from_str(include_str!("wake-tr.json")).unwrap_or_default()
            }),
            training: vec![],
        }
    }

    pub fn matches(&self, pcm: &[f32]) -> bool {
        pattern(pcm).is_some_and(|sample| self.patterns.iter().any(|p| distance(p, &sample) < 0.18))
    }

    pub fn teach(&mut self, pcm: &[f32], hub: &SteeringHub) {
        let announce = |s: &str| hub.send(SteerEvent::prepare_session(s));
        let Some(sample) = pattern(pcm) else {
            announce("Kısa bir kez Börü de.");
            return;
        };
        self.training.push(sample);
        if self.training.len() < 3 {
            announce(&format!(
                "Börü · {}/3 örnek. Tekrar söyle.",
                self.training.len()
            ));
            return;
        }
        hub.train_wake.store(false, Ordering::Release);
        self.patterns = std::mem::take(&mut self.training);
        let saved = path().is_some_and(|p| {
            if std::fs::create_dir_all(p.parent().unwrap()).is_err() {
                return false;
            }
            serde_json::to_vec(&self.patterns).is_ok_and(|data| std::fs::write(p, data).is_ok())
        });
        announce(if saved {
            "Börü telaffuzunu öğrendim."
        } else {
            "Telaffuz bu oturum için öğrenildi."
        });
    }

    pub fn reset_training(&mut self) {
        self.training.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wake_rejects_silence_and_non_speech() {
        let wake = Wake::load();
        assert!(!wake.matches(&[0.; 8000]));
        assert!(
            !wake.matches(
                &(0..8000)
                    .map(|i| (i as f32 * 0.3).sin())
                    .collect::<Vec<_>>()
            )
        );
    }
}

#[test]
fn bundled_wake_survives_gain_and_speed_changes() {
    let data = include_bytes!("../../../tests/voice-tr/boru.wav");
    let samples: Vec<f32> = data[44..]
        .chunks_exact(2)
        .map(|p| i16::from_le_bytes([p[0], p[1]]) as f32 / 65536.)
        .collect();
    let wake = Wake {
        patterns: serde_json::from_str(include_str!("wake-tr.json")).unwrap(),
        training: vec![],
    };
    for rate in [21600., 22050., 22500.] {
        let pcm: Vec<f32> = (0..)
            .map(|i| i as f32 * rate / 16000.)
            .take_while(|x| *x < samples.len() as f32 - 1.)
            .map(|x| {
                let i = x as usize;
                samples[i] + (samples[i + 1] - samples[i]) * (x - i as f32)
            })
            .collect();
        assert!(wake.matches(&pcm));
    }
}
