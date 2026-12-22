//! The Rust core next to a running Greta: it reads the same FML requests and cancels from Greta's broker and publishes
//! its audio, body and face frames and feedback on the `greta.shadow.` topics, so that nothing of Greta hears it
//! (docs/rust-port/plan.md, step 7).
//!
//!     GRETA_TTS_REPLAY=tests/tts greta-core [--greta <checkout>] [--host localhost] [--port 61613]
//!
//! The checkout is the first of `--greta` (default: the current folder) and its parents holding `bin/Modular.xml`;
//! `GRETA_TTS_REPLAY` is relative to it. The core has no synthesizer yet, so it refuses to start without that variable.
//! `GRETA_CORE_SEED` repeats the random draws of a run. Runs until the broker closes the connection.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Instant;

use greta_bus::client::BusClient;
use greta_bus::messages::Topics;
use greta_core::character::Character;
use greta_core::draw::RandomDraw;
use greta_core::prepare::Preparer;
use greta_core::service::{Service, run};
use greta_core::speech::DEFAULT_VOICE;
use greta_tts::worker::{Replay, store_from_env};

/// Camille, as `Configurations/Minimal/deterministic.ini` sets her.
const CHARACTER: &str = "Common/Data/characters/Camille_deterministic.ini";

const USAGE: &str = "usage: greta-core [--greta <checkout>] [--host <host>] [--port <port>]";

struct Args {
    greta: PathBuf,
    host: String,
    port: u16,
}

fn parse_args(mut args: impl Iterator<Item = String>) -> Result<Args, String> {
    let mut parsed = Args {
        greta: ".".into(),
        host: "localhost".into(),
        port: 61613,
    };
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or(format!("{arg} needs a value"));
        match arg.as_str() {
            "--greta" => parsed.greta = value()?.into(),
            "--host" => parsed.host = value()?,
            "--port" => {
                let text = value()?;
                parsed.port = text.parse().map_err(|_| format!("bad --port {text:?}"))?;
            }
            _ => return Err(format!("unknown argument {arg:?}")),
        }
    }
    Ok(parsed)
}

async fn serve(args: Args) -> Result<(), String> {
    let folder =
        std::path::absolute(&args.greta).map_err(|e| format!("{}: {e}", args.greta.display()))?;
    let repo = folder
        .ancestors()
        .find(|dir| dir.join("bin/Modular.xml").is_file())
        .ok_or_else(|| format!("no Greta checkout at {} or above", folder.display()))?;
    let store = store_from_env(std::env::var_os("GRETA_TTS_REPLAY").as_deref(), repo).ok_or(
        "GRETA_TTS_REPLAY is not set: the core only replays recorded sentences (e.g. tests/tts)",
    )?;
    if !store.is_dir() {
        return Err(format!("no TTS recordings at {}", store.display()));
    }
    let character = Arc::new(Character::load(&repo.join("bin"), Path::new(CHARACTER))?);
    let draw = RandomDraw::from_env()?;

    // Greta's clock has whole milliseconds too (`DefaultTimeController`).
    let begun = Instant::now();
    let clock = move || begun.elapsed().as_millis() as f64 / 1000.0;
    let topics = Topics::shadow();
    let replay = Replay {
        store: store.clone(),
    };
    let preparer = Preparer::new(
        character.clone(),
        DEFAULT_VOICE,
        Box::new(replay),
        Box::new(draw),
    );
    let mut service = Service::new(topics.clone(), &character, clock())?;
    let address = format!("{}:{}", args.host, args.port);
    let subscribe = [topics.fml.clone(), topics.cancel.clone()];
    let mut bus = BusClient::connect(&address, topics.clone(), &subscribe)
        .await
        .map_err(|e| format!("cannot connect to {address}: {e}"))?;
    println!(
        "greta-core on {address}: replaying TTS from {}, publishing on /topic/{}, /topic/{}, /topic/{} and /topic/{}",
        store.display(),
        topics.audio,
        topics.bap,
        topics.fap,
        topics.feedback
    );
    let stop = std::future::pending();
    run(&mut bus, &mut service, preparer, &clock, stop).await?;
    Err("the broker closed the connection".into())
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    let args = match parse_args(std::env::args().skip(1)) {
        Ok(args) => args,
        Err(e) => {
            eprintln!("greta-core: {e}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    if let Err(e) = serve(args).await {
        eprintln!("greta-core: {e}");
    }
    // It runs until something fails.
    ExitCode::FAILURE
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<Args, String> {
        parse_args(args.iter().map(|a| a.to_string()))
    }

    #[test]
    fn reads_its_arguments() {
        let args = parse(&[]).unwrap();
        assert_eq!((args.host.as_str(), args.port), ("localhost", 61613));
        let args = parse(&["--greta", "/g", "--host", "h", "--port", "1"]).unwrap();
        assert_eq!(args.greta, PathBuf::from("/g"));
        assert_eq!((args.host.as_str(), args.port), ("h", 1));
        for bad in [&["--port", "x"][..], &["--port"], &["--other"], &["x"]] {
            assert!(parse(bad).is_err(), "{bad:?}");
        }
    }
}
