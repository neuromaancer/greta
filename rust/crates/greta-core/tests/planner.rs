//! The planner against Java's: for each request of the Task 1 fixtures, with Java's choices replayed, the signals
//! its BML carries (ids in order, modality, shape, times to 1 ms, expressivity) equal the Rust core's.

use std::path::PathBuf;

use greta_core::character::Character;
use greta_core::draw::{RandomDraw, ReplayDraw};
use greta_core::fml::parse;
use greta_core::planner::plan;
use greta_core::signals::{Modality, Signal};
use greta_tts::worker::Replay;
use roxmltree::{Document, Node};

const VOICE: &str = "en-GB-AdaMultilingualNeural";

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn camille() -> Character {
    Character::load(
        &repo().join("bin"),
        "Common/Data/characters/Camille_deterministic.ini".as_ref(),
    )
    .unwrap()
}

fn tts() -> Replay {
    Replay {
        store: repo().join("tests/tts"),
    }
}

fn fml(name: &str) -> String {
    std::fs::read_to_string(repo().join("tests/fml").join(format!("{name}.xml"))).unwrap()
}

/// One signal of a recorded BML.
#[derive(Debug)]
struct Recorded {
    id: String,
    modality: String,
    /// The lexicon shape: `<reference>`, or `faceexp=` + the face's lexeme; none for a gaze (lost by the loopback).
    shape: Option<String>,
    times: Vec<(String, f64)>,
    /// intensity, SPC, TMP, FLD, PWR, REP; a face has only its amount (intensity).
    expressivity: Vec<(String, f64)>,
}

fn child<'a, 'i>(node: Node<'a, 'i>, name: &str) -> Option<Node<'a, 'i>> {
    node.children()
        .find(|c| c.is_element() && c.tag_name().name() == name)
}

fn number(text: &str) -> f64 {
    text.trim()
        .parse()
        .unwrap_or_else(|_| panic!("not a number: {text:?}"))
}

fn recorded(bml: &str) -> Vec<Recorded> {
    let document = Document::parse(bml).unwrap();
    let mut signals = Vec::new();
    for node in document.root_element().children().filter(Node::is_element) {
        let modality = node.tag_name().name().to_string();
        let times = ["start", "end", "ready", "relax"]
            .iter()
            .filter(|_| modality != "speech")
            .filter_map(|name| node.attribute(*name).map(|v| (name.to_string(), number(v))))
            .collect();
        let mut shape = None;
        let mut expressivity = Vec::new();
        if modality == "face" {
            shape = child(node, "lexeme")
                .and_then(|l| l.attribute("lexeme"))
                .map(|l| format!("faceexp={l}"));
            expressivity.push((
                "intensity".to_string(),
                number(node.attribute("amount").unwrap()),
            ));
        } else if let (false, Some(description)) =
            (modality == "speech", child(node, "description"))
        {
            shape = child(description, "reference")
                .and_then(|r| r.text())
                .map(str::to_string);
            for name in [
                "intensity",
                "SPC.value",
                "TMP.value",
                "FLD.value",
                "PWR.value",
                "REP.value",
            ] {
                let value = child(description, name).and_then(|v| v.text()).unwrap();
                expressivity.push((name.to_string(), number(value)));
            }
        }
        let id = node.attribute("id").unwrap().to_string();
        signals.push(Recorded {
            id,
            modality,
            shape,
            times,
            expressivity,
        });
    }
    signals
}

fn time_of(signal: &Signal, name: &str) -> Option<f64> {
    match name {
        "start" => signal.start,
        "end" => signal.end,
        "ready" => signal.ready,
        _ => signal.relax,
    }
}

fn expressivity_of(signal: &Signal, name: &str) -> f64 {
    let e = &signal.expressive;
    match name {
        "intensity" => e.intensity,
        "SPC.value" => e.spc,
        "TMP.value" => e.tmp,
        "FLD.value" => e.fld,
        "PWR.value" => e.pwr,
        _ => e.rep,
    }
}

/// Signals the Planner makes that the loopback BML does not carry (fixtures README): the laugh of 10.
const LOST: &[(&str, &str)] = &[("10-rire", "l1")];

