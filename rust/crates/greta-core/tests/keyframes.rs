//! The body's keyframes against those of Java's realizer (`tests/fixtures/body/*.kf`): which, in what order, when, and
//! their values. The sessions are played whole: what a request leaves behind is part of the next one.

mod common;

use std::path::{Path, PathBuf};

use common::body::{Request, session};
use common::{camille, number, repo};
use greta_core::body::joints::joint;
use greta_core::realizer::{Keyframe, Libraries, Part, Realizer};
use greta_core::signals::{Expressive, Modality, Signal};
use greta_core::spine::{Angle, Direction, HeadPose, SpineLibrary, TorsoPose};

/// Java's keyframe, from its line in the `.kf`: `None` for a hand.
fn java(line: &str) -> Option<Keyframe> {
    let fields: Vec<&str> = line.split('\t').collect();
    let angle = |text: &str| {
        let (value, direction) = text.split_once(':').unwrap();
        Angle {
            direction: match direction {
                "FORWARD" => Some(Direction::Forward),
                "BACKWARD" => Some(Direction::Backward),
                "LEFTWARD" => Some(Direction::Leftward),
                "RIGHTWARD" => Some(Direction::Rightward),
                "-" => None,
                other => panic!("{other}"),
            },
            value: number(value),
        }
    };
    let (class, modality, part) = match fields[0] {
        "head" => {
            let pose = HeadPose {
                sagittal: angle(fields[3]),
                vertical: angle(fields[4]),
                lateral: angle(fields[5]),
                pwr: number(fields[6]),
            };
            ("HeadKeyframe", "head", Part::Head(pose))
        }
        "torso" => {
            // `shakeHead` turns a `vt15`, which is no joint: `null_joint` for Java's performer.
            let known = |r: &&str| *r != "-" && !r.starts_with("vt15=");
            let rotations = fields[7].split(';').filter(known).map(|r| {
                let (name, q) = r.split_once('=').unwrap();
                let q: Vec<f64> = q.split(',').map(number).collect();
                let q = greta_core::math::Quat {
                    x: q[0],
                    y: q[1],
                    z: q[2],
                    w: q[3],
                };
                (joint(name).unwrap_or_else(|| panic!("no joint {name}")), q)
            });
            let pose = TorsoPose {
                sagittal: angle(fields[3]),
                vertical: angle(fields[4]),
                lateral: angle(fields[5]),
                rotations: rotations.collect(),
                pwr: number(fields[6]),
            };
            ("TorsoKeyframe", "torso", Part::Torso(pose))
        }
        "hand" => return None,
        other => panic!("{other}"),
    };
    Some(Keyframe {
        class,
        modality,
        signal: fields[2].to_string(),
        offset: number(fields[1]),
        duration: None,
        part,
    })
}

fn is_spine(keyframe: &Keyframe) -> bool {
    ["HeadKeyframe", "TorsoKeyframe"].contains(&keyframe.class)
}

/// The same heads and torsos in the same order. Times and angles to 1e-9: Java's times are rounded by the clock
/// added to them, and its angles depend on `sin` and `acos`, whose last bit is the platform's. The rest is read from
/// files: equal.
fn assert_same(at: &str, rust: &[Keyframe], java_lines: &[String]) -> usize {
    let rust: Vec<&Keyframe> = rust.iter().filter(|k| is_spine(k)).collect();
    let java: Vec<Keyframe> = java_lines.iter().filter_map(|l| java(l)).collect();
    let list = |keyframes: &[&Keyframe]| -> String {
        keyframes.iter().map(|k| format!("\n  {k:?}")).collect()
    };
    let show = || {
        let java: Vec<&Keyframe> = java.iter().collect();
        format!("{at}\nRust:{}\nJava:{}", list(&rust), list(&java))
    };
    assert_eq!(rust.len(), java.len(), "{}", show());
    let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
    let same = |a: &Angle, b: &Angle| a.direction == b.direction && near(a.value, b.value);
    for (r, j) in rust.iter().zip(&java) {
        let values = match (&r.part, &j.part) {
            (Part::Head(a), Part::Head(b)) => {
                same(&a.sagittal, &b.sagittal)
                    && same(&a.vertical, &b.vertical)
                    && same(&a.lateral, &b.lateral)
                    && a.pwr == b.pwr
            }
            (Part::Torso(a), Part::Torso(b)) => {
                let mut rotations = [a.rotations.clone(), b.rotations.clone()];
                for list in &mut rotations {
                    list.sort_by_key(|(joint, _)| *joint);
                }
                same(&a.sagittal, &b.sagittal)
                    && same(&a.vertical, &b.vertical)
                    && same(&a.lateral, &b.lateral)
                    && a.pwr == b.pwr
                    && rotations[0] == rotations[1]
            }
            _ => false,
        };
        assert!(
            values && r.signal == j.signal && near(r.offset, j.offset),
            "{}\nfirst difference:\n  {r:?}\n  {j:?}",
            show()
        );
    }
    java.len()
}

fn has_gaze(request: &Request) -> bool {
    request.signals.iter().any(|s| s.modality == Modality::Gaze)
}

/// Plays the session; how many heads and torsos were compared. The values of a gaze are not ported yet.
fn compare(name: &str) -> usize {
    let mut realizer = Realizer::new(0.0, camille().libraries);
    let mut compared = 0;
    for request in session(name) {
        let at = format!("{name} {}", request.name);
        let realized = realizer
            .realize(&request.signals, request.clock)
            .unwrap_or_else(|e| panic!("{at}: {e}"));
        if !has_gaze(&request) {
            compared += assert_same(&at, &realized.keyframes, &request.keyframes);
        }
    }
    compared
}

