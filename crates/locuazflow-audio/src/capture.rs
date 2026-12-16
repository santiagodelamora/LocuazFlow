//! Microphone capture through `cpal`.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, Sample, SampleFormat, SizedSample};

use crate::{AudioBuffer, AudioError, downmix};

/// Records `duration` of audio from the default input device.
///
/// The result keeps the device's native sample rate; call
/// [`AudioBuffer::to_engine_format`] before handing it to an engine.
///
/// # Errors
///
/// Returns [`AudioError::Capture`] if there is no input device or the
/// stream cannot be opened.
pub fn record(duration: Duration) -> Result<AudioBuffer, AudioError> {
    let host = cpal::default_host();
    let device = host
        .default_input_device()
        .ok_or_else(|| AudioError::Capture("no input device found".into()))?;
    let supported = device
        .default_input_config()
        .map_err(|e| AudioError::Capture(e.to_string()))?;
    let channels = supported.channels();
    let sample_rate = supported.sample_rate();
    let buffer: Arc<Mutex<Vec<f32>>> = Arc::default();

    let stream = match supported.sample_format() {
        SampleFormat::I16 => build::<i16>(&device, supported.into(), buffer.clone()),
        SampleFormat::I32 => build::<i32>(&device, supported.into(), buffer.clone()),
        SampleFormat::F32 => build::<f32>(&device, supported.into(), buffer.clone()),
        other => {
            return Err(AudioError::Capture(format!(
                "unsupported sample format {other}"
            )));
        }
    }?;
    stream
        .play()
        .map_err(|e| AudioError::Capture(e.to_string()))?;
    std::thread::sleep(duration);
    drop(stream);

    let interleaved = std::mem::take(&mut *buffer.lock().expect("capture buffer poisoned"));
    Ok(AudioBuffer {
        samples: downmix(&interleaved, channels),
        sample_rate,
    })
}

fn build<T>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    buffer: Arc<Mutex<Vec<f32>>>,
) -> Result<cpal::Stream, AudioError>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    device
        .build_input_stream(
            config,
            move |data: &[T], _: &cpal::InputCallbackInfo| {
                if let Ok(mut buf) = buffer.lock() {
                    buf.extend(data.iter().map(|&s| f32::from_sample(s)));
                }
            },
            |err| eprintln!("microphone stream error: {err}"),
            None,
        )
        .map_err(|e| AudioError::Capture(e.to_string()))
}
