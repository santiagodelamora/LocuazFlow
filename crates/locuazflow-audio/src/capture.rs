//! Microphone capture through `cpal`.
//!
//! [`Recorder`] records from the default input device until it is stopped,
//! which is what push-to-talk and toggle dictation need. The stream lives on
//! its own thread because `cpal::Stream` is not `Send` on every platform.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, Sample, SampleFormat, SizedSample};

use crate::{AudioBuffer, AudioError, downmix, segment::rms};

/// Hard limit on one recording, so a forgotten toggle cannot fill memory.
/// Ten minutes of 48 kHz stereo `f32` is about 220 MB.
pub const MAX_RECORDING: Duration = Duration::from_secs(10 * 60);

/// A recording in progress. Call [`Recorder::stop`] to get the audio.
pub struct Recorder {
    stop_tx: mpsc::Sender<()>,
    thread: Option<JoinHandle<Result<AudioBuffer, AudioError>>>,
    level: Arc<AtomicU32>,
}

impl Recorder {
    /// Opens the default input device and starts recording.
    ///
    /// # Errors
    ///
    /// Returns [`AudioError::Capture`] if there is no input device or the
    /// stream cannot be opened.
    pub fn start() -> Result<Self, AudioError> {
        let (stop_tx, stop_rx) = mpsc::channel::<()>();
        let (ready_tx, ready_rx) = mpsc::channel::<Result<(), AudioError>>();
        let level = Arc::new(AtomicU32::new(0));
        let thread_level = level.clone();
        let thread = std::thread::Builder::new()
            .name("locuazflow-mic".into())
            .spawn(move || run_stream(&stop_rx, &ready_tx, &thread_level))
            .map_err(|e| AudioError::Capture(e.to_string()))?;
        match ready_rx.recv() {
            Ok(Ok(())) => Ok(Self {
                stop_tx,
                thread: Some(thread),
                level,
            }),
            Ok(Err(e)) => {
                let _ = thread.join();
                Err(e)
            }
            Err(_) => Err(AudioError::Capture(
                "microphone thread ended unexpectedly".into(),
            )),
        }
    }

    /// Current input level (RMS of the last callback), `0.0..=1.0`.
    ///
    /// Useful for a level meter that shows the microphone is working.
    pub fn level(&self) -> f32 {
        f32::from_bits(self.level.load(Ordering::Relaxed))
    }

    /// Stops recording and returns everything captured, mixed to mono at
    /// the device's native sample rate.
    ///
    /// # Errors
    ///
    /// Returns [`AudioError::Capture`] if the stream failed.
    pub fn stop(mut self) -> Result<AudioBuffer, AudioError> {
        self.finish()
    }

    fn finish(&mut self) -> Result<AudioBuffer, AudioError> {
        let _ = self.stop_tx.send(());
        match self.thread.take() {
            Some(thread) => thread
                .join()
                .map_err(|_| AudioError::Capture("microphone thread panicked".into()))?,
            None => Err(AudioError::Capture("recording already stopped".into())),
        }
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        if self.thread.is_some() {
            let _ = self.finish();
        }
    }
}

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
    let recorder = Recorder::start()?;
    std::thread::sleep(duration);
    recorder.stop()
}

fn run_stream(
    stop_rx: &mpsc::Receiver<()>,
    ready_tx: &mpsc::Sender<Result<(), AudioError>>,
    level: &Arc<AtomicU32>,
) -> Result<AudioBuffer, AudioError> {
    let opened = open_stream(level.clone());
    let (stream, buffer, channels, sample_rate) = match opened {
        Ok(parts) => {
            let _ = ready_tx.send(Ok(()));
            parts
        }
        Err(e) => {
            let _ = ready_tx.send(Err(AudioError::Capture(e.to_string())));
            return Err(e);
        }
    };
    // Either an explicit stop or the owner going away ends the recording.
    let _ = stop_rx.recv_timeout(MAX_RECORDING);
    drop(stream);
    level.store(0, Ordering::Relaxed);

    let interleaved = std::mem::take(&mut *buffer.lock().expect("capture buffer poisoned"));
    Ok(AudioBuffer {
        samples: downmix(&interleaved, channels),
        sample_rate,
    })
}

type Opened = (cpal::Stream, Arc<Mutex<Vec<f32>>>, u16, u32);

fn open_stream(level: Arc<AtomicU32>) -> Result<Opened, AudioError> {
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
        SampleFormat::I16 => build::<i16>(&device, supported.into(), buffer.clone(), level),
        SampleFormat::I32 => build::<i32>(&device, supported.into(), buffer.clone(), level),
        SampleFormat::F32 => build::<f32>(&device, supported.into(), buffer.clone(), level),
        other => {
            return Err(AudioError::Capture(format!(
                "unsupported sample format {other}"
            )));
        }
    }?;
    stream
        .play()
        .map_err(|e| AudioError::Capture(e.to_string()))?;
    Ok((stream, buffer, channels, sample_rate))
}

fn build<T>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    buffer: Arc<Mutex<Vec<f32>>>,
    level: Arc<AtomicU32>,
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
                    let start = buf.len();
                    buf.extend(data.iter().map(|&s| f32::from_sample(s)));
                    level.store(rms(&buf[start..]).to_bits(), Ordering::Relaxed);
                }
            },
            |err| eprintln!("microphone stream error: {err}"),
            None,
        )
        .map_err(|e| AudioError::Capture(e.to_string()))
}
