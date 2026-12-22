//! The body: from the head, torso and hand keyframes of a request to its BAP frames
//! (`docs/rust-port/contracts/animation-keyframe-performer.md`), each given out when its time comes.

pub mod data;
pub mod frames;
pub mod ik;
pub mod joints;
pub mod pose;

use std::collections::BTreeMap;

use greta_bus::frames::ParamFrame;

use crate::math::{Quat, Vec3};
use crate::realizer::Realized;
use frames::{FRAMES_PER_SECOND, PER_RADIAN, frames};
use pose::Converter;

/// The first of the neck's 21 BAP: roll, torsion and tilt of `vc1`, then those of `vc2` to `vc7`.
const NECK: usize = 51;

/// The body of the agent: the frames still to give out (`BodyAnimationBapBlender`) and how its neck stands
/// (`MPEG4Animatable`, of which nothing else is read).
pub struct Body {
    converter: Converter,
    /// By number, each with its request.
    waiting: BTreeMap<i32, (String, ParamFrame)>,
    last_sent: i32,
    neck: Neck,
}

impl Body {
    pub fn new(converter: Converter) -> Body {
        Body {
            converter,
            waiting: BTreeMap::new(),
            last_sent: 0,
            neck: Neck([0; 21]),
        }
    }

    /// Computes the frames of a request; they take the place of those waiting under the same numbers (`blendFrames`).
    pub fn perform(&mut self, request: &str, realized: &Realized) {
        let frames = frames(
            &self.converter,
            &realized.keyframes,
            realized.absolute_start,
        );
        for frame in frames {
            self.waiting
                .insert(frame.number, (request.to_string(), frame));
        }
    }

    /// The frames whose time has come, in order, each with its request. A number at or below the last one given out
    /// never goes out (`BodyAnimationBapBlender.java:106`).
    pub fn due(&mut self, now: f64) -> Vec<(String, ParamFrame)> {
        let mut due = Vec::new();
        while let Some(next) = self.waiting.first_entry()
            && *next.key() <= current_frame(now)
        {
            let (request, frame) = next.remove();
            if frame.number > self.last_sent {
                self.last_sent = frame.number;
                self.neck.take(&frame);
                due.push((request, frame));
            }
        }
        due
    }

    /// When the next frame is due.
    pub fn next_due(&self) -> Option<f64> {
        let next = self.waiting.keys().next()?;
        Some(time_of(*next))
    }

    /// Where the head is turned at `now`, in radians, to the left if positive: a channel keeps its last value for good
    /// (`GazeKeyframeGenerator.java:311-338`, `APFrameList`).
    pub fn neck_yaw(&self, now: f64) -> f64 {
        let mut neck = self.neck.clone();
        for (_, (_, frame)) in self.waiting.range(..=current_frame(now)) {
            if frame.number > self.last_sent {
                neck.take(frame);
            }
        }
        neck.yaw()
    }
}

/// `Timer.getCurrentFrameNumber`.
pub(crate) fn current_frame(now: f64) -> i32 {
    (now * FRAMES_PER_SECOND) as i32
}

/// When a frame is due.
pub(crate) fn time_of(number: i32) -> f64 {
    f64::from(number) / FRAMES_PER_SECOND
}

/// The last value of each of the neck's BAP.
#[derive(Clone)]
struct Neck([i32; 21]);

impl Neck {
    fn take(&mut self, frame: &ParamFrame) {
        for (i, value) in self.0.iter_mut().enumerate() {
            *value = frame.value(NECK + i).unwrap_or(*value);
        }
    }

    fn yaw(&self) -> f64 {
        let sum = |axis: usize| -> f64 {
            let of_axis = self.0.iter().skip(axis).step_by(3);
            of_axis.map(|value| f64::from(*value) / PER_RADIAN).sum()
        };
        let (roll, torsion, tilt) = (sum(0), sum(1), sum(2));
        let axis = |x, y, z| Vec3 { x, y, z };
        let orientation = Quat::from_axis_angle(axis(1.0, 0.0, 0.0), tilt)
            * Quat::from_axis_angle(axis(0.0, 1.0, 0.0), torsion)
            * Quat::from_axis_angle(axis(0.0, 0.0, 1.0), roll);
        orientation.euler_xyz().y
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The yaw of the whole rotation, not the sum of the torsions: tilted and rolled enough, a neck whose vertebrae
    /// turn to the right looks to the left.
    #[test]
    fn yaw_counts_tilt_and_roll() {
        let mut neck = Neck([0; 21]);
        for (vertebra, share) in [(0, 0.25), (6, 0.75)] {
            for (axis, radians) in [(0, -0.4), (1, -0.1), (2, 0.4)] {
                neck.0[vertebra * 3 + axis] = (share * radians * PER_RADIAN) as i32;
            }
        }
        let (tilt, torsion, roll) = (0.4_f64, -0.1_f64, -0.4_f64);
        let expected = (tilt.cos() * torsion.sin() * roll.cos() - tilt.sin() * roll.sin()).asin();
        assert!(expected > 0.0);
        assert!(
            (neck.yaw() - expected).abs() < 1e-9,
            "{} {expected}",
            neck.yaw()
        );
    }
}
