//! Text-to-speech for the Rust port: the AzureTTS worker protocol, replay of `tests/tts/`, and (later) synthesizers.
//! Formats: docs/rust-port/contracts/azuretts-worker.md.

pub mod cereproc;
pub mod child;
pub mod process;
pub mod protocol;
pub mod ssml;
pub mod worker;
