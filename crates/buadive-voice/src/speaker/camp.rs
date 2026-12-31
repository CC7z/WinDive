//! WeSpeaker CAM++ (VoxCeleb, 16 kHz) using the same ORT runtime as the VAD.
use anyhow::{Result, ensure};
use ort::{session::Session, value::Tensor};
use parking_lot::Mutex;
use rustfft::{FftPlanner, num_complex::Complex32};
use std::{f32::consts::TAU, sync::OnceLock};

pub(super) const DIM: usize = 512;
const BINS: usize = 80;
static MODEL: OnceLock<Mutex<Session>> = OnceLock::new();

fn session() -> Result<&'static Mutex<Session>> {
    if let Some(s) = MODEL.get() {
        return Ok(s);
    }
    let path = std::env::current_exe()?
        .with_file_name("speaker")
        .join("speaker.onnx");
    ensure!(
        path.is_file(),
        "Eksik model {}. install-speaker.ps1 çalıştırın.",
        path.display()
    );
    let env = crate::silero::ensure_ort_env(&path)?;
    let s = Session::builder(&env)
        .map_err(|e| anyhow::anyhow!("{e}"))?
        .with_intra_threads(2)
        .map_err(|e| anyhow::anyhow!("{e}"))?
        .commit_from_file(&path)?;
    Ok(MODEL.get_or_init(|| Mutex::new(s)))
}

// Kaldi-style 25 ms frames, 10 ms shift, Hamming window and utterance mean normalization.
fn features(pcm: &[f32]) -> Vec<f32> {
    let fft = FftPlanner::new().plan_fft_forward(512);
    let mel = |hz: f32| (1.0 + hz / 700.0).ln();
    let weights: Vec<_> = (1..256)
        .filter_map(|k| {
            let bin = (mel(k as f32 * 16000. / 512.) - mel(20.)) / (mel(8000.) - mel(20.)) * 81.;
            (bin > 0.).then_some((k, bin.floor() as usize, bin.fract()))
        })
        .collect();
    let window: Vec<_> = (0..400)
        .map(|i| 0.54 - 0.46 * (TAU * i as f32 / 399.).cos())
        .collect();
    let mut spectrum = [Complex32::default(); 512];
    let mut scratch = vec![Complex32::default(); fft.get_inplace_scratch_len()];
    let mut feats = Vec::new();
    let mut sum = [0.; BINS];
    for frame in pcm.windows(400).step_by(160) {
        let dc = frame.iter().sum::<f32>() / 400.;
        let mut prev = frame[0] - dc;
        spectrum.fill(Complex32::default());
        for (i, x) in frame.iter().enumerate() {
            let sample = x - dc;
            spectrum[i].re = (sample - 0.97 * prev) * 32768. * window[i];
            prev = sample;
        }
        fft.process_with_scratch(&mut spectrum, &mut scratch);
        let mut energy = [0.; BINS + 2];
        for &(k, bin, w) in &weights {
            let p = spectrum[k].norm_sqr();
            energy[bin] += (1. - w) * p;
            energy[bin + 1] += w * p;
        }
        for j in 0..BINS {
            let v = energy[j + 1].max(f32::EPSILON).ln();
            sum[j] += v;
            feats.push(v);
        }
    }
    let frames = (feats.len() / BINS) as f32;
    for (i, v) in feats.iter_mut().enumerate() {
        *v -= sum[i % BINS] / frames;
    }
    feats
}

pub(super) fn embedding(pcm: &[f32]) -> Result<Vec<f32>> {
    // Trim leading and trailing silence. Ignore long clips beyond ten seconds.
    let voiced = |frame: &&[f32]| frame.iter().map(|x| x * x).sum::<f32>() > 0.004;
    let mut frames = pcm.chunks_exact(160);
    let start = frames
        .clone()
        .position(|f| voiced(&f))
        .unwrap_or(frames.len());
    let end = frames.rposition(|f| voiced(&f)).map_or(0, |n| n + 1);
    ensure!(end >= start + 40, "En az 400 ms konuşma gerekli");
    let samples = &pcm[start * 160..end.min(start + 1000) * 160];
    let feats = features(samples);
    let mut s = session()?.lock();
    let input = Tensor::from_array(([1, feats.len() / BINS, BINS], feats))?;
    let out = s.run(ort::inputs![input])?;
    let (_, data) = out[0].try_extract_tensor::<f32>()?;
    ensure!(
        data.len() == DIM && data.iter().all(|v| v.is_finite()),
        "Invalid speaker vector"
    );
    let mut v = data.to_vec();
    super::l2_normalize(&mut v);
    Ok(v)
}

#[cfg(test)]
mod tests {
    #[test]
    fn bins_are_mean_centered() {
        let f = super::features(
            &(0..16000)
                .map(|i| (i as f32 * 0.07).sin())
                .collect::<Vec<_>>(),
        );
        assert_eq!(f.len(), 98 * 80);
        for j in 0..80 {
            assert!(f.chunks(80).map(|a| a[j]).sum::<f32>().abs() < 0.01);
        }
    }
}
