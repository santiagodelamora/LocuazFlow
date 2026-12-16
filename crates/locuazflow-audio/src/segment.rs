//! Splitting long recordings at pauses.
//!
//! Parakeet and Whisper are trained on clips of up to about 20–30 seconds;
//! longer audio gets slower and less accurate. This module cuts a recording
//! into chunks of at most `max_seconds`, choosing the quietest moment near
//! the end of each window so cuts fall between words. It is a plain energy
//! detector: no model file, no extra dependency, and fast enough to run on
//! every dictation.

use std::ops::Range;

use crate::AudioBuffer;

/// How to split a recording.
#[derive(Clone, Debug, PartialEq)]
pub struct SegmentOptions {
    /// Longest chunk to produce, in seconds.
    pub max_seconds: f32,
    /// Shortest chunk worth cutting, in seconds. A cut is never placed
    /// earlier than this inside a window.
    pub min_seconds: f32,
    /// Length of the analysis frame, in milliseconds.
    pub frame_ms: u32,
    /// Frames whose RMS is below this fraction of the recording's loudest
    /// frame count as silence when trimming the start and the end.
    pub silence_ratio: f32,
}

impl Default for SegmentOptions {
    fn default() -> Self {
        Self {
            max_seconds: 20.0,
            min_seconds: 8.0,
            frame_ms: 30,
            silence_ratio: 0.05,
        }
    }
}

/// Context kept around speech and averaged when looking for pauses.
const PAD_MS: u32 = 200;

/// Moving average over `radius` frames on each side.
fn smooth(levels: &[f32], radius: usize) -> Vec<f32> {
    (0..levels.len())
        .map(|i| {
            let lo = i.saturating_sub(radius);
            let hi = (i + radius + 1).min(levels.len());
            levels[lo..hi].iter().sum::<f32>() / (hi - lo) as f32
        })
        .collect()
}

/// Root-mean-square level of `samples`, in `0.0..=1.0` for normalised audio.
pub fn rms(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).sqrt()
}

/// Returns the sample ranges to transcribe, in order.
///
/// Leading and trailing silence is dropped. Audio shorter than
/// `max_seconds` comes back as a single range. An empty or silent buffer
/// returns no ranges.
pub fn split_at_pauses(audio: &AudioBuffer, options: &SegmentOptions) -> Vec<Range<usize>> {
    let frame = (audio.sample_rate as usize * options.frame_ms as usize / 1000).max(1);
    let levels: Vec<f32> = audio.samples.chunks(frame).map(rms).collect();
    let peak = levels.iter().copied().fold(0.0_f32, f32::max);
    if peak <= f32::EPSILON {
        return Vec::new();
    }
    let threshold = peak * options.silence_ratio;
    let Some(first) = levels.iter().position(|&l| l > threshold) else {
        return Vec::new();
    };
    let last = levels.iter().rposition(|&l| l > threshold).unwrap_or(first);
    // Keep some context on each side so soft word edges are not clipped.
    let pad = (PAD_MS / options.frame_ms).max(1) as usize;
    let start_frame = first.saturating_sub(pad);
    let end_frame = (last + 1 + pad).min(levels.len());
    let smoothed = smooth(&levels, pad);

    let frames_per_second = 1000.0 / options.frame_ms as f32;
    let max_frames = ((options.max_seconds * frames_per_second) as usize).max(1);
    let min_frames = ((options.min_seconds * frames_per_second) as usize).min(max_frames);

    let mut ranges = Vec::new();
    let mut cursor = start_frame;
    while end_frame - cursor > max_frames {
        // Quietest point in the window, judged on smoothed levels so the cut
        // lands in the middle of a pause rather than at the tail of a word.
        // On ties prefer the latest one so chunks stay long.
        let window = &smoothed[cursor + min_frames..cursor + max_frames];
        let offset = window
            .iter()
            .enumerate()
            .fold(
                (0, f32::INFINITY),
                |best, (i, &l)| {
                    if l <= best.1 { (i, l) } else { best }
                },
            )
            .0;
        let cut = cursor + min_frames + offset;
        ranges.push(cursor * frame..cut * frame);
        cursor = cut;
    }
    ranges.push(cursor * frame..(end_frame * frame).min(audio.samples.len()));
    ranges
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 16_000;

    fn tone(seconds: f32) -> Vec<f32> {
        (0..(seconds * RATE as f32) as usize)
            .map(|i| (i as f32 * 0.07).sin() * 0.5)
            .collect()
    }

    fn silence(seconds: f32) -> Vec<f32> {
        vec![0.0; (seconds * RATE as f32) as usize]
    }

    fn buffer(parts: &[Vec<f32>]) -> AudioBuffer {
        AudioBuffer {
            samples: parts.concat(),
            sample_rate: RATE,
        }
    }

    #[test]
    fn silent_audio_has_no_segments() {
        let audio = buffer(&[silence(3.0)]);
        assert!(split_at_pauses(&audio, &SegmentOptions::default()).is_empty());
    }

    #[test]
    fn short_audio_is_one_trimmed_segment() {
        let audio = buffer(&[silence(1.0), tone(4.0), silence(1.0)]);
        let ranges = split_at_pauses(&audio, &SegmentOptions::default());
        assert_eq!(ranges.len(), 1);
        let r = &ranges[0];
        let start = r.start as f32 / RATE as f32;
        let end = r.end as f32 / RATE as f32;
        assert!((0.7..=1.0).contains(&start), "start {start}");
        assert!((5.0..=5.3).contains(&end), "end {end}");
    }

    #[test]
    fn long_audio_is_cut_at_the_pause() {
        // 12 s speech, 0.6 s pause, 12 s speech: the cut must land in the
        // middle of the pause.
        let audio = buffer(&[tone(12.0), silence(0.6), tone(12.0)]);
        let ranges = split_at_pauses(&audio, &SegmentOptions::default());
        assert_eq!(ranges.len(), 2);
        let cut = ranges[0].end as f32 / RATE as f32;
        assert!((12.15..=12.45).contains(&cut), "cut at {cut} s");
        assert_eq!(ranges[0].end, ranges[1].start);
    }

    #[test]
    fn chunks_never_exceed_the_maximum() {
        let audio = buffer(&[tone(65.0)]);
        let options = SegmentOptions::default();
        let ranges = split_at_pauses(&audio, &options);
        assert!(ranges.len() >= 4);
        for r in &ranges {
            let seconds = (r.end - r.start) as f32 / RATE as f32;
            assert!(seconds <= options.max_seconds + 0.05, "{seconds} s");
        }
        assert_eq!(ranges.last().unwrap().end, audio.samples.len());
    }

    #[test]
    fn rms_of_constant_signal() {
        assert!((rms(&[0.5, -0.5, 0.5, -0.5]) - 0.5).abs() < 1e-6);
        assert_eq!(rms(&[]), 0.0);
    }
}
