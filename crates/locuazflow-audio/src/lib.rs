//! Audio input for LocuazFlow.
//!
//! Every speech engine in the project expects 16 kHz mono `f32` samples in
//! the range `-1.0..=1.0`. This crate turns WAV files (and, with the
//! `capture` feature, the microphone) into exactly that, and splits long
//! recordings at pauses ([`segment`]).

use std::path::Path;

#[cfg(feature = "capture")]
pub mod capture;
#[cfg(feature = "capture")]
pub mod feedback;
pub mod segment;

/// Sample rate every engine expects.
pub const TARGET_SAMPLE_RATE: u32 = 16_000;

/// Errors from loading or converting audio.
#[derive(Debug, thiserror::Error)]
pub enum AudioError {
    /// The WAV file could not be read or decoded.
    #[error("could not read WAV file: {0}")]
    Wav(#[from] hound::Error),
    /// The WAV file uses a sample format this crate does not handle.
    #[error("unsupported WAV format: {0}")]
    Unsupported(String),
    /// The microphone could not be opened or read.
    #[error("microphone error: {0}")]
    Capture(String),
}

/// Mono audio at a known sample rate.
#[derive(Clone, Debug, PartialEq)]
pub struct AudioBuffer {
    /// Mono samples in `-1.0..=1.0`.
    pub samples: Vec<f32>,
    /// Samples per second.
    pub sample_rate: u32,
}

impl AudioBuffer {
    /// Length of the audio in seconds.
    pub fn duration_seconds(&self) -> f32 {
        if self.sample_rate == 0 {
            return 0.0;
        }
        self.samples.len() as f32 / self.sample_rate as f32
    }

    /// Returns this audio at `target` Hz, resampled if needed.
    pub fn resampled(&self, target: u32) -> AudioBuffer {
        AudioBuffer {
            samples: resample_linear(&self.samples, self.sample_rate, target),
            sample_rate: target,
        }
    }

    /// Returns a copy of the samples in `range`, at the same sample rate.
    ///
    /// The range is clamped to the buffer, so it never panics.
    pub fn slice(&self, range: std::ops::Range<usize>) -> AudioBuffer {
        let end = range.end.min(self.samples.len());
        let start = range.start.min(end);
        AudioBuffer {
            samples: self.samples[start..end].to_vec(),
            sample_rate: self.sample_rate,
        }
    }

    /// Returns this audio at [`TARGET_SAMPLE_RATE`].
    pub fn to_engine_format(&self) -> AudioBuffer {
        self.resampled(TARGET_SAMPLE_RATE)
    }
}

/// Reads a WAV file and mixes it down to mono, keeping its sample rate.
///
/// # Errors
///
/// Returns [`AudioError`] if the file cannot be opened or uses an
/// unsupported sample format.
pub fn read_wav(path: impl AsRef<Path>) -> Result<AudioBuffer, AudioError> {
    let mut reader = hound::WavReader::open(path)?;
    let spec = reader.spec();
    let interleaved: Vec<f32> = match (spec.sample_format, spec.bits_per_sample) {
        (hound::SampleFormat::Float, 32) => reader.samples::<f32>().collect::<Result<_, _>>()?,
        (hound::SampleFormat::Int, bits @ (8 | 16 | 24 | 32)) => {
            let scale = (1_i64 << (bits - 1)) as f32;
            reader
                .samples::<i32>()
                .map(|s| s.map(|v| v as f32 / scale))
                .collect::<Result<_, _>>()?
        }
        (format, bits) => {
            return Err(AudioError::Unsupported(format!("{format:?} {bits}-bit")));
        }
    };
    Ok(AudioBuffer {
        samples: downmix(&interleaved, spec.channels),
        sample_rate: spec.sample_rate,
    })
}

/// Writes mono audio to a 16-bit PCM WAV file.
///
/// # Errors
///
/// Returns [`AudioError::Wav`] if the file cannot be written.
pub fn write_wav(path: impl AsRef<Path>, audio: &AudioBuffer) -> Result<(), AudioError> {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: audio.sample_rate,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(path, spec)?;
    for &s in &audio.samples {
        writer.write_sample((s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16)?;
    }
    writer.finalize()?;
    Ok(())
}

/// Averages interleaved channels into one.
pub fn downmix(interleaved: &[f32], channels: u16) -> Vec<f32> {
    let channels = usize::from(channels.max(1));
    if channels == 1 {
        return interleaved.to_vec();
    }
    interleaved
        .chunks_exact(channels)
        .map(|frame| frame.iter().sum::<f32>() / channels as f32)
        .collect()
}

/// Linear-interpolation resampler.
///
/// Good enough for speech recognition, which only needs content below 8 kHz;
/// a band-limited resampler can replace it later without changing callers.
pub fn resample_linear(samples: &[f32], from: u32, to: u32) -> Vec<f32> {
    if from == to || samples.is_empty() || from == 0 || to == 0 {
        return samples.to_vec();
    }
    let ratio = f64::from(from) / f64::from(to);
    let out_len = ((samples.len() as f64) / ratio).round() as usize;
    let last = samples.len() - 1;
    (0..out_len)
        .map(|i| {
            let pos = i as f64 * ratio;
            let idx = pos.floor() as usize;
            if idx >= last {
                return samples[last];
            }
            let frac = (pos - idx as f64) as f32;
            samples[idx] * (1.0 - frac) + samples[idx + 1] * frac
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn downmix_stereo_averages_channels() {
        assert_eq!(downmix(&[1.0, 0.0, 0.5, 0.5], 2), vec![0.5, 0.5]);
    }

    #[test]
    fn resample_halves_length_from_32k_to_16k() {
        let input: Vec<f32> = (0..32_000).map(|i| i as f32 / 32_000.0).collect();
        let out = resample_linear(&input, 32_000, 16_000);
        assert_eq!(out.len(), 16_000);
        assert!((out[8_000] - 0.5).abs() < 1e-3);
    }

    #[test]
    fn resample_same_rate_is_identity() {
        let input = vec![0.1, 0.2, 0.3];
        assert_eq!(resample_linear(&input, 16_000, 16_000), input);
    }

    #[test]
    fn wav_round_trip() {
        let dir = std::env::temp_dir().join(format!("locuazflow-audio-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("tone.wav");
        let audio = AudioBuffer {
            samples: (0..1600).map(|i| ((i as f32) * 0.05).sin() * 0.5).collect(),
            sample_rate: 16_000,
        };
        write_wav(&path, &audio).unwrap();
        let back = read_wav(&path).unwrap();
        assert_eq!(back.sample_rate, 16_000);
        assert_eq!(back.samples.len(), 1600);
        assert!((back.duration_seconds() - 0.1).abs() < 1e-6);
        assert!((back.samples[10] - audio.samples[10]).abs() < 1e-3);
        std::fs::remove_dir_all(dir).ok();
    }
}
