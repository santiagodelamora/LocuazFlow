//! Short tones that tell the user recording started or stopped, for when
//! the LocuazFlow window is hidden behind the app they are dictating into.

use std::f32::consts::TAU;
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample};

/// Plays a soft sine tone on the default output device without blocking.
///
/// Errors (no speakers, busy device) are ignored: the tone is a courtesy.
pub fn beep(frequency: f32, duration: Duration) {
    let _ = std::thread::Builder::new()
        .name("locuazflow-beep".into())
        .spawn(move || {
            if let Err(e) = play(frequency, duration) {
                eprintln!("could not play tone: {e}");
            }
        });
}

/// Samples of a tone with 10 ms fades, at `rate` Hz, mono, peak 0.2.
pub fn tone(frequency: f32, duration: Duration, rate: u32) -> Vec<f32> {
    let n = (duration.as_secs_f32() * rate as f32) as usize;
    let fade = (rate as usize / 100).min(n / 2).max(1);
    (0..n)
        .map(|i| {
            let envelope = (i.min(n - 1 - i) as f32 / fade as f32).min(1.0);
            (TAU * frequency * i as f32 / rate as f32).sin() * 0.2 * envelope
        })
        .collect()
}

fn play(frequency: f32, duration: Duration) -> Result<(), String> {
    let device = cpal::default_host()
        .default_output_device()
        .ok_or("no output device")?;
    let supported = device.default_output_config().map_err(|e| e.to_string())?;
    let samples = tone(frequency, duration, supported.sample_rate());
    let channels = usize::from(supported.channels());
    let stream = match supported.sample_format() {
        SampleFormat::F32 => build::<f32>(&device, supported.into(), samples, channels),
        SampleFormat::I16 => build::<i16>(&device, supported.into(), samples, channels),
        SampleFormat::I32 => build::<i32>(&device, supported.into(), samples, channels),
        other => return Err(format!("unsupported sample format {other}")),
    }?;
    stream.play().map_err(|e| e.to_string())?;
    std::thread::sleep(duration + Duration::from_millis(80));
    Ok(())
}

fn build<T>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    samples: Vec<f32>,
    channels: usize,
) -> Result<cpal::Stream, String>
where
    T: SizedSample + FromSample<f32>,
{
    let mut position = 0;
    device
        .build_output_stream(
            config,
            move |out: &mut [T], _: &cpal::OutputCallbackInfo| {
                for frame in out.chunks_mut(channels.max(1)) {
                    let value = samples.get(position).copied().unwrap_or(0.0);
                    position += 1;
                    for s in frame {
                        *s = T::from_sample(value);
                    }
                }
            },
            |err| eprintln!("speaker stream error: {err}"),
            None,
        )
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tone_has_the_right_length_and_fades() {
        let t = tone(880.0, Duration::from_millis(100), 16_000);
        assert_eq!(t.len(), 1600);
        assert_eq!(t[0], 0.0);
        assert!(t.iter().all(|s| s.abs() <= 0.2 + 1e-6));
        assert!(t.last().unwrap().abs() < 0.01);
    }
}