#[test]
fn signals_match_java_bml() {
    let character = camille();
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/java");
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    files.sort();
    let mut compared = 0;
    for path in files {
        let trace: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let name = trace["fml"].as_str().unwrap();
        let file = path.file_name().unwrap().to_string_lossy().to_string();
        let java: Vec<Recorded> = trace["bml"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|b| recorded(b.as_str().unwrap()))
            .collect();
        let told: Vec<(&str, &str)> = java
            .iter()
            .filter_map(|r| r.shape.as_deref().map(|s| (r.id.as_str(), s)))
            .collect();
        let signals = plan(
            parse(&fml(name)).unwrap(),
            &character,
            VOICE,
            &mut tts(),
            &mut ReplayDraw::new(&told),
        )
        .unwrap_or_else(|e| panic!("{file}: {e}"));

        let rust_ids: Vec<&str> = signals
            .iter()
            .map(|s| s.id.as_str())
            .filter(|id| !LOST.contains(&(name, *id)))
            .collect();
        let java_ids: Vec<&str> = java.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(rust_ids, java_ids, "{file}: signals in order");
        for (rust, java) in signals
            .iter()
            .filter(|s| !LOST.contains(&(name, s.id.as_str())))
            .zip(&java)
        {
            let what = format!("{file} {}", java.id);
            assert_eq!(rust.modality.name(), java.modality, "{what}: modality");
            if let Some(shape) = &java.shape {
                assert!(
                    rust.lexeme.eq_ignore_ascii_case(shape),
                    "{what}: shape {} vs {shape}",
                    rust.lexeme
                );
            }
            for (time, at) in &java.times {
                let value = time_of(rust, time).unwrap_or_else(|| panic!("{what}: no {time}"));
                assert!(
                    (value - at).abs() <= 0.001,
                    "{what}: {time} {value} vs {at}"
                );
            }
            for (parameter, value) in &java.expressivity {
                let ours = expressivity_of(rust, parameter);
                assert!(
                    (ours - value).abs() <= 0.0006,
                    "{what}: {parameter} {ours} vs {value}"
                );
            }
            if rust.modality == Modality::Speech {
                assert!(rust.audio.is_some(), "{what}: speech without audio");
            }
        }
        compared += 1;
    }
    assert_eq!(compared, 48);
}

/// Decided 2026-12-20: no deictic gaze without a target; test 03's deictic has none (Java took none either).
#[test]
fn test_03_has_no_deictic_gaze() {
    let signals = plan(
        parse(&fml("03-geste-pointage")).unwrap(),
        &camille(),
        VOICE,
        &mut tts(),
        &mut RandomDraw::new(3),
    )
    .unwrap();
    assert!(
        signals.iter().all(|s| s.modality != Modality::Gaze),
        "{signals:#?}"
    );
    let d1: Vec<&str> = signals
        .iter()
        .filter(|s| s.id.starts_with("d1_"))
        .map(|s| s.id.as_str())
        .collect();
    assert_eq!(d1, ["d1_0", "d1_1", "d1_2", "d1_3"]);
}

/// A deictic whose target is not empty also gets a gaze (`Planner.java:306-311`, `:486-513`), aimed at what follows
/// the `:` of the target.
#[test]
fn deictic_with_a_target_adds_a_gaze() {
    let xml = r#"<fml-apml><fml><deictic id="d1" type="youpoint" target="Agent:Bob" start="0.5" end="2" importance="1.0"/></fml></fml-apml>"#;
    let signals = plan(
        parse(xml).unwrap(),
        &camille(),
        VOICE,
        &mut tts(),
        &mut RandomDraw::new(1),
    )
    .unwrap();
    let gaze: Vec<&Signal> = signals
        .iter()
        .filter(|s| s.modality == Modality::Gaze)
        .collect();
    assert_eq!(gaze.len(), 1, "{signals:#?}");
    assert_eq!(gaze[0].target.as_deref(), Some("Bob"));
    assert_eq!((gaze[0].start, gaze[0].end), (Some(0.5), Some(2.0)));
}

