//! Every FML document of the repository, with recordings of a made-up voice, to compare both cores beyond `tests/fml`
//! (acceptance rule 3 of `docs/rust-port/contracts/headless-core-switch.md`):
//!     cargo run --release -p greta-core --example made_up_voice -- <folder>
//! writes into a folder that does not exist yet
//! - `fml/<NNN>.xml`: the documents of `bin/Examples` and `tests/fml`, identical ones once, without those that have a
//!   `<!DOCTYPE>`, which neither core reads;
//! - `names.tsv`: each number and the files it stands for;
//! - `tts/`: a recording of every sentence, for `GRETA_TTS_REPLAY`: 40 ms per character and the breaks asked for, a
//!   viseme per word, the bookmarks where they stand. The sound is silence, but for its first bytes, which name the
//!   sentence.

#[path = "../tests/common/files.rs"]
mod files;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use files::{as_sent, xml_files};
use greta_core::character::Character;
use greta_core::draw::RandomDraw;
use greta_core::fml::parse;
use greta_core::planner::plan;
use greta_core::speech::DEFAULT_VOICE;
use greta_tts::protocol::Event;
use greta_tts::ssml::key;
use greta_tts::worker::{Synthesis, Synthesizer};

const CHARACTER_MS: f64 = 40.0;
/// Azure's first viseme.
const LEAD_MS: f64 = 50.0;

fn main() -> ExitCode {
    let Some(out) = std::env::args().nth(1).map(PathBuf::from) else {
        eprintln!("usage: made_up_voice <folder that does not exist yet>");
        return ExitCode::from(2);
    };
    match write(&out) {
        Ok(told) => {
            println!("{told}");
            ExitCode::SUCCESS
        }
        Err(why) => {
            eprintln!("made_up_voice: {why}");
            ExitCode::FAILURE
        }
    }
}

fn write(out: &Path) -> Result<String, String> {
    let failed = |path: &Path, e: std::io::Error| format!("{}: {e}", path.display());
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let folders = ["bin/Examples", "tests/fml"].map(|folder| repo.join(folder));
    let files = folders.iter().flat_map(|folder| xml_files(folder));
    let mut documents: Vec<(Vec<u8>, Vec<String>)> = Vec::new();
    for file in files {
        let bytes = fs::read(&file).map_err(|e| failed(&file, e))?;
        if String::from_utf8_lossy(&bytes).contains("<!DOCTYPE") {
            continue;
        }
        let name = file.strip_prefix(&repo).unwrap().display().to_string();
        match documents.iter_mut().find(|(known, _)| *known == bytes) {
            Some((_, names)) => names.push(name),
            None => documents.push((bytes, vec![name])),
        }
    }

    if out.exists() {
        return Err(format!("{} exists", out.display()));
    }
    let (fml, tts) = (out.join("fml"), out.join("tts"));
    for folder in [&fml, &tts] {
        fs::create_dir_all(folder).map_err(|e| failed(folder, e))?;
    }
    let character = Character::load(
        &repo.join("bin"),
        "Common/Data/characters/Camille_deterministic.ini".as_ref(),
    )?;
    let mut voice = MadeUp::default();
    let mut names = String::from("number\tfile\n");
    for (number, (bytes, files)) in documents.iter().enumerate() {
        let number = format!("{:03}", number + 1);
        for file in files {
            names.push_str(&format!("{number}\t{file}\n"));
        }
        let path = fml.join(format!("{number}.xml"));
        fs::write(&path, bytes).map_err(|e| failed(&path, e))?;
        let planned = parse(&as_sent(bytes)).map_err(|e| e.to_string());
        let planned = planned.and_then(|intentions| {
            let mut draw = RandomDraw::new(0);
            plan(intentions, &character, DEFAULT_VOICE, &mut voice, &mut draw)
        });
        if let Err(why) = planned {
            println!("{number} ({}) cannot be planned: {why}", files[0]);
        }
    }
    let path = out.join("names.tsv");
    fs::write(&path, names).map_err(|e| failed(&path, e))?;
    let mut lasts = 0;
    for (key, (ssml, synthesis)) in &voice.said {
        lasts += synthesis.wav.len() / 32;
        let events = synthesis.events.iter().map(|event| event.line() + "\n");
        for (kind, content) in [
            ("wav", synthesis.wav.clone()),
            ("events", events.collect::<String>().into_bytes()),
            ("ssml", format!("{ssml}\n").into_bytes()),
        ] {
            let path = tts.join(format!("{key}.{kind}"));
            fs::write(&path, content).map_err(|e| failed(&path, e))?;
        }
    }
    Ok(format!(
        "{} documents ({} files), {} sentences, {} s",
        documents.len(),
        documents
            .iter()
            .map(|(_, files)| files.len())
            .sum::<usize>(),
        voice.said.len(),
        lasts / 1000
    ))
}

/// Makes up a recording for any sentence, and keeps it with its SSML, by key.
#[derive(Default)]
struct MadeUp {
    said: BTreeMap<String, (String, Synthesis)>,
}

impl Synthesizer for MadeUp {
    fn synthesize(&mut self, ssml: &str, _voice: &str) -> Result<Synthesis, String> {
        let mut at = LEAD_MS;
        let mut events = vec![Event::Viseme {
            offset_ms: at,
            id: 0,
        }];
        let mut words = 0;
        let mut rest = ssml;
        while !rest.is_empty() {
            if let Some((tag, after)) = rest.strip_prefix('<').and_then(|tag| tag.split_once('>')) {
                let value = |name: &str| {
                    let value = tag.strip_prefix(name)?.split('"').next()?;
                    Some(value.to_string())
                };
                if let Some(name) = value("bookmark mark=\"") {
                    events.push(Event::Bookmark {
                        name,
                        offset_ms: at,
                    });
                }
                if let Some(time) = value("break time=\"") {
                    at += time.trim_end_matches("ms").parse::<f64>().unwrap_or(0.0);
                }
                rest = after;
                continue;
            }
            // A `<` that opens no tag is read out, with the rest.
            let end = rest.find('<').filter(|&at| at > 0).unwrap_or(rest.len());
            for word in rest[..end].split_inclusive(char::is_whitespace) {
                if !word.trim().is_empty() {
                    // Goes through all the visemes, 1 to 21.
                    events.push(Event::Viseme {
                        offset_ms: at,
                        id: 1 + words * 8 % 21,
                    });
                    words += 1;
                }
                at += CHARACTER_MS * word.chars().count() as f64;
            }
            rest = &rest[end..];
        }
        let key = key(ssml);
        // 16 kHz, 16 bits, mono, as Azure's.
        let mut sound = vec![0; at as usize * 32];
        sound[..key.len()].copy_from_slice(key.as_bytes());
        let synthesis = Synthesis {
            wav: wav(&sound),
            events,
        };
        self.said.insert(key, (ssml.to_string(), synthesis.clone()));
        Ok(synthesis)
    }
}

/// A file with the header of Azure's, 46 bytes.
fn wav(sound: &[u8]) -> Vec<u8> {
    let mut file = b"RIFF".to_vec();
    file.extend((sound.len() as u32 + 38).to_le_bytes());
    file.extend(b"WAVEfmt \x12\0\0\0\x01\0\x01\0");
    file.extend(16_000u32.to_le_bytes());
    file.extend(32_000u32.to_le_bytes());
    file.extend(b"\x02\0\x10\0\0\0data");
    file.extend((sound.len() as u32).to_le_bytes());
    file.extend(sound);
    file
}