/// What the planner made of the 16 FML, three times.
#[test]
fn recorded_heads_and_torsos_match_java() {
    assert_eq!(["pass1", "pass2", "pass3"].map(compare), [39, 29, 40]);
}

/// Every head and torso that Camille's lexicon can name, too short and long enough, over the range of SPC and TMP.
#[test]
fn heads_and_torsos_of_the_lexicon_match_java() {
    assert_eq!(compare("sweep"), 196);
}

/// Overlapping heads, their sum above 1, repetitions, torsos with angles and what they leave to the next one.
#[test]
fn overlapping_heads_and_turned_torsos_match_java() {
    assert_eq!(compare("spines"), 59);
}

/// A head that no library has still holds the default position from its start to its end.
#[test]
fn unknown_head_rests() {
    assert_eq!(compare("unknown-head"), 4);
}

/// A torso that no library has is left out, and the realizer goes on, where Java stops for good (known bug 8 of
/// `behavior-realizer-body.md`): the rest of the request, 03, is as without it, and so is 04 after it.
#[test]
fn unknown_torso_is_left_out() {
    let alone = session("pass2");
    let alone = |name: &str| alone.iter().find(|r| r.name == name).unwrap();
    let mut realizer = Realizer::new(0.0, camille().libraries);
    for (request, same) in session("unknown-torso").iter().zip(["03-2", "04-2"]) {
        let realized = realizer.realize(&request.signals, request.clock).unwrap();
        let mut java = alone(same).keyframes.clone();
        java.retain(|line| !line.starts_with("torso"));
        assert_same(same, &realized.keyframes, &java);
        let ends = [&realized.keyframes[0], realized.keyframes.last().unwrap()];
        let (first, last) = alone(same).extent.unwrap();
        assert!((ends[0].offset - first).abs() < 1e-9, "{same}: {ends:?}");
        assert!((ends[1].offset - last).abs() < 1e-9, "{same}: {ends:?}");
    }
}

fn head(shape: &str) -> Signal {
    Signal {
        id: "h_0".to_string(),
        modality: Modality::Head,
        lexeme: shape.to_string(),
        start: Some(0.0),
        end: Some(10.0),
        ready: None,
        relax: None,
        expressive: Expressive {
            spc: 1.0,
            ..Expressive::intensity(1.0)
        },
        target: None,
        audio: None,
    }
}

/// A head library of `content` over the default one.
fn heads(file: &str, content: &str) -> Libraries {
    let own = Path::new(env!("CARGO_TARGET_TMPDIR")).join(file);
    std::fs::write(&own, format!("<HeadGestures>{content}</HeadGestures>")).unwrap();
    let default: PathBuf = repo().join("bin/BehaviorRealizer/BehaviorLexicon/HeadGestures.xml");
    Libraries {
        heads: SpineLibrary::heads(&own, &default).unwrap(),
        ..camille().libraries
    }
}

/// The greatest sagittal tilt of a head alone in its request.
fn tilt(libraries: &Libraries, shape: &str) -> f64 {
    let realized = Realizer::new(0.0, libraries.clone()).realize(&[head(shape)], 0.0);
    let tilts = realized
        .unwrap()
        .keyframes
        .into_iter()
        .map(|k| match k.part {
            Part::Head(pose) => pose.sagittal.value,
            other => panic!("{other:?}"),
        });
    tilts.fold(0.0, f64::max)
}

/// `HeadKeyframeGenerator.limit`, with its jump.
#[test]
fn limit_jumps_above_one() {
    let shape = |max: &str| {
        format!(
            r#"<head id="to {max}" lexeme="x"><KeyPoint><SagittalTilt direction="Forward" max="{max}"/></KeyPoint></head>"#
        )
    };
    let libraries = heads("limit.xml", &(shape("1.0") + &shape("1.01")));
    assert_eq!(tilt(&libraries, "to 1.0"), 1.0);
    assert_eq!(tilt(&libraries, "to 1.01"), 1.0 + 1.01 / 10.0);
}

/// The character's file first, then the default one, by id and by lexeme; in a file, the last of an id.
#[test]
fn own_heads_come_before_the_default_ones() {
    let libraries = heads(
        "own.xml",
        r#"<head id="nod_big" lexeme="x"/>
           <head id="NOD_big" lexeme="nod"><KeyPoint><SagittalTilt direction="Forward" min="0" max="0.75"/></KeyPoint></head>"#,
    );
    assert_eq!(tilt(&libraries, "Nod_Big"), 0.75);
    assert_eq!(tilt(&libraries, "head=nod_big"), 0.75);
    assert_eq!(tilt(&libraries, "Nod"), 0.75);
    assert_eq!(tilt(&libraries, "Toss_Big"), 0.4);
}

/// Neither the planner nor a recorded request has such heads: refused, not guessed.
#[test]
fn heads_without_both_times_are_refused() {
    let mut realizer = Realizer::new(0.0, camille().libraries);
    let open = Signal {
        end: None,
        ..head("NOD")
    };
    let backwards = Signal {
        start: Some(11.0),
        ..head("NOD")
    };
    for (signal, why) in [(open, "start and end"), (backwards, "before it starts")] {
        let error = realizer.realize(&[signal], 0.0).unwrap_err();
        assert!(error.contains(why), "{error}");
    }
}

/// A torso that sinks turns other joints (`collapse`): no lexicon names one, so nothing checks it.
#[test]
fn collapsing_torsos_are_refused() {
    let torso = Signal {
        modality: Modality::Torso,
        ..head("LeftVerticalCollapse")
    };
    let error = Realizer::new(0.0, camille().libraries)
        .realize(&[torso], 0.0)
        .unwrap_err();
    assert!(error.contains("collapse"), "{error}");
}
