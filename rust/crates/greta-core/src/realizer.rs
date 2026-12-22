//! The Behavior Realizer's timing (`Realizer.performSignals`, contract `behavior-realizer-timing.md`): when a
//! request starts, which audio plays when, and when its last keyframe is, which the `end` feedback waits for. The
//! keyframes of the head, the torso and the hands have their poses too (contract `behavior-realizer-body.md`); of the
//! others only the times are Java's.

use std::cmp::Ordering;
use std::collections::BTreeSet;

use crate::body::data::Intervals;
use crate::face::units::FaceLibrary;
use crate::gesture::{Gestuary, HandPose, Scheduled, hand_keys, rest_pose, schedule};
use crate::math::to_radians;
use crate::signals::{Modality, Signal};
use crate::speech::{Phoneme, lasting};
use crate::spine::{
    Angle, Direction, HeadPose, Key, Move, SpineLibrary, TorsoPose, head_keys, torso_keys,
    torso_move,
};

/// What the realizer reads for a character: the poses that its signals name.
#[derive(Debug, Clone, Default)]
pub struct Libraries {
    pub gestuary: Gestuary,
    pub heads: SpineLibrary,
    pub torsos: SpineLibrary,
    /// How far the head turns: how long a head movement takes depends on it.
    pub head_turns: Intervals,
    pub faces: FaceLibrary,
}

/// What a keyframe holds.
#[derive(Debug, Clone, PartialEq)]
pub enum Part {
    /// Nothing, or not ported yet.
    None,
    Head(HeadPose),
    Torso(TorsoPose),
    Hand(HandPose),
    Phonemes(Vec<Phoneme>),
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
    body: BodyState,
}

/// What a request leaves to the next one.
#[derive(Debug, Clone)]
struct BodyState {
    /// Where the last torso stayed: where the next one starts from.
    torso_rest: TorsoPose,
    /// How long after a gaze starts the head follows, seconds (`GazeKeyframeGenerator.headLatency`).
    head_latency: f64,
}

impl Realizer {
    /// Java sets the last keyframe time to the clock when the realizer is made (`Realizer.java:86`).
    pub fn new(now: f64, libraries: Libraries) -> Realizer {
        Realizer {
            last_keyframe: now,
            libraries,
            body: BodyState {
                torso_rest: TorsoPose::default(),
                head_latency: 0.05,
            },
        }
    }

