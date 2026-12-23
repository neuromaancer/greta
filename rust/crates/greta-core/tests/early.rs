//! What of a sentence begins before its voice is there, and how the sentence takes it over.

mod common;

use std::sync::Arc;

use common::{VOICE, camille, fml, tts};
use greta_core::character::Character;
use greta_core::draw::RandomDraw;
use greta_core::early::{Early, Guess, HELD};
use greta_core::fml::{Intention, first_sentence, meaning, parse};
use greta_core::planner::plan;
use greta_core::prepare::Preparer;
use greta_core::signals::{Modality, Signal};
use greta_core::speech::Spoken;

const SUGGESTION: &str = "Vous pourriez commencer par un soir par semaine.";

fn suggestion() -> Vec<Intention> {
    meaning(
        first_sentence(SUGGESTION),
        ("performative", "suggest"),
        None,
    )
}

/// The documents of `tests/fml`, by name.
fn documents() -> Vec<String> {
    let files = std::fs::read_dir(common::repo().join("tests/fml")).unwrap();
    let files = files.map(|file| file.unwrap().path());
    let mut names: Vec<String> = files
        .map(|file| file.file_stem().unwrap().to_str().unwrap().to_string())
        .collect();
    names.sort();
    names
}

/// The planned signals of `intentions` on guessed times.
fn guessed(intentions: Vec<Intention>, character: &Character, seed: u64) -> Vec<Signal> {
    let mut draw = RandomDraw::new(seed);
    plan(intentions, character, VOICE, &mut Guess, &mut draw).unwrap()
}

/// What is chosen: everything but the speech, without its times.
fn chosen(signals: &[Signal]) -> Vec<(&str, &str)> {
    let moves = signals.iter().filter(|it| it.modality != Modality::Speech);
    let mut chosen: Vec<_> = moves.map(|it| (&*it.id, &*it.lexeme)).collect();
    chosen.sort_unstable();
    chosen
}

#[test]
fn guessed_times_choose_the_same() {
    let camille = camille();
    let names = documents();
    assert_eq!(names.len(), 16);
    for name in names {
        let intentions = parse(&fml(&name)).unwrap();
        for seed in 0..20 {
            let mut draw = RandomDraw::new(seed);
            let real = plan(intentions.clone(), &camille, VOICE, &mut tts(), &mut draw).unwrap();
            let guess = guessed(intentions.clone(), &camille, seed);
            assert_eq!(chosen(&guess), chosen(&real), "{name}, seed {seed}");
        }
    }
}

#[test]
fn every_marker_has_a_guessed_time() {
    let camille = camille();
    let intentions = parse(&fml("11-phrase-longue")).unwrap();
    let speech = |signals: &[Signal]| -> Spoken {
        let mut speeches = signals.iter().filter_map(|signal| signal.audio.clone());
        speeches.next().unwrap()
    };
    let guess = speech(&guessed(intentions.clone(), &camille, 1));
    let mut draw = RandomDraw::new(1);
    let real = speech(&plan(intentions, &camille, VOICE, &mut tts(), &mut draw).unwrap());
    let names = |spoken: &Spoken| -> Vec<String> {
        let names = spoken.marks.iter().map(|(name, _)| name.clone());
        names.collect()
    };
    assert_eq!(names(&guess), names(&real));
    assert!(guess.marks.is_sorted_by_key(|(_, time)| *time));
    let end = |spoken: &Spoken| spoken.marks.last().unwrap().1;
    // Rough, but of the right size.
    assert!((0.4..1.6).contains(&(end(&guess) / end(&real))));
}

/// The sentence itself is planned as if nothing had begun.
#[test]
fn foreseeing_draws_nothing() {
    let camille = Arc::new(camille());
    let preparer = || {
        let draw = Box::new(RandomDraw::new(1));
        Preparer::new(camille.clone(), VOICE, Box::new(tts()), draw)
    };
    let (mut one, mut other) = (preparer(), preparer());
    for name in ["01-salutation", "04-geste-battement", "11-phrase-longue"] {
        let intentions = parse(&fml(name)).unwrap();
        one.foresee(&intentions);
        let signals = one.prepare(intentions.clone()).unwrap();
        assert_eq!(signals, other.prepare(intentions).unwrap(), "{name}");
    }
}

/// The gesture of the suggestion, which not every draw gives.
fn suggests(camille: &Character) -> Signal {
    let early = |seed| Early::of(&guessed(suggestion(), camille, seed), &camille.libraries);
    let gesture = (0..100).find_map(|seed| early(seed).gesture);
    gesture.expect("no gesture")
}

#[test]
fn the_first_gesture_can_begin() {
    let gesture = suggests(&camille());
    assert_eq!(gesture.lexeme, "performative=Suggest_Ges_B");
}

fn later(signal: &Signal, seconds: f64) -> Signal {
    let later = |time: Option<f64>| time.map(|time| time + seconds);
    Signal {
        start: later(signal.start),
        end: later(signal.end),
        ready: later(signal.ready),
        relax: later(signal.relax),
        ..signal.clone()
    }
}

#[test]
fn a_late_gesture_waits_for_its_word() {
    let camille = camille();
    let gesture = suggests(&camille);
    let of = |signal: &Signal| Early::of(std::slice::from_ref(signal), &camille.libraries);
    assert_eq!(of(&gesture).gesture, Some(gesture.clone()));
    assert!(of(&later(&gesture, 2.0)).is_empty());
}

/// Its only pose is the stroke, which belongs to the word.
#[test]
fn a_gesture_of_one_pose_has_nothing_to_wait_in() {
    let camille = camille();
    let gesture = Signal {
        lexeme: "adjectival=Small_Pos_R".into(),
        ..suggests(&camille)
    };
    assert!(Early::of(&[gesture], &camille.libraries).is_empty());
}

#[test]
fn an_early_face_lasts_until_the_voice() {
    let camille = camille();
    let empathy = meaning(first_sentence(SUGGESTION), ("emotion", "sadness"), None);
    let signals = guessed(empathy, &camille, 1);
    let faces = Early::of(&signals, &camille.libraries).faces;
    let [face] = faces.as_slice() else {
        panic!("{faces:?}");
    };
    assert_eq!(face.lexeme, "faceexp=sadness");
    assert_eq!((face.start, face.end), (Some(0.0), Some(HELD)));
    let late = Signal {
        start: Some(0.3),
        ..face.clone()
    };
    assert!(Early::of(&[late], &camille.libraries).is_empty());
    let unknown = Signal {
        lexeme: "faceexp=frown".into(),
        ..face.clone()
    };
    assert!(Early::of(&[unknown], &camille.libraries).is_empty());
}
