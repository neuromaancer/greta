//! The body fixtures (`tests/fixtures/body/`) and their reader: everything is there and reads as the README says, so
//! that the tests of the body path compare what they think they compare.

mod common;

use common::body::{Request, session};
use common::camille;
use greta_core::realizer::Realizer;
use greta_core::signals::Modality;

const ALONE: [&str; 10] = [
    "pass1",
    "pass2",
    "pass3",
    "half",
    "sweep",
    "squeezed",
    "gazes",
    "spines",
    "unknown-head",
    "overlap-gestures",
];

/// The requests of `../java/` of one pass, e.g. `01-2` … `16-2`.
fn recorded_requests(pass: &str) -> Vec<String> {
    let dir = format!("{}/tests/fixtures/java", env!("CARGO_MANIFEST_DIR"));
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| {
            e.unwrap()
                .path()
                .file_stem()
                .unwrap()
                .to_string_lossy()
                .to_string()
        })
        .filter(|name| name.ends_with(&format!("-{pass}")))
        .collect();
    names.sort();
    names
}

fn names(requests: &[Request]) -> Vec<String> {
    requests.iter().map(|r| r.name.clone()).collect()
}

#[test]
fn body_fixtures_are_complete() {
    for (name, pass) in [
        ("pass1", "1"),
        ("pass2", "2"),
        ("pass3", "3"),
        ("half", "2"),
    ] {
        let recorded = recorded_requests(pass);
        assert_eq!(recorded.len(), 16);
        assert_eq!(names(&session(name)), recorded, "{name}");
    }
    assert_eq!(session("sweep").len(), 173);
    assert_eq!(session("squeezed").len(), 7);
    assert_eq!(session("gazes").len(), 6);
    assert_eq!(session("spines").len(), 10);
    assert_eq!(names(&session("unknown-head")), ["unknown-head"]);
    assert_eq!(names(&session("unknown-torso")), ["unknown-torso", "04-2"]);
    assert_eq!(names(&session("two-gestures")), ["two-gestures"]);
    assert_eq!(names(&session("overlap-gestures")), ["04-2", "05-2"]);
    assert_eq!(names(&session("overlap-gaze")), ["07-2", "07-2", "15-2"]);

    for name in ALONE
        .iter()
        .chain(&["unknown-torso", "two-gestures", "overlap-gaze"])
    {
        for request in session(name) {
            let at = format!("{name} {}", request.name);
            // The laugh of 10 leaves no BML; Java threw for both requests of `unknown-torso`.
            let empty = request.name.starts_with("10-") || *name == "unknown-torso";
            assert_eq!(request.throws, *name == "unknown-torso", "{at}");
            assert_eq!(
                request.signals.is_empty(),
                request.name.starts_with("10-"),
                "{at}"
            );
            assert_eq!(request.extent.is_none(), empty, "{at}");
            // Nor has a request that lasts no time any frame.
            let no_frame = empty || request.name == "no-time";
            assert_eq!(request.frame_count == 0, no_frame, "{at}");
            let every = if ["sweep", "spines"].contains(name) {
                5
            } else {
                1
            };
            assert_eq!(request.every, every, "{at}");
            assert_eq!(
                request.frames.len(),
                request.frame_count.div_ceil(request.every),
                "{at}"
            );
            assert!(request.frames.iter().all(|f| f.values.len() == 295), "{at}");
            assert!(
                request.frames.windows(2).all(|w| w[0].number < w[1].number),
                "{at}"
            );
            // A request without a body signal has frames too, with nothing set.
            assert_eq!(
                request
                    .frames
                    .iter()
                    .any(|f| f.values.iter().any(Option::is_some)),
                !request.keyframes.is_empty() && !no_frame,
                "{at}"
            );
        }
    }
}

/// The signals read from the BML are those Java computed from: the timing of stage 1 gives the first and the last
/// keyframe that Java's realizer had. Not for the coarticulated gestures, nor for the gazes that lose their latency.
#[test]
fn signals_have_the_extent_of_java() {
    let mut realizer = Realizer::new(0.0, camille().libraries);
    let mut compared = 0;
    for name in ALONE {
        for request in session(name) {
            let Some((first, last)) = request.extent else {
                continue;
            };
            let offsets: Vec<f64> = realizer
                .realize(&request.signals, 0.0, request.clock)
                .unwrap_or_else(|e| panic!("{name} {}: {e}", request.name))
                .keyframes
                .iter()
                .map(|k| k.offset)
                .collect();
            let earliest = offsets.iter().copied().fold(f64::INFINITY, f64::min);
            let latest = offsets.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            // Java moves a request whose first keyframe is before 0.
            let shift = f64::min(earliest, 0.0);
            assert!(
                (earliest - shift - first).abs() < 1e-6 && (latest - shift - last).abs() < 1e-6,
                "{name} {}: {earliest} … {latest}, Java {first} … {last}",
                request.name
            );
            compared += 1;
        }
    }
    assert_eq!(compared, 4 * 15 + 173 + 7 + 6 + 10 + 1 + 2);
}

/// A few values as they stand in the files.
#[test]
fn a_request_reads_as_written() {
    let requests = session("overlap-gestures");
    let second = &requests[1];
    assert_eq!((second.clock, second.start), (103.013, 103.013));
    assert_eq!(second.frame_count, 83);
    let frame = &second.frames[0];
    assert_eq!(frame.number, 2576);
    assert_eq!(
        [31, 32, 33].map(|c| frame.value(c)),
        [None, Some(-18136), Some(-85937)]
    );
    let speech = second.signals.iter().find(|s| s.id == "s1").unwrap();
    assert_eq!(
        (speech.modality, speech.audio.is_none()),
        (Modality::Speech, true)
    );
    let gesture = second
        .signals
        .iter()
        .find(|s| s.modality == Modality::Gesture)
        .unwrap();
    assert_eq!((gesture.ready, gesture.relax), (Some(0.05), Some(2.776)));
    assert!(second.keyframes[0].starts_with("hand\t0.0\ti1_0-start-left\tleft\tRELAX\t0.37\t"));
}
