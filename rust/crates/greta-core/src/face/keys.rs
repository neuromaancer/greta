//! The keyframes of the face and the eyes (`FaceKeyframeGenerator.java`, `GazeKeyframeGenerator.java:872-1391`,
//! `FaceSignal.schedule`; contract `behavior-realizer-face.md`).

use super::timeline::Timeline;
use super::units::{Action, ActionUnits, FaceLibrary, Side};
use crate::realizer::end_value;
use crate::signals::{Modality, Signal};

/// `Constants.FRAME_DURATION_SECONDS`.
const FRAME_DURATION: f64 = 1.0 / 25.0;

/// Units on a frame.
type Key = (i32, ActionUnits);

/// The keys of the faces and gazes among `signals`, each at its time from the request's start. When the request has a
/// face, the keys of the eyes are blended with it and lose those that set nothing (`findExistingAU`).
pub(crate) fn face_keys(signals: &[Signal], library: &FaceLibrary) -> Vec<(f64, ActionUnits)> {
    let of = |modality| signals.iter().filter(move |s| s.modality == modality);
    let mut gazes: Vec<&Signal> = of(Modality::Gaze).collect();
    gazes.sort_by(|a, b| end_value(a).total_cmp(&end_value(b)));
    let mut eyes: Vec<(f64, Key)> = Vec::new();
    for gaze in gazes {
        match library.get(&gaze.lexeme) {
            Some(actions) => eyes.extend(at_their_frames(&eyes_moving(gaze, actions))),
            None => {
                let end = end_value(gaze);
                eyes.extend(
                    [Side::Left, Side::Right].map(|side| (end, (frame_of(end), ahead(side)))),
                );
            }
        }
    }
    if of(Modality::Face).next().is_none() {
        return eyes
            .into_iter()
            .map(|(at, (_, units))| (at, units))
            .collect();
    }
    let mut timeline = Timeline::default();
    timeline.blend(eyes.into_iter().map(|(_, key)| key).collect(), None);
    timeline.drop_empty();
    for face in of(Modality::Face) {
        let actions = library.get(&face.lexeme).unwrap_or_default();
        timeline.blend(face_moving(face, actions), None);
    }
    let keys = at_their_frames(&timeline);
    keys.map(|(at, (_, units))| (at, units)).collect()
}

/// `(int)(time · 25)`
fn frame_of(time: f64) -> i32 {
    (time * 25.0) as i32
}

/// Each key of the timeline at the time of its frame, which may not round back to it (29 · 0.04 · 25 < 29).
fn at_their_frames(timeline: &Timeline) -> impl Iterator<Item = (f64, Key)> {
    let keys = timeline.keys();
    keys.map(|(frame, units)| (f64::from(frame) * FRAME_DURATION, (frame, units.clone())))
}

/// The expression at `time`, its intensities times `scale` (`generateAUAPFrameFromAUItems`).
fn key(actions: &[Action], time: f64, scale: f64) -> Key {
    let mut units = ActionUnits::default();
    for action in actions {
        for side in [Side::Left, Side::Right] {
            if action.side.is_none_or(|only| only == side) {
                units.put(action.unit, side, action.intensity * scale);
            }
        }
    }
    (frame_of(time), units)
}

/// A gaze whose name is in the face library: at its start, its thirds and its end. Java gives the **time** where the
/// scale of the moment is meant, so that the eyes turn further the later it is, and stay there (known bugs 1 and 2).
fn eyes_moving(gaze: &Signal, actions: &[Action]) -> Timeline {
    let (start, end) = (gaze.start_value(), end_value(gaze));
    let third = (end - start) / 3.0;
    let ready = start + third;
    let relax = ready + third;
    let keys = [start, ready, ready, relax, end];
    let keys = keys.map(|time| key(actions, time, time * gaze.expressive.intensity));
    let mut timeline = Timeline::default();
    timeline.blend(keys.into(), None);
    timeline
}

/// An eye that looks straight ahead (`setupAUAPFrameForEyeSide`).
fn ahead(side: Side) -> ActionUnits {
    let mut units = ActionUnits::default();
    for unit in 61..=64 {
        units.put(unit, side, 0.0);
    }
    units
}

/// The five keys of a face; none if it ends before it starts, which Java does not schedule.
fn face_moving(face: &Signal, actions: &[Action]) -> Vec<Key> {
    let (start, end) = (face.start_value(), end_value(face));
    if end < start {
        return Vec::new();
    }
    let [attack, decay, sustain] = moments(face, start, end);
    // No time between attack and decay: no peak.
    let (peak, held) = if attack == decay {
        (0.95, 0.95)
    } else {
        (1.0, 0.9)
    };
    let scales = [
        (start, 0.0),
        (attack, peak),
        (decay, held),
        (sustain, held),
        (end, 0.0),
    ];
    let key = |(time, scale)| key(actions, time, scale * face.expressive.intensity);
    scales.map(key).into()
}

/// `FaceSignal.schedule` with start and end given: attack, decay and sustain. A stronger face takes longer to come and
/// go, one with a high TMP less long.
fn moments(face: &Signal, start: f64, end: f64) -> [f64; 3] {
    let intensity = face.expressive.intensity.clamp(0.0, 1.0);
    let slowness = face.expressive.tmp.clamp(0.0, 1.0) * (1.0 - 3.0) + 3.0;
    let whole = end - start;
    let to_attack = 0.2 * intensity * slowness;
    let to_decay = 0.1 * intensity * slowness;
    let to_end = to_attack;
    let (to_attack, to_decay, to_sustain) = if to_attack + to_decay + to_end > whole {
        (0.4 * whole, 0.2 * whole, 0.0)
    } else {
        (to_attack, to_decay, whole - (to_attack + to_decay + to_end))
    };
    [
        start + to_attack,
        start + (to_attack + to_decay),
        start + (to_attack + to_decay + to_sustain),
    ]
}
