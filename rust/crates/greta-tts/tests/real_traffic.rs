//! greta-tts on the real AzureTTS.java traffic (tests/fixtures/, see its README) and the recordings of tests/tts/.

use std::io::Cursor;
use std::path::PathBuf;

use greta_tts::protocol::{Event, Next, read_request};
use greta_tts::ssml::{adapt, key, python_strip};

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(name)
}

fn store() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../tests/tts")
}

#[test]
fn every_request_java_sent_maps_to_its_recording() {
    let mut input = Cursor::new(std::fs::read(fixture("requests.bin")).unwrap());
    let mut count = 0;
    loop {
        match read_request(&mut input).unwrap() {
            Next::End => break,
            Next::BadRequest(line) => panic!("unexpected {line}"),
            Next::Request(req) => {
                count += 1;
                let body = String::from_utf8(req.body).unwrap();
                let adapted = adapt(python_strip(&body), &req.voice);
                let k = key(&adapted);
                let recorded = std::fs::read_to_string(store().join(format!("{k}.ssml")))
                    .unwrap_or_else(|e| panic!("request {count}: no recording {k}: {e}"));
                assert_eq!(recorded, format!("{adapted}\n"), "request {count}");
            }
        }
    }
    assert_eq!(count, 17);
}

#[test]
fn every_recorded_event_line_formats_back_to_itself() {
    let mut lines = 0;
    for entry in std::fs::read_dir(store()).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|e| e == "events") {
            for line in std::fs::read_to_string(&path).unwrap().lines() {
                let event =
                    Event::parse(line).unwrap_or_else(|| panic!("{}: {line:?}", path.display()));
                assert_eq!(event.line(), line, "{}", path.display());
                lines += 1;
            }
        }
    }
    assert!(lines > 500, "only {lines} event lines");
}
