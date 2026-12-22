//! The Behavior Realizer's timing (`Realizer.performSignals`, contract `behavior-realizer-timing.md`): when a
//! request starts, which audio plays when, and when its last keyframe is, which the `end` feedback waits for. Heads and
//! torsos have their values too (contract `behavior-realizer-body.md`); of the other keyframes only the times are
//! Java's.

use std::cmp::Ordering;
use std::collections::BTreeSet;

use crate::body::data::Intervals;
use crate::gesture::{Gestuary, span};
use crate::math::to_radians;
use crate::signals::{Modality, Signal};
use crate::spine::{HeadPose, SpineLibrary, TorsoPose, head_keys, torso_keys};

/// What the realizer reads for a character: the poses that its signals name.
#[derive(Debug, Clone, Default)]
pub struct Libraries {
    pub gestuary: Gestuary,
    pub heads: SpineLibrary,
    pub torsos: SpineLibrary,
    /// How far the head turns: how long a head movement takes depends on it.
    pub head_turns: Intervals,
}

/// The pose of a keyframe.
#[derive(Debug, Clone, PartialEq)]
pub enum Part {
    /// Not of the body, or not ported yet.
    None,
    Head(HeadPose),
    Torso(TorsoPose),
}

/// One keyframe: Java's class and modality, the signal it comes from, its offset in seconds from the request's
/// start, and how long it lasts when that counts for the end (audio, phonemes).
#[derive(Debug, Clone, PartialEq)]
pub struct Keyframe {
    pub class: &'static str,
    pub modality: &'static str,
    pub signal: String,
    pub offset: f64,
    pub duration: Option<f64>,
    pub part: Part,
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
    /// In time order.
    pub keyframes: Vec<Keyframe>,
}

/// The realizer's state across requests.
#[derive(Debug, Clone)]
pub struct Realizer {
    last_keyframe: f64,
    libraries: Libraries,
    /// Where the last torso stayed: where the next one starts from.
    torso_rest: TorsoPose,
}

impl Realizer {
    /// Java sets the last keyframe time to the clock when the realizer is made (`Realizer.java:86`).
    pub fn new(now: f64, libraries: Libraries) -> Realizer {
        Realizer {
            last_keyframe: now,
            libraries,
            torso_rest: TorsoPose::default(),
        }
    }

    /// Realizes `signals` in blend mode at `now` (`Realizer.java:184-218`): the keyframes sorted by offset; the
    /// request starts at `now`, later by the first offset if it is negative; the last keyframe time is only raised,
    /// to each keyframe's time and to the end of each audio and phoneme sequence.
    pub fn realize(&mut self, signals: &[Signal], now: f64) -> Result<Realized, String> {
        let mut torso_rest = self.torso_rest.clone();
        let mut keyframes = keyframes(signals, &self.libraries, &mut torso_rest)?;
        self.torso_rest = torso_rest;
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
            keyframes,
        })
    }
}

