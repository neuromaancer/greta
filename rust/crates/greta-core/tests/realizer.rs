//! The realizer's timing against Java's (`Realizer.performSignals`, contract `behavior-realizer-timing.md`): the
//! keyframes of each modality against what Greta's own realizer computed for the same request
//! (`tests/fixtures/realizer/`), and the end of each request against the measured `end` feedback.

mod common;

use common::{Recorded, VOICE, camille, fml, recorded, tts};
use greta_core::draw::ReplayDraw;
use greta_core::fml::parse;
use greta_core::planner::plan;
use greta_core::realizer::Realizer;
use greta_core::signals::{Expressive, Modality, Signal};
use greta_core::speech::Spoken;

fn speech(id: &str, start: f64, seconds: f64, phonemes: f64) -> Signal {
    Signal {
        id: id.to_string(),
        modality: Modality::Speech,
        lexeme: String::new(),
        start: Some(start),
        end: Some(start + seconds),
        ready: None,
        relax: None,
        expressive: Expressive::intensity(1.0),
        target: None,
        audio: Some(Spoken {
            wav: vec![7; (seconds * 32_000.0) as usize],
            duration: seconds,
            marks: vec![("end".to_string(), seconds)],
            phonemes,
        }),
    }
}

/// The signals the planner makes for a Task 1 fixture, Java's choices replayed from its BML.
fn planned(fixture: &str) -> (Vec<Signal>, serde_json::Value) {
    let path = format!(
        "{}/tests/fixtures/java/{fixture}.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let trace: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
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
    let name = trace["fml"].as_str().unwrap();
    let signals = plan(
        parse(&fml(name)).unwrap(),
        &camille(),
        VOICE,
        &mut tts(),
        &mut ReplayDraw::new(&told),
    )
    .unwrap();
    (signals, trace)
}

/// `SpeechKeyframeGenerator`: the audio keyframe at the speech's start; the end waits for the audio
/// (`Realizer.java:192-216`).
#[test]
fn speech_ends_with_its_audio() {
    let mut realizer = Realizer::new(0.0);
    let realized = realizer
        .realize(&[speech("s1", 0.25, 2.0, 1.5)], 10.0)
        .unwrap();
    assert_eq!(realized.absolute_start, 10.0);
    assert_eq!(realized.last_keyframe, 10.25 + 2.0);
    assert_eq!(realized.audio.len(), 1);
    assert_eq!(realized.audio[0].0, 10.25);
    assert_eq!(realized.audio[0].1.len(), 64_000);
}

/// The phoneme sequence counts too, from the speech's start.
#[test]
fn phonemes_can_end_after_the_audio() {
    let mut realizer = Realizer::new(0.0);
    let realized = realizer
        .realize(&[speech("s1", 0.25, 2.0, 2.5)], 10.0)
        .unwrap();
    assert_eq!(realized.last_keyframe, 10.25 + 2.5);
}

/// `10-rire`: the laugh's keyframes (an audio keyframe without audio, its phonemes) are at its start, so the request
/// ends where it starts: `start` then `end` at once.
#[test]
fn laugh_has_zero_length() {
    let signals = plan(
        parse(&fml("10-rire")).unwrap(),
        &camille(),
        VOICE,
        &mut tts(),
        &mut ReplayDraw::new(&[]),
    )
    .unwrap();
    let mut realizer = Realizer::new(5.0);
    let realized = realizer.realize(&signals, 10.0).unwrap();
    assert_eq!(
        (realized.absolute_start, realized.last_keyframe),
        (10.0, 10.0)
    );
    assert!(realized.audio.is_empty());
}

/// Blend mode: the last keyframe time is kept across requests and only raised (`Realizer.java:192-205`).
#[test]
fn blend_keeps_the_latest_end() {
    let mut realizer = Realizer::new(0.0);
    let first = realizer
        .realize(&[speech("s1", 0.0, 3.0, 3.0)], 10.0)
        .unwrap();
    assert_eq!(first.last_keyframe, 13.0);
    let second = realizer
        .realize(&[speech("s2", 0.0, 0.5, 0.5)], 11.0)
        .unwrap();
    assert_eq!((second.absolute_start, second.last_keyframe), (11.0, 13.0));
}

/// `12-deux-phrases`: two audio keyframes, in time order, the second at its speech's start (`s1:end+0.3`).
#[test]
fn two_speeches_send_two_audios_in_time_order() {
    let (signals, _) = planned("12-1");
    let speeches: Vec<Signal> = signals
        .into_iter()
        .filter(|s| s.modality == Modality::Speech)
        .collect();
    let second_start = speeches[1].start.unwrap();
    let realized = Realizer::new(0.0).realize(&speeches, 100.0).unwrap();
    let starts: Vec<f64> = realized.audio.iter().map(|(at, _)| *at).collect();
    assert_eq!(starts, [100.0, 100.0 + second_start]);
    assert!(second_start > 2.0);
}
