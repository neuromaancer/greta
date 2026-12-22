//! The face and the lips: from the realizer's keyframes to FAP frames (stage 3, contracts `behavior-realizer-face.md`,
//! `face-keyframe-performer.md`, `lip-model.md`, `lip-blender.md`).

mod coarticulation;
mod keys;
pub mod lips;
pub mod timeline;
pub mod units;

pub(crate) use keys::face_keys;