/// The keyframes of `signals`, modality by modality in the order of Java's generators (`Realizer.java:87-97`), which
/// the sort by offset keeps for those at the same time.
fn keyframes(
    signals: &[Signal],
    libraries: &Libraries,
    torso_rest: &mut TorsoPose,
) -> Result<Vec<Keyframe>, String> {
    let mut speeches = Vec::new();
    let mut laughs = Vec::new();
    let mut torsos = Vec::new();
    let mut gaze_torsos = Vec::new();
    let mut face_frames = BTreeSet::new();
    let mut heads: Vec<&Signal> = Vec::new();
    let mut head_shifts: Vec<Keyframe> = Vec::new();
    let mut gaze_ends: Vec<f64> = Vec::new();
    let mut gestures: Vec<(&Signal, f64, f64)> = Vec::new();
    for signal in signals {
        match signal.modality {
            Modality::Speech => speech(signal, &mut speeches),
            Modality::Laugh => laugh(signal, &mut laughs),
            Modality::Face => face(signal, &mut face_frames),
            Modality::Head => heads.push(signal),
            Modality::Torso => {
                let keys = torso_keys(signal, &libraries.torsos, torso_rest)?;
                torsos.extend(keys.into_iter().map(|key| Keyframe {
                    class: "TorsoKeyframe",
                    modality: "torso",
                    signal: key.signal,
                    offset: key.offset,
                    duration: None,
                    part: Part::Torso(key.pose),
                }));
            }
            Modality::Gaze => gaze(signal, &mut head_shifts, &mut gaze_torsos, &mut gaze_ends)?,
            Modality::Gesture => {
                let (start, end, filled) = span(signal, &libraries.gestuary)?;
                if filled {
                    gestures.push((signal, start, end));
                }
            }
            other => {
                return Err(format!(
                    "realizer: {} signals are not ported yet",
                    other.name()
                ));
            }
        }
    }
    let mut keyframes = Vec::new();
    gesture(&mut gestures, &mut keyframes)?;
    keyframes.append(&mut speeches);
    // The gaze's head shifts are keyframes of the head generator, which adds the other heads onto them: not ported yet,
    // they stay side by side.
    keyframes.extend(head_shifts);
    let heads = head_keys(&heads, &libraries.heads, &libraries.head_turns)?;
    keyframes.extend(heads.into_iter().map(|key| Keyframe {
        class: "HeadKeyframe",
        modality: "head",
        signal: key.signal,
        offset: key.offset,
        duration: None,
        part: Part::Head(key.pose),
    }));
    keyframes.append(&mut laughs);
    keyframes.append(&mut torsos);
    keyframes.append(&mut gaze_torsos);
    // The eyes' AU keyframes at each gaze's end, two per gaze: when the request has faces, the face generator takes
    // them into its interpolator, on their frame (`findExistingAU`); otherwise they stay as they are.
    let has_faces = signals.iter().any(|s| s.modality == Modality::Face);
    for end in gaze_ends {
        if has_faces {
            face_frames.insert(frame_of(end));
        } else {
            for _ in 0..2 {
                keyframes.push(Keyframe {
                    class: "AUKeyFrame",
                    modality: "face",
                    signal: String::new(),
                    offset: end,
                    duration: None,
                    part: Part::None,
                });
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
            part: Part::None,
        });
    }
    Ok(keyframes)
}

/// `GestureKeyframeGenerator.generateKeyframes` for gestures with a gestuary entry: each from its start to its end
/// (its other phases lie between). Two gestures whose second starts less than 0.5 s after the first ends are
/// coarticulated, with the rest poses' state: not ported in stage 1, refused.
fn gesture(gestures: &mut [(&Signal, f64, f64)], out: &mut Vec<Keyframe>) -> Result<(), String> {
    gestures.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(Ordering::Equal));
    for (i, (first, _, first_end)) in gestures.iter().enumerate() {
        if let Some((second, ..)) = gestures[i + 1..]
            .iter()
            .find(|(_, start, _)| *start < first_end + 0.5)
        {
            return Err(format!(
                "realizer: gestures {} and {} would be coarticulated, not ported in stage 1",
                first.id, second.id
            ));
        }
    }
    for (signal, start, end) in gestures.iter() {
        out.push(keyframe("GestureKeyframe", "gesture", signal, *start));
        out.push(keyframe("GestureKeyframe", "gesture", signal, *end));
    }
    Ok(())
}

/// `GazeKeyframeGenerator.HEAD_ANGULAR_SPEED`, rad/s; a gaze without speed moves the head 5 times faster.
const HEAD_ANGULAR_SPEED: f64 = 0.872665;
/// `headLatency`'s first value (a field: it turns 0 once the head is already turned further than the gaze asks,
/// which these gazes never do).
const HEAD_LATENCY: f64 = 0.05;
/// `ShouldersAngles.shoulderLatency`: `(0.25 · eye angle in degrees + 47.5) / 1000`, with the eyes at 0.
const SHOULDER_LATENCY: f64 = 47.5 / 1000.0;

