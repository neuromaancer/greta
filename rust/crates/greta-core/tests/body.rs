//! When the body's frames go out, and what a request that overlaps another one does to them, against what Greta's own
//! classes gave out (`tests/fixtures/body/overlap-*`).

mod common;

use common::body::{Request, session};
use common::camille;
use greta_bus::frames::ParamFrame;
use greta_core::body::Body;
use greta_core::body::pose::Converter;
use greta_core::realizer::{Realized, Realizer};

fn body() -> Body {
    Body::new(Converter::new(camille().body).unwrap())
}

fn realized(request: &Request, now: f64) -> Realized {
    let mut realizer = Realizer::new(0.0, camille().libraries);
    realizer.realize(&request.signals, 0.0, now).unwrap()
}

/// `04-2` of `pass2`: a gesture, 26 frames.
fn gesture() -> Request {
    let requests = session("pass2").into_iter();
    requests.into_iter().find(|r| r.name == "04-2").unwrap()
}

fn numbers(frames: &[(String, ParamFrame)]) -> Vec<i32> {
    frames.iter().map(|(_, frame)| frame.number).collect()
}

/// Plays a session on one body, as Greta does: the frames due before each request go out first, and the gaze looks at
/// the neck. Everything given out, by request.
fn play(requests: &[Request]) -> Vec<Vec<ParamFrame>> {
    let mut body = body();
    let mut realizer = Realizer::new(0.0, camille().libraries);
    let mut given: Vec<(String, ParamFrame)> = Vec::new();
    for (i, request) in requests.iter().enumerate() {
        given.extend(body.due(request.clock));
        let yaw = body.neck_yaw(request.clock);
        let realized = realizer
            .realize(&request.signals, yaw, request.clock)
            .unwrap();
        body.perform(&i.to_string(), &realized);
    }
    while let Some(due) = body.next_due() {
        given.extend(body.due(due + 0.001));
    }
    let sent = numbers(&given);
    assert!(sent.is_sorted_by(|a, b| a < b), "{sent:?}");
    let of = |i: usize| {
        let mine = given.iter().filter(|(id, _)| *id == i.to_string());
        mine.map(|(_, frame)| frame.clone()).collect()
    };
    (0..requests.len()).map(of).collect()
}

fn assert_java(name: &str) {
    let requests = session(name);
    for (request, ours) in requests.iter().zip(play(&requests)) {
        let at = format!("{name} {} at {}", request.name, request.clock);
        assert_eq!(request.every, 1, "{at}");
        let numbers = |frames: &[ParamFrame]| frames.iter().map(|f| f.number).collect::<Vec<_>>();
        assert_eq!(numbers(&ours), numbers(&request.frames), "{at}");
        for (ours, java) in ours.iter().zip(&request.frames) {
            for channel in 1..=java.values.len() {
                let same = match (ours.value(channel), java.value(channel)) {
                    (Some(ours), Some(java)) => (ours - java).abs() <= 1,
                    (ours, java) => ours == java,
                };
                assert!(
                    same,
                    "{at}, frame {}, channel {channel}: {:?}, Java {:?}",
                    java.number,
                    ours.value(channel),
                    java.value(channel)
                );
            }
        }
    }
}

#[test]
fn frames_leave_when_due() {
    let mut body = body();
    assert_eq!(body.next_due(), None);
    body.perform("r", &realized(&gesture(), 10.0));
    assert_eq!(body.next_due(), Some(10.0));
    assert!(numbers(&body.due(9.999)).is_empty());
    let first = body.due(10.0);
    assert_eq!((first[0].0.as_str(), numbers(&first)), ("r", vec![250]));
    assert_eq!(body.next_due(), Some(10.04));
    assert!(numbers(&body.due(10.039)).is_empty());
    assert_eq!(numbers(&body.due(10.041)), [251]);
}

/// The clock may have gone on by many frames, for example while a request was planned: all of them go out.
#[test]
fn late_frames_leave_in_order() {
    let mut body = body();
    body.perform("r", &realized(&gesture(), 10.0));
    assert_eq!(numbers(&body.due(10.21)), [250, 251, 252, 253, 254, 255]);
    let rest = numbers(&body.due(100.0));
    assert_eq!(rest.first(), Some(&256));
    assert!(rest.is_sorted_by(|a, b| a < b), "{rest:?}");
    assert_eq!(body.next_due(), None);
}

/// A request realized at 10.0 whose first number, 250, already went out for the one before.
#[test]
fn a_sent_number_is_never_sent_again() {
    let mut body = body();
    let realized = realized(&gesture(), 10.0);
    body.perform("first", &realized);
    assert_eq!(numbers(&body.due(10.0)), [250]);
    body.perform("second", &realized);
    let later = body.due(10.041);
    assert_eq!(later.len(), 1);
    assert_eq!((later[0].0.as_str(), later[0].1.number), ("second", 251));
}

#[test]
fn overlap_replaces_the_same_numbers() {
    assert_java("overlap-gestures");
}

/// Known bug 4 of `behavior-realizer-body.md`: the second gaze sees the neck turned to the right, and its head starts
/// 0.05 s earlier; so does the third one's, with the neck at rest.
#[test]
fn overlap_gaze_loses_its_latency() {
    assert_java("overlap-gaze");
}

/// The neck counts the frames that are due, given out or not, and stays there while the frames set other channels.
#[test]
fn the_neck_is_where_its_last_frame_left_it() {
    let requests = session("overlap-gaze");
    let mut body = body();
    assert_eq!(body.neck_yaw(200.0), 0.0);
    body.perform("r", &realized(&requests[0], 102.013));
    assert_eq!(body.neck_yaw(102.0), 0.0);
    let before = body.neck_yaw(105.413);
    assert!(before < 0.0, "{before}");
    body.due(105.413);
    assert_eq!(body.neck_yaw(105.413), before);
    // The gesture's frames take the place of the gaze's.
    body.perform("s", &realized(&gesture(), 105.413));
    let arms = body.due(106.0);
    assert_eq!((arms.len(), arms[0].0.as_str()), (15, "s"));
    assert_eq!(body.neck_yaw(106.0), before);
}
