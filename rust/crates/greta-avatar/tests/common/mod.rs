#![allow(dead_code)]

pub mod bones;
pub mod glb;

use std::path::{Path, PathBuf};

pub const NINE: [&str; 9] = [
    "alice", "camille", "eddy", "emma", "jack", "john", "laura", "lena", "tom",
];

pub fn repo() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../.."))
}

pub fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/bones")
        .join(name)
}

/// A file of a character's, below `bin/Player/Data/media/`.
pub fn media(path: &str) -> Vec<u8> {
    let path = repo().join("bin/Player/Data/media").join(path);
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}