/// Review Focus 2: no behaviour set for `name-type` nor `name-*`: nothing for that function, the rest is planned.
#[test]
fn unknown_function_selects_nothing() {
    let xml = fml("01-salutation").replace(
        "</fml>",
        r#"<nosuchfunction id="x1" type="none" start="s1:tm1" end="s1:tm2" importance="1.0"/></fml>"#,
    );
    let signals = plan(
        parse(&xml).unwrap(),
        &camille(),
        VOICE,
        &mut tts(),
        &mut RandomDraw::new(5),
    )
    .unwrap();
    assert!(
        signals.iter().all(|s| !s.id.starts_with("x1")),
        "{signals:#?}"
    );
    assert!(signals.iter().any(|s| s.id == "p1_0") && signals.iter().any(|s| s.id == "s1"));
}

#[test]
fn laugh_is_one_signal_0_to_3() {
    let signals = plan(
        parse(&fml("10-rire")).unwrap(),
        &camille(),
        VOICE,
        &mut tts(),
        &mut RandomDraw::new(1),
    )
    .unwrap();
    assert_eq!(signals.len(), 1);
    let laugh = &signals[0];
    assert_eq!((laugh.id.as_str(), laugh.modality), ("l1", Modality::Laugh));
    assert_eq!(
        (laugh.start, laugh.end, laugh.expressive.intensity),
        (Some(0.0), Some(3.0), 0.8)
    );
}

/// Review Focus 1, as `AzureTTS.compute` does on a worker error: the speech has no audio and ends at its start; its
/// markers keep no value, so its boundary, whose start names one, falls to 0.
#[test]
fn a_speech_without_recording_has_no_audio_and_ends_at_its_start() {
    let xml = r#"<fml-apml><bml><speech id="s1" start="0.0"><tm id="tm1"/>Never recorded, this sentence.<tm id="tm2"/>
        <boundary type="LL" id="s1b" start="s1:tm2" end="s1:tm2+0.5"/></speech></bml></fml-apml>"#;
    let signals = plan(
        parse(xml).unwrap(),
        &camille(),
        VOICE,
        &mut tts(),
        &mut RandomDraw::new(1),
    )
    .unwrap();
    let speech = signals.iter().find(|s| s.id == "s1").unwrap();
    assert_eq!(
        (speech.audio.is_none(), speech.start, speech.end),
        (true, Some(0.0), Some(0.0))
    );
}

fn span(signals: &[Signal], id: &str) -> (Option<f64>, Option<f64>) {
    let signal = signals
        .iter()
        .find(|s| s.id == id)
        .unwrap_or_else(|| panic!("no {id} in {signals:#?}"));
    (signal.start, signal.end)
}

/// No test file has two signals of one modality at once. Expected values from the code (`findHoles`, `Planner`'s
/// existing signals), not from a Java run: the second head starts where the first ends.
#[test]
fn a_head_waits_for_an_earlier_head() {
    let xml = r#"<fml-apml><fml>
        <performative id="p1" type="trigger-head_nod" start="0.5" end="2" importance="1.0"/>
        <performative id="p2" type="trigger-head_nod" start="1" end="3" importance="1.0"/>
    </fml></fml-apml>"#;
    let signals = plan(
        parse(xml).unwrap(),
        &camille(),
        VOICE,
        &mut tts(),
        &mut RandomDraw::new(1),
    )
    .unwrap();
    assert_eq!(span(&signals, "p1_0"), (Some(0.5), Some(2.0)));
    assert_eq!(span(&signals, "p2_0"), (Some(2.0), Some(3.0)));
}

/// `SignalProvider.hasSameModality` is false for an existing face: faces never wait (expected from the code).
#[test]
fn faces_never_wait() {
    let xml = r#"<fml-apml><fml>
        <emotion id="e1" type="surprise" start="0.5" end="2" importance="1.0"/>
        <emotion id="e2" type="surprise" start="1" end="3" importance="1.0"/>
    </fml></fml-apml>"#;
    let signals = plan(
        parse(xml).unwrap(),
        &camille(),
        VOICE,
        &mut tts(),
        &mut RandomDraw::new(1),
    )
    .unwrap();
    assert_eq!(span(&signals, "e1_0"), (Some(0.5), Some(2.0)));
    assert_eq!(span(&signals, "e2_0"), (Some(1.0), Some(3.0)));
}