    /// Realizes `signals` in blend mode at `now` (`Realizer.java:184-218`): the keyframes sorted by offset; the
    /// request starts at `now`, later by the first offset if it is negative; the last keyframe time is only raised,
    /// to each keyframe's time and to the end of each audio and phoneme sequence. `neck_yaw` is how far the neck is
    /// turned at `now`, in radians, negative to the right.
    pub fn realize(
        &mut self,
        signals: &[Signal],
        neck_yaw: f64,
        now: f64,
    ) -> Result<Realized, String> {
        let mut body = self.body.clone();
        let mut keyframes = keyframes(signals, &self.libraries, neck_yaw, &mut body)?;
        self.body = body;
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
    neck_yaw: f64,
    state: &mut BodyState,
) -> Result<Vec<Keyframe>, String> {
    let mut speeches = Vec::new();
    let mut laughs = Vec::new();
    let mut torsos = Vec::new();
    let mut face_frames = BTreeSet::new();
    let mut heads: Vec<&Signal> = Vec::new();
    let mut gazes: Vec<Gaze> = Vec::new();
    let mut gestures: Vec<(&Signal, Scheduled)> = Vec::new();
    for signal in signals {
        match signal.modality {
            Modality::Speech => speech(signal, &mut speeches),
            Modality::Laugh => laugh(signal, &mut laughs),
            Modality::Face => face(signal, &mut face_frames),
            Modality::Head => heads.push(signal),
            Modality::Torso => torsos.extend(torso_move(signal, &libraries.torsos)?),
            Modality::Gaze => {
                // For good: Java's field stays 0 (known bug 4 of the contract).
                if neck_yaw < 0.0 {
                    state.head_latency = 0.0;
                }
                gazes.push(gaze(signal, state.head_latency)?);
            }
            Modality::Gesture => {
                let scheduled = schedule(signal, &libraries.gestuary)?;
                gestures.extend(scheduled.map(|scheduled| (signal, scheduled)));
            }
            other => {
                return Err(format!(
                    "realizer: {} signals are not ported yet",
                    other.name()
                ));
            }
        }
    }
    // The gazes give their moves to the generators of the head and the torso, after the planner's own. Java takes them
    // by their end, which changes nothing: each leaves both at rest.
    let mut shifts = Vec::new();
    for gaze in &gazes {
        shifts.extend(gaze.heads.clone());
        torsos.extend(gaze.torsos.clone());
    }
    let mut keyframes = hands(gestures, &libraries.gestuary)?;
    keyframes.append(&mut speeches);
    let heads = head_keys(&heads, shifts, &libraries.heads, &libraries.head_turns)?;
    keyframes.extend(posed(heads, "HeadKeyframe", "head", Part::Head));
    keyframes.append(&mut laughs);
    let torsos = torso_keys(torsos, &mut state.torso_rest);
    keyframes.extend(posed(torsos, "TorsoKeyframe", "torso", Part::Torso));
    // The eyes' AU keyframes at each gaze's end, two per gaze: when the request has faces, the face generator takes
    // them into its interpolator, on their frame (`findExistingAU`); otherwise they stay as they are.
    let has_faces = signals.iter().any(|s| s.modality == Modality::Face);
    for Gaze { end, .. } in gazes {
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

fn posed<P>(
    keys: Vec<Key<P>>,
    class: &'static str,
    modality: &'static str,
    part: fn(P) -> Part,
) -> impl Iterator<Item = Keyframe> {
    keys.into_iter().map(move |key| Keyframe {
        class,
        modality,
        signal: key.signal,
        offset: key.offset,
        duration: None,
        part: part(key.pose),
    })
}

/// `GestureKeyframeGenerator.generateKeyframes` for gestures with a gestuary entry. Two gestures whose second starts
/// less than 0.5 s after the first ends are coarticulated: not ported, refused.
fn hands(
    mut gestures: Vec<(&Signal, Scheduled)>,
    gestuary: &Gestuary,
) -> Result<Vec<Keyframe>, String> {
    gestures.sort_by(|a, b| a.1.start.total_cmp(&b.1.start));
    for (i, (first, times)) in gestures.iter().enumerate() {
        if let Some((second, _)) = gestures[i + 1..]
            .iter()
            .find(|(_, second)| second.start < times.end + 0.5)
        {
            return Err(format!(
                "realizer: gestures {} and {} would be coarticulated, not ported",
                first.id, second.id
            ));
        }
    }
    let rest = rest_pose(gestuary);
    let mut next_object = 2;
    let mut keys = Vec::new();
    for (signal, times) in &gestures {
        keys.extend(hand_keys(signal, times, &rest, &mut next_object));
    }
    Ok(posed(keys, "GestureKeyframe", "gesture", Part::Hand).collect())
}

/// `GazeKeyframeGenerator.HEAD_ANGULAR_SPEED`, rad/s; a gaze without speed moves the head 5 times faster.
const HEAD_ANGULAR_SPEED: f64 = 0.872665;
/// `ShouldersAngles.shoulderLatency`: `(0.25 · eye angle in degrees + 47.5) / 1000`, with the eyes at 0.
const SHOULDER_LATENCY: f64 = 47.5 / 1000.0;

/// What a gaze makes the body do.
struct Gaze {
    end: f64,
    heads: [Move<HeadPose>; 2],
    torsos: [Move<TorsoPose>; 2],
}

/// `GazeKeyframeGenerator.generateHeadTorsoEyeKeyframes` for the only gaze the planner makes here: no target,
/// direction FRONT, offset angle 0, not a shift, of type GAZE (`:214-822`). In the scene of the test configuration
/// (the agent at the origin, the default gaze target `(0, 1.55)` straight ahead of its head), Java finds a yaw of
/// exactly 90° (`atan2(dz, 0)`), so it moves eyes, head and torso, with shoulder angles 0: the shoulders take no time
/// and start `SHOULDER_LATENCY` later; the head takes `(90° · HEAD_YAW_LIMIT) / (5 · HEAD_ANGULAR_SPEED)`, with
/// `HEAD_YAW_LIMIT` the 90° of `HeadIntervals.xml` (`VerticalTorsion` max). Head and torso go to the target, then back
/// to rest (`offsetAngle < 20`); the eyes' two AU keyframes are at its end. A gaze with a target needs the scene's
/// geometry: refused.
fn gaze(signal: &Signal, head_latency: f64) -> Result<Gaze, String> {
    if signal.target.as_deref().is_some_and(|t| !t.is_empty()) {
        return Err(format!(
            "realizer: gaze {} has a target; its geometry is not ported",
            signal.id
        ));
    }
    let start = signal.start_value();
    let end = end_value(signal);
    if end == 0.0 {
        return Err(format!(
            "realizer: gaze {} ends at 0, a case not ported",
            signal.id
        ));
    }
    // `GazeSignal.schedule`: ready and relax at the thirds.
    let third = (end - start) / 3.0;
    let ready = start + third;
    let relax = ready + third;

    // Torso (`:528-705`): to the target from `start + 0.1`, held until a second after; back to rest from `relax`. Java
    // gives the torsion no direction, which turns it to the right (known bug 1 of the contract).
    let shoulder_at_target = (start + SHOULDER_LATENCY).min(ready);
    let shoulder_back = relax.min(end);
    let torso = |id: &str, from: f64, end, turn| Move {
        signal: id.to_string(),
        start: from + SHOULDER_LATENCY,
        end,
        to: TorsoPose {
            vertical: Angle {
                direction: None,
                value: turn,
            },
            ..TorsoPose::default()
        },
    };

    // Head (`:720-816`): half of the yaw, in radians where the library's ratios are meant (known bug 2).
    let head_move = (to_radians(90.0) * to_radians(90.0)).abs() / (HEAD_ANGULAR_SPEED * 5.0);
    let head_at_target = (start + head_latency + head_move).min(ready);
    let head_back = (relax + head_move).min(end);
    let head = |start, end, vertical| Move {
        signal: "gazegenerator".to_string(),
        start,
        end,
        to: HeadPose {
            vertical,
            ..HeadPose::default()
        },
    };
    let left = Angle {
        direction: Some(Direction::Leftward),
        value: to_radians(90.0 / 2.0),
    };
    Ok(Gaze {
        end,
        heads: [
            head(start + head_latency, head_at_target, left),
            head(relax, head_back, Angle::default()),
        ],
        torsos: [
            torso(
                "gazegenerator",
                start + 0.1,
                shoulder_at_target + 1.0,
                to_radians(90.0) / 4.0,
            ),
            torso("restgenerator", relax, shoulder_back + end - 0.2, 0.0),
        ],
    })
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
            duration: Some(lasting(&spoken.phonemes)),
            part: Part::Phonemes(spoken.phonemes.clone()),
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
