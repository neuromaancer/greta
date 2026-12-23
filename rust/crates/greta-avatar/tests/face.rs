//! FAP → bones, against Java's own classes (`fixtures/bones/`).

mod common;

use std::collections::BTreeSet;

use common::NINE;
use common::bones::{assert_near, expected, figure, handle, recorded};
use greta_avatar::figure::{Figure, Place};

/// Java leaves the nose still when only the right nostril is set (known bug 1), the port does not.
const RIGHT_NOSTRIL_ALONE: [&str; 2] = ["alone-f62+", "alone-f62-"];

fn handles(bones: &[(u16, Place)]) -> BTreeSet<u16> {
    bones.iter().map(|(at, _)| *at).collect()
}

fn names(figure: &Figure, handles: &BTreeSet<u16>) -> Vec<String> {
    let name = |at: &u16| figure.bones()[usize::from(*at)].name.clone();
    handles.iter().map(name).collect()
}

#[test]
fn the_face_is_javas() {
    let mut frames_seen = 0;
    for name in NINE {
        let figure = figure(name);
        for frame in recorded(name).1 {
            if RIGHT_NOSTRIL_ALONE.contains(&frame.name.as_str()) {
                continue;
            }
            frames_seen += 1;
            let face = figure.face(&frame.face);
            assert_eq!(face.len(), 20, "the bones of the face");
            for (at, place) in face {
                let at = usize::from(at);
                let bone = &figure.bones()[at].name;
                let java = expected(figure.start()[at], frame.moved.get(bone));
                let what = format!("{name}, frame {}, {bone}", frame.name);
                assert_near(&what, place, java);
            }
        }
    }
    assert_eq!(frames_seen, 2 * 631 + 7 * 3);
}

#[test]
fn face_and_body_share_no_bone() {
    for name in NINE {
        let figure = figure(name);
        let face = handles(&figure.face(&[]));
        let body = handles(&figure.body(&[]));
        assert_eq!(face.len(), 20, "{name}: a bone is there twice");
        let both = face.intersection(&body).copied().collect();
        assert_eq!(names(&figure, &both), [""; 0], "{name}");
        // Together they are all that Java moves, and each only with its own values.
        for frame in recorded(name).1 {
            assert_eq!(handles(&figure.face(&frame.face)), face, "always the same");
            for bone in frame.moved.keys() {
                let at = handle(&figure, bone) as u16;
                let known = match frame.name.get(..7) {
                    Some("alone-f") => face.contains(&at),
                    Some("alone-b") => body.contains(&at),
                    _ => face.contains(&at) || body.contains(&at),
                };
                assert!(known, "{name}, {}: {bone}", frame.name);
            }
        }
    }
}
