//! The face frame by frame: the whole chain against Java's (`stream` of `tests/fixtures/face/`), and what it does
//! between requests and when it is called late (contract `docs/rust-port/contracts/lip-blender.md`).

mod common;

use common::camille;
use common::face::{Request, phonemes, session, stream};
use greta_bus::frames::ParamFrame;
use greta_core::face::units::Fap;
use greta_core::face::{Face, blend};
use greta_core::realizer::{Realized, Realizer};
use greta_core::signals::{Expressive, Modality, Signal};
use greta_core::speech::Spoken;

type Frames = Vec<(String, ParamFrame)>;

fn face() -> Face {
    let camille = camille();
    Face::new(camille.units, camille.lips)
}

fn realizer() -> Realizer {
    Realizer::new(0.0, camille().libraries)
}

/// What the realizer makes of a recorded request, its phonemes put back.
fn realized(realizer: &mut Realizer, request: &Request) -> Realized {
    let mut signals = request.signals.clone();
    let mut spoken = request.phonemes.iter();
    for speech in signals
        .iter_mut()
        .filter(|s| s.modality == Modality::Speech)
    {
        speech.audio = spoken.next().map(|(_, sounds)| Spoken {
            wav: Vec::new(),
            duration: 0.0,
            marks: Vec::new(),
            phonemes: phonemes(sounds),
        });
    }
    assert!(spoken.next().is_none(), "{}", request.name);
    realizer.realize(&signals, 0.0, request.clock).unwrap()
}

/// Asks for the frames 13 ms into each frame from the first to the last number.
fn play(face: &mut Face, numbers: impl IntoIterator<Item = i32>) -> Frames {
    let times = numbers.into_iter().map(|n| f64::from(n) * 0.04 + 0.013);
    times.flat_map(|time| face.due(time)).collect()
}

fn numbers(frames: &Frames) -> Vec<i32> {
    frames.iter().map(|(_, frame)| frame.number).collect()
}

/// A request of `pass1`, performed at its time; and that time's number.
fn performed(face: &mut Face, name: &str) -> i32 {
    let request = session("pass1").into_iter().find(|r| r.name == name);
    let request = request.unwrap();
    face.perform(name, &realized(&mut realizer(), &request));
    (request.start * 25.0) as i32
}

fn laugh() -> Realized {
    let laugh = Signal {
        id: "l1".into(),
        modality: Modality::Laugh,
        lexeme: String::new(),
        start: Some(0.0),
        ready: None,
        relax: None,
        end: Some(3.0),
        expressive: Expressive::intensity(0.8),
        target: None,
        audio: None,
    };
    realizer().realize(&[laugh], 0.0, 1.0).unwrap()
}

/// Eight requests one after the other and over each other, in the order of Java's classes when they were recorded: the
/// first request before the frame of its start, each other one after it.
#[test]
fn the_stream_is_javas() {
    let (requests, java) = stream("stream");
    let (mut face, mut realizer) = (face(), realizer());
    let mut rust = Frames::new();
    let mut next = (requests[0].clock * 25.0) as i32;
    for (i, request) in requests.iter().enumerate() {
        let now = (request.clock * 25.0) as i32;
        if i > 0 {
            rust.extend(play(&mut face, next..=now));
            next = now + 1;
        }
        face.perform(&request.name, &realized(&mut realizer, request));
    }
    let last = java.last().unwrap().1.number;
    rust.extend(play(&mut face, next..=last));

    assert_eq!(rust.len(), java.len());
    let (mut values, mut off) = (0, 0);
    let mut previous = &rust[0].0;
    for ((id, frame), (java_id, java)) in rust.iter().zip(&java) {
        let at = format!("frame {} of {id}", java.number);
        assert_eq!(frame.number, java.number);
        // Between the faces of two requests Java makes an id up; here it stays the one before.
        let expected = java_id.as_ref().unwrap_or(previous);
        assert_eq!(id, expected, "{at}");
        previous = id;
        for (fap, pair) in (1..).zip(frame.values.iter().zip(&java.values)) {
            match pair {
                (None, None) => {}
                (Some(ours), Some(theirs)) if ours.abs_diff(*theirs) <= 1 => {
                    values += 1;
                    off += usize::from(ours != theirs);
                }
                pair => panic!("{at}, FAP {fap}: {pair:?}"),
            }
        }
    }
    println!("{off} of {values} values 1 unit off");
    assert!(values > 15_000 && off * 100 <= values, "{off} of {values}");
}

#[test]
fn nothing_goes_out_before_the_first_request() {
    let mut face = face();
    assert_eq!(face.next_due(), None);
    assert!(face.due(1000.0).is_empty());
    let first = performed(&mut face, "08-1");
    assert_eq!(face.next_due(), Some(f64::from(first) / 25.0));
    assert!(play(&mut face, [first - 1]).is_empty());
    assert_eq!(numbers(&play(&mut face, [first])), [first]);
}