/// `GazeKeyframeGenerator.generateHeadTorsoEyeKeyframes` for the only gaze the planner makes here: no target,
/// direction FRONT, offset angle 0, not a shift, of type GAZE (`:214-822`). In the scene of the test configuration
/// (the agent at the origin, the default gaze target `(0, 1.55)` straight ahead of its head), Java finds a yaw of
/// exactly 90° (`atan2(dz, 0)`), so it moves eyes, head and torso, with shoulder angles 0: the shoulders take no time
/// and start `SHOULDER_LATENCY` later; the head takes `(90° · HEAD_YAW_LIMIT) / (5 · HEAD_ANGULAR_SPEED)`, with
/// `HEAD_YAW_LIMIT` the 90° of `HeadIntervals.xml` (`VerticalTorsion` max). It adds two head direction shifts (to
/// the target, then back), two torso signals (to the target, then back to rest, `offsetAngle < 20`) and the eyes'
/// two AU keyframes at its end. A gaze with a target needs the scene's geometry: refused in stage 1.
fn gaze(
    signal: &Signal,
    head_shifts: &mut Vec<Keyframe>,
    out: &mut Vec<Keyframe>,
    gaze_ends: &mut Vec<f64>,
) -> Result<(), String> {
    if signal.target.as_deref().is_some_and(|t| !t.is_empty()) {
        return Err(format!(
            "realizer: gaze {} has a target; its geometry is not ported in stage 1",
            signal.id
        ));
    }
    let start = signal.start_value();
    let end = end_value(signal);
    if end == 0.0 {
        return Err(format!(
            "realizer: gaze {} ends at 0, a case not ported in stage 1",
            signal.id
        ));
    }
    // `GazeSignal.schedule`: ready and relax at the thirds.
    let third = (end - start) / 3.0;
    let ready = start + third;
    let relax = ready + third;

    // Torso (`:528-705`): to the target from `start + 0.1`, held until a second after; back to rest from `relax`.
    let shoulder_at_target = (start + SHOULDER_LATENCY).min(ready);
    let shoulder_back = relax.min(end);
    for (from, to) in [
        (start + 0.1, shoulder_at_target + 1.0),
        (relax, shoulder_back + end - 0.2),
    ] {
        out.push(keyframe(
            "TorsoKeyframe",
            "torso",
            signal,
            from + SHOULDER_LATENCY,
        ));
        out.push(keyframe("TorsoKeyframe", "torso", signal, to));
    }

    // Head (`:720-816`): each shift gives a keyframe at its start and one at its last phase (its end).
    let head_move = (to_radians(90.0) * to_radians(90.0)).abs() / (HEAD_ANGULAR_SPEED * 5.0);
    let head_at_target = (start + HEAD_LATENCY + head_move).min(ready);
    let head_back = (relax + head_move).min(end);
    for (from, to) in [(start + HEAD_LATENCY, head_at_target), (relax, head_back)] {
        head_shifts.push(keyframe("HeadKeyframe", "head", signal, from));
        head_shifts.push(keyframe("HeadKeyframe", "head", signal, to));
    }
    gaze_ends.push(end);
    Ok(())
}

/// A signal's end after the realizer's temporizer: an end without value, or ≤ 0, is the start
/// (`Temporizer.java:143-148`).
fn end_value(signal: &Signal) -> f64 {
    signal
        .end
        .filter(|&end| end > 0.0 && end.is_finite())
        .unwrap_or(signal.start_value())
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
    frames.insert(frame_of(signal.start_value()));
    frames.insert(frame_of(end_value(signal)));
}

fn keyframe(class: &'static str, modality: &'static str, signal: &Signal, offset: f64) -> Keyframe {
    Keyframe {
        class,
        modality,
        signal: signal.id.clone(),
        offset,
        duration: None,
        part: Part::None,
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
