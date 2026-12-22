//! Headless core of Greta: FML in; audio, feedback and (later stages) FAP/BAP frames out.
//!
//! Stage 1 (docs/rust-port/plans/2026-12-20-rust-core-stage-1.md): intentions, planning, timing, audio.

pub mod body;
pub mod callbacks;
pub mod character;
pub mod draw;
pub mod expressivity;
pub mod face;
pub mod fml;
pub mod gesture;
pub mod lexicon;
pub mod math;
pub mod planner;
pub mod realizer;
mod select;
pub mod service;
pub mod signals;
pub mod speech;
pub mod spine;
pub mod time;
mod xml;