#[test]
fn the_last_frame_is_held_between_requests() {
    let mut face = face();
    let first = performed(&mut face, "08-1");
    let end = first + 250;
    let frames = play(&mut face, first..=end + 250);
    assert_eq!(numbers(&frames), Vec::from_iter(first..=end + 250));
    let (id, held) = &frames[250];
    assert_eq!(id, "08-1");
    for (id, frame) in &frames[250..] {
        assert_eq!((id.as_str(), &frame.values), ("08-1", &held.values));
    }
    assert_eq!(face.next_due(), Some(f64::from(end + 251) / 25.0));
}

#[test]
fn a_laugh_changes_nothing() {
    let mut face = face();
    face.perform("laugh", &laugh());
    assert_eq!(face.next_due(), None);

    let first = performed(&mut face, "08-1");
    let before = play(&mut face, first..=first + 250).pop().unwrap();
    face.perform("laugh", &laugh());
    let after = play(&mut face, [first + 251]).pop().unwrap();
    assert_eq!((after.0, after.1.values), (before.0, before.1.values));
}

#[test]
fn late_frames_leave_in_order() {
    let in_time = {
        let mut face = face();
        let first = performed(&mut face, "08-1");
        play(&mut face, first..=first + 60)
    };
    let mut late = face();
    let first = performed(&mut late, "08-1");
    let mut frames = play(&mut late, first..=first + 20);
    // 0.9 s without a call, then all that was due since.
    let caught_up = play(&mut late, [first + 43]);
    assert_eq!(numbers(&caught_up), Vec::from_iter(first + 21..=first + 43));
    frames.extend(caught_up);
    frames.extend(play(&mut late, first + 44..=first + 60));
    assert_eq!(frames, in_time);
}

/// The one frame shows the face as it would be by then, not as it was when the calls stopped.
#[test]
fn after_more_than_a_second_the_stream_starts_again_at_the_clock() {
    let mut face = face();
    let first = performed(&mut face, "08-1");
    play(&mut face, first..=first + 20);
    let hour = 3600 * 25;
    let mut frames = play(&mut face, [first + hour]);
    assert_eq!(numbers(&frames), [first + hour]);
    assert_eq!(face.next_due(), Some(f64::from(first + hour + 1) / 25.0));

    let mut in_time = self::face();
    performed(&mut in_time, "08-1");
    let held = play(&mut in_time, first..=first + 250).pop().unwrap();
    let (id, frame) = frames.pop().unwrap();
    assert_eq!((id, frame.values), (held.0, held.1.values));

    // In the middle of the request.
    let mut face = self::face();
    performed(&mut face, "08-1");
    play(&mut face, first..=first + 5);
    let mut in_time = self::face();
    performed(&mut in_time, "08-1");
    let there = play(&mut in_time, first..=first + 50).pop();
    assert_eq!(play(&mut face, [first + 50]).pop(), there);
}

#[test]
fn without_lips_the_face_is_sent_as_it_is() {
    let request = session("names").into_iter().find(|r| r.keys.len() > 1);
    let request = request.unwrap();
    let mut face = face();
    face.perform(&request.name, &realized(&mut realizer(), &request));
    let first = (request.start * 25.0) as i32;
    let frames = play(&mut face, first..first + 30);
    assert_eq!(frames.len(), 30);
    assert!(
        request.face[20]
            .values
            .iter()
            .flatten()
            .any(|value| *value != 0)
    );
    // Each frame shows the face 4 frames ahead.
    for (i, (_, frame)) in frames.iter().enumerate() {
        let ahead = &request.face[(i + 4).min(request.face.len() - 1)];
        assert_eq!(frame.values, ahead.values, "frame {i}");
    }
}

#[test]
fn the_mouth_is_halved_while_she_speaks() {
    let (mut face, mut lips): (Fap, Fap) = ([None; 70], [None; 70]);
    (face[5], face[12], face[31], face[4]) = (Some(-7), Some(200), Some(80), Some(9));
    lips[1] = Some(500);
    let blended = blend(&face, &lips);
    assert_eq!((blended[5], blended[4]), (Some(-3), Some(4)));
    assert_eq!(blended[12], Some(100));
    assert_eq!(blended[31], Some(80), "the brows are the face's");
    assert_eq!(blended[1], None, "how much the lips count is not shown");
    // Of the lips, all that they move is set, even where neither has a value.
    assert_eq!(blended.iter().flatten().count(), 28 + 1);
    lips[12] = Some(50);
    lips[1] = Some(1000);
    assert_eq!(blend(&face, &lips)[12], Some(50));
}
