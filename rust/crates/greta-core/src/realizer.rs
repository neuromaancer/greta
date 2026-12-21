//! The Behavior Realizer's timing (`Realizer.performSignals`, contract `behavior-realizer-timing.md`): when a
//! request starts, which audio plays when, and when its last keyframe is, which the `end` feedback waits for. The
//! keyframes' values (frames) come in later stages; their times are those of Java's keyframe generators.

use std::cmp::Ordering;
use std::collections::BTreeSet;

use crate::signals::{Modality, Signal};

/// One keyframe: Java's class and modality, the signal it comes from, its offset in seconds from the request's
/// start, and how long it lasts when that counts for the end (audio, phonemes).
#[derive(Debug, Clone, PartialEq)]
pub struct Keyframe {
    pub class: &'static str,
    pub modality: &'static str,
    pub signal: String,
    pub offset: f64,
    pub duration: Option<f64>,
}

/// What one request gives.
#[derive(Debug, Clone, PartialEq)]
pub struct Realized {
    /// When the request starts on the core's clock, in seconds: the `start` feedback.
    pub absolute_start: f64,
    /// The latest keyframe time in seconds, kept across requests: the `end` feedback.
    pub last_keyframe: f64,
    /// Each audio, in time order: when it starts and its WAV bytes.
    pub audio: Vec<(f64, Vec<u8>)>,
}

/// The realizer's state across requests.
#[derive(Debug, Clone)]
pub struct Realizer {
    last_keyframe: f64,
}

impl Realizer {
    /// Java sets the last keyframe time to the clock when the realizer is made (`Realizer.java:86`).
    pub fn new(now: f64) -> Realizer {
        Realizer { last_keyframe: now }
    }

    /// Realizes `signals` in blend mode at `now` (`Realizer.java:184-218`): the keyframes sorted by offset; the
    /// request starts at `now`, later by the first offset if it is negative; the last keyframe time is only raised,
    /// to each keyframe's time and to the end of each audio and phoneme sequence.
    pub fn realize(&mut self, signals: &[Signal], now: f64) -> Result<Realized, String> {
        let mut keyframes = keyframes(signals)?;
        // Java's comparator, `(int) Math.signum(a - b)`, in a stable sort.
        keyframes.sort_by(|a, b| a.offset.partial_cmp(&b.offset).unwrap_or(Ordering::Equal));
        let first = keyframes.first().map_or(0.0, |k| k.offset);
        let absolute_start = now - if first < 0.0 { first } else { 0.0 };
        let mut audio = Vec::new();
        for keyframe in &keyframes {
            let at = keyframe.offset + absolute_start;
            if self.last_keyframe < at {
                self.last_keyframe = at;
            }
            if let Some(duration) = keyframe.duration
                && self.last_keyframe < at + duration
            {
                self.last_keyframe = at + duration;
            }
            if keyframe.class == "AudioKeyFrame"
                && let Some(spoken) = signals
                    .iter()
                    .find(|s| s.id == keyframe.signal)
                    .and_then(|s| s.audio.as_ref())
            {
                audio.push((at, spoken.wav.clone()));
            }
        }
        Ok(Realized {
            absolute_start,
            last_keyframe: self.last_keyframe,
            audio,
        })
    }
}

/// The keyframes of `signals`, modality by modality.
pub fn keyframes(signals: &[Signal]) -> Result<Vec<Keyframe>, String> {
    let mut keyframes = Vec::new();
    let mut face_frames = BTreeSet::new();
    for signal in signals {
        match signal.modality {
            Modality::Speech => speech(signal, &mut keyframes),
            Modality::Laugh => laugh(signal, &mut keyframes),
            Modality::Face => face(signal, &mut face_frames),
            other => {
                return Err(format!(
                    "realizer: {} signals are not ported yet",
                    other.name()
                ));
            }
        }
    }
    // `FaceKeyframeGenerator.generateKeyframes`: one AU keyframe per frame of the interpolator, at its time.
    for frame in face_frames {
        keyframes.push(Keyframe {
            class: "AUKeyFrame",
            modality: "face",
            signal: String::new(),
            offset: frame as f64 * FRAME_DURATION,
            duration: None,
        });
    }
    Ok(keyframes)
}

/// `Constants.FRAME_DURATION_SECONDS`.
const FRAME_DURATION: f64 = 1.0 / 25.0;

/// `FaceKeyframeGenerator.generateAUAPFrameFromAUItems`: the frame of a time, `(int)(time · 25)`.
fn frame_of(time: f64) -> i64 {
    (time * 25.0) as i64
}

/// A face blends five frames into the AU interpolator, one frame per number: start, attack, decay, sustain, end
/// (`FaceKeyframeGenerator`, `FaceSignal.schedule`). Attack, decay and sustain lie between start and end (checked on
/// the 31 recorded requests without gaze), so stage 1 places only the two that bound the face; the others come
/// with the face's values. Frames are kept with or without action units: empty ones are only cleaned before the
/// faces are blended (`findExistingAU`).
fn face(signal: &Signal, frames: &mut BTreeSet<i64>) {
    let start = signal.start_value();
    let end = signal.end.filter(|&end| end > 0.0).unwrap_or(start);
    frames.insert(frame_of(start));
    frames.insert(frame_of(end));
}

fn keyframe(class: &'static str, modality: &'static str, signal: &Signal, offset: f64) -> Keyframe {
    Keyframe {
        class,
        modality,
        signal: signal.id.clone(),
        offset,
        duration: None,
    }
}

/// `SpeechKeyframeGenerator`: at the speech's start, its keyframe, then its phonemes if it has any, then its audio
/// if it lasts at least a millisecond. A speech whose TTS failed has neither.
fn speech(signal: &Signal, out: &mut Vec<Keyframe>) {
    let start = signal.start_value();
    out.push(keyframe("SpeechKeyframe", "speech", signal, start));
    if let Some(spoken) = &signal.audio {
        out.push(Keyframe {
            duration: Some(spoken.phonemes),
            ..keyframe("PhonemSequence", "speech", signal, start)
        });
        if spoken.duration > 0.0 {
            out.push(Keyframe {
                duration: Some(spoken.duration),
                ..keyframe("AudioKeyFrame", "speech", signal, start)
            });
        }
    }
}

/// `LaughKeyframeGenerator`: at the laugh's start, its phonemes (whose duration Java does not count) and an audio
/// keyframe without audio (duration 0): a laugh ends where it starts.
fn laugh(signal: &Signal, out: &mut Vec<Keyframe>) {
    let start = signal.start_value();
    out.push(keyframe("LaughPhonemSequence", "laugh", signal, start));
    out.push(Keyframe {
        duration: Some(0.0),
        ..keyframe("AudioKeyFrame", "speech", signal, start)
    });
}
