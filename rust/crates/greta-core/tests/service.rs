//! The service without the broker: what it publishes for the messages it receives, on a clock the test moves.

mod common;

use std::cell::Cell;
use std::path::PathBuf;

use common::{VOICE, camille, fml, repo, tts};
use greta_bus::frames::ParamFrame;
use greta_bus::messages::{Audio, BusMessage, Feedback, FeedbackKind, Topics, decode};
use greta_bus::requests::Outgoing;
use greta_core::character::Character;
use greta_core::draw::RandomDraw;
use greta_core::face::lips::{LipModel, LipSettings};
use greta_core::service::Service;
use greta_tts::worker::{Replay, Synthesis, Synthesizer};
use serde_json::Value;
use sha2::{Digest, Sha256};

/// A service and its clock.
struct Bench {
    service: Service,
    now: Cell<f64>,
}

impl Bench {
    fn new(tts: Replay) -> Bench {
        Bench::drawing(tts, 1)
    }

    /// One whose planner draws by `seed`.
    fn drawing(tts: Replay, seed: u64) -> Bench {
        Bench::with(camille(), Box::new(tts), seed)
    }

    fn with(character: Character, tts: Box<dyn Synthesizer>, seed: u64) -> Bench {
        let service = Service::new(
            Topics::shadow(),
            character,
            VOICE,
            tts,
            Box::new(RandomDraw::new(seed)),
            0.0,
        )
        .unwrap();
        Bench {
            service,
            now: Cell::new(10.0),
        }
    }

    fn receive(&mut self, message: &BusMessage) -> Vec<BusMessage> {
        let now = &self.now;
        read(self.service.handle(message, &|| now.get()))
    }

    fn poll_at(&mut self, now: f64) -> Vec<BusMessage> {
        self.now.set(now);
        read(self.service.poll(now))
    }

    /// Moves the clock from message to message until half a second after an `end` with nothing but the face since,
    /// which goes on for ever; what was published on the way.
    fn play_to_the_end(&mut self) -> Vec<BusMessage> {
        let mut published = Vec::new();
        let (mut ended, mut last) = (false, 0.0);
        while let Some(due) = self.service.next_due()
            && !(ended && due > last + 0.5)
        {
            for message in self.poll_at(due + 0.001) {
                if let BusMessage::Feedback(feedback) = &message {
                    ended = feedback.kind == FeedbackKind::End;
                }
                if !matches!(message, BusMessage::Fap { .. }) {
                    last = due;
                }
                published.push(message);
            }
        }
        published
    }
}

/// The published messages as a client of the shadow topics reads them.
fn read(published: Vec<Outgoing>) -> Vec<BusMessage> {
    published
        .iter()
        .map(|out| decode(&Topics::shadow(), &out.destination, &out.headers, &out.body).unwrap())
        .collect()
}

fn request(id: &str, name: &str) -> BusMessage {
    BusMessage::Fml {
        content_id: Some(id.into()),
        fml: fml(name),
    }
}

fn audio(message: &BusMessage) -> &Audio {
    match message {
        BusMessage::Audio(audio) => audio,
        other => panic!("not audio: {other:?}"),
    }
}

/// The numbers of the body frames of `request`, one a message, in order.
fn frames(request: &str, messages: &[BusMessage]) -> Vec<i32> {
    messages
        .iter()
        .filter_map(|message| match message {
            BusMessage::Bap { request_id, frames } if request_id == request => {
                assert_eq!(frames.len(), 1);
                Some(frames[0].number)
            }
            _ => None,
        })
        .collect()
}

/// The face frames, one a message, in order, each with its request.
fn faces(messages: &[BusMessage]) -> Vec<(&str, &ParamFrame)> {
    let faces = messages.iter().filter_map(|message| match message {
        BusMessage::Fap { request_id, frames } => {
            assert_eq!(frames.len(), 1);
            Some((request_id.as_str(), &frames[0]))
        }
        _ => None,
    });
    faces.collect()
}

/// `(request, kind)` of each feedback; the others are frames.
fn kinds(messages: &[BusMessage]) -> Vec<(&str, FeedbackKind)> {
    messages
        .iter()
        .filter_map(|message| match message {
            BusMessage::Feedback(Feedback {
                request_id, kind, ..
            }) => Some((request_id.as_str(), kind.clone())),
            BusMessage::Bap { .. } | BusMessage::Fap { .. } => None,
            other => panic!("neither feedback nor frame: {other:?}"),
        })
        .collect()
}

fn java(name: &str) -> Value {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/java")
        .join(format!("{name}.json"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn a_spoken_request_gives_javas_audio_then_start_and_end() {
    let mut bench = Bench::new(tts());
    let published = bench.receive(&request("r1", "01-salutation"));
    assert_eq!(published.len(), 1);
    let audio = audio(&published[0]);
    assert_eq!((audio.request_id.as_str(), audio.start_s), ("r1", 10.0));
    let format = &audio.format;
    assert_eq!(
        (
            format.encoding.as_str(),
            format.sample_rate,
            format.sample_size_bits
        ),
        ("PCM_SIGNED", 16000.0, 16)
    );
    assert_eq!(
        (
            format.channels,
            format.frame_size,
            format.frame_rate,
            format.big_endian
        ),
        (1, 2, 16000.0, false)
    );
    let recorded = java("01-1");
    let sha: String = Sha256::digest(&audio.pcm)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    assert_eq!(sha, recorded["audio_sha256"].as_str().unwrap());

    let mut feedback = bench.play_to_the_end();
    assert_eq!(
        kinds(&feedback),
        [("r1", FeedbackKind::Start), ("r1", FeedbackKind::End)]
    );
    feedback.retain(|message| matches!(message, BusMessage::Feedback(_)));
    let BusMessage::Feedback(end) = &feedback[1] else {
        unreachable!()
    };
    let after_audio = end.time_ms - 10_000;
    let expected = recorded["end_after_audio_ms"].as_i64().unwrap();
    // The seeded draw may choose another boundary than Java's (contract: up to 23 ms apart).
    assert!(
        (after_audio - expected).abs() <= 40,
        "end {after_audio} ms after the audio, Java {expected}"
    );
}

/// A laugh has no audio; neither has a sentence whose recording is missing (Java logs the error and goes on).
#[test]
fn request_without_audio_ends() {
    let empty = Replay {
        store: repo().join("rust/crates/greta-core/tests/fixtures/no-such-store"),
    };
    for (store, name) in [(tts(), "10-rire"), (empty, "01-salutation")] {
        let mut bench = Bench::new(store);
        assert_eq!(bench.receive(&request("r1", name)), [], "{name}");
        assert_eq!(
            kinds(&bench.play_to_the_end()),
            [("r1", FeedbackKind::Start), ("r1", FeedbackKind::End)],
            "{name}"
        );
    }
}

#[test]
fn cancel_is_ignored_in_stage_1() {
    let mut bench = Bench::new(tts());
    let cancel = BusMessage::Cancel {
        request_id: "r1".into(),
    };
    assert_eq!(bench.receive(&cancel), [], "nothing playing");
    bench.receive(&request("r1", "01-salutation"));
    assert_eq!(kinds(&bench.poll_at(10.5)), [("r1", FeedbackKind::Start)]);
    assert_eq!(bench.receive(&cancel), []);
    assert_eq!(kinds(&bench.play_to_the_end()), [("r1", FeedbackKind::End)]);
}

#[test]
fn a_request_that_cannot_be_played_is_dropped_and_the_next_one_plays() {
    let mut bench = Bench::new(tts());
    let untyped = "<fml-apml><fml><performative id=\"p1\" start=\"0\" end=\"1\"/></fml></fml-apml>";
    for bad in ["", "not xml", "<fml-apml>", untyped] {
        let message = BusMessage::Fml {
            content_id: Some("bad".into()),
            fml: bad.into(),
        };
        assert_eq!(bench.receive(&message), [], "{bad:?}");
        assert_eq!(bench.service.next_due(), None, "{bad:?}");
    }
    // Java plays these without telling when they start or end (`Realizer.java:220-227`): not ported.
    for id in ["py-stop-1", "renew1"] {
        assert_eq!(bench.receive(&request(id, "01-salutation")), [], "{id}");
        assert_eq!(bench.service.next_due(), None, "{id}");
    }
    assert_eq!(bench.receive(&request("r1", "01-salutation")).len(), 1);
}

/// `CancelableFMLReceiver.java:117-118`: the root's `id`, else the `content-id` header, else `FMLReceiver`.
#[test]
fn the_request_id_is_the_roots_then_the_headers_then_a_default() {
    let laugh = |root: &str| {
        format!(
            "<fml-apml{root}><fml><laugh id=\"l1\" start=\"0\" end=\"3\" intensity=\"0.8\"/></fml></fml-apml>"
        )
    };
    for (root, content_id, expected) in [
        (" id=\"root\"", Some("header"), "root"),
        ("", Some("header"), "header"),
        ("", None, "FMLReceiver"),
        // Root attributes stage 1 does not know are logged and ignored.
        (
            " composition=\"replace\" mood=\"x\"",
            Some("header"),
            "header",
        ),
    ] {
        let mut bench = Bench::new(tts());
        let message = BusMessage::Fml {
            content_id: content_id.map(str::to_string),
            fml: laugh(root),
        };
        assert_eq!(bench.receive(&message), []);
        assert_eq!(
            kinds(&bench.play_to_the_end()),
            [
                (expected, FeedbackKind::Start),
                (expected, FeedbackKind::End)
            ],
            "{root:?} {content_id:?}"
        );
    }
}

/// 04 lasts 26 frames in Java. The clock is at 10.0 s, frame 250, when the request is received.
#[test]
fn body_frames_go_out_on_their_time() {
    let mut bench = Bench::new(tts());
    let audio_only = bench.receive(&request("r1", "04-geste-battement"));
    assert!(frames("r1", &audio_only).is_empty());
    assert_eq!(bench.service.next_due(), Some(10.0));
    assert_eq!(frames("r1", &bench.poll_at(10.001)), [250]);
    assert_eq!(bench.service.next_due(), Some(10.04));
    assert!(frames("r1", &bench.poll_at(10.03)).is_empty());
    assert_eq!(frames("r1", &bench.poll_at(10.09)), [251, 252]);
    let rest = frames("r1", &bench.play_to_the_end());
    let expected: Vec<i32> = (253..253 + rest.len() as i32).collect();
    assert_eq!(rest, expected);
}

/// 01 starts at 10.0 s, frame 250.
#[test]
fn face_frames_go_out_on_their_time() {
    let mut bench = Bench::new(tts());
    let audio_only = bench.receive(&request("r1", "01-salutation"));
    assert!(faces(&audio_only).is_empty());
    let numbers = |messages: &[BusMessage]| -> Vec<i32> {
        let faces = faces(messages);
        assert!(faces.iter().all(|(id, _)| *id == "r1"));
        faces.iter().map(|(_, frame)| frame.number).collect()
    };
    assert_eq!(numbers(&bench.poll_at(10.001)), [250]);
    assert!(numbers(&bench.poll_at(10.03)).is_empty());
    assert_eq!(numbers(&bench.poll_at(10.09)), [251, 252]);
    let rest = numbers(&bench.play_to_the_end());
    let expected: Vec<i32> = (253..253 + rest.len() as i32).collect();
    assert_eq!(rest, expected);
    assert!(rest.len() > 50, "{}", rest.len());
}

#[test]
fn the_face_goes_on_after_the_end() {
    let mut bench = Bench::new(tts());
    bench.receive(&request("r1", "08-emotion-surprise"));
    let played = bench.play_to_the_end();
    let last = faces(&played).last().unwrap().1.clone();
    let mut since = Vec::new();
    for _ in 0..50 {
        let due = bench.service.next_due().unwrap();
        since.extend(bench.poll_at(due + 0.001));
    }
    assert_eq!(
        (faces(&since).len(), since.len()),
        (50, 50),
        "only the face"
    );
    for (number, (id, frame)) in (last.number + 1..).zip(faces(&since)) {
        assert_eq!((id, frame.number), ("r1", number));
        assert_eq!(frame.values, last.values);
    }
}

/// Speaks the first sentence only.
struct FailsLater(Option<Replay>);

impl Synthesizer for FailsLater {
    fn synthesize(&mut self, ssml: &str, voice: &str) -> Result<Synthesis, String> {
        let mut replay = self.0.take().ok_or("no voice left")?;
        replay.synthesize(ssml, voice)
    }
}

/// Without the times of the speech the planner drops the other signals: the face stays as the last request left it.
#[test]
fn a_speech_without_audio_leaves_the_face_as_it_is() {
    let mut bench = Bench::with(camille(), Box::new(FailsLater(Some(tts()))), 1);
    bench.receive(&request("r1", "08-emotion-surprise"));
    let played = bench.play_to_the_end();
    let held = faces(&played).last().unwrap().1.values.clone();
    assert_eq!(bench.receive(&request("r2", "08-emotion-surprise")), []);
    let played = bench.play_to_the_end();
    assert_eq!(
        kinds(&played),
        [("r2", FeedbackKind::Start), ("r2", FeedbackKind::End)]
    );
    let faces = faces(&played);
    assert!(faces.len() > 10, "{}", faces.len());
    for (id, frame) in faces {
        assert_eq!((id, &frame.values), ("r1", &held));
    }
}

/// `a1`, which the TTS gives, has no targets in this character's data: Java's lips would stop with a null pointer.
#[test]
fn a_refused_phoneme_drops_the_whole_request() {
    let data = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("only-a.xml");
    std::fs::write(&data, "<lipdata><vowel name=\"a\"/></lipdata>").unwrap();
    let settings = LipSettings {
        weights: [1.0; 7],
        tension_upper: 0.0,
        tension_lower: 0.0,
    };
    let mut character = camille();
    character.lips = LipModel::load(&data, &settings).unwrap();
    let mut bench = Bench::with(character, Box::new(tts()), 1);
    assert_eq!(bench.receive(&request("r1", "01-salutation")), []);
    assert_eq!(bench.service.next_due(), None);
    assert_eq!(bench.receive(&request("r2", "10-rire")), []);
    assert_eq!(
        kinds(&bench.play_to_the_end()),
        [("r2", FeedbackKind::Start), ("r2", FeedbackKind::End)]
    );
}

/// How many frames of `request` come before its first one that turns the neck.
fn still_frames(bench: &mut Bench, request: &str) -> usize {
    let mut still = 0;
    loop {
        let due = bench
            .service
            .next_due()
            .expect("a frame that turns the neck");
        for message in bench.poll_at(due + 0.001) {
            match message {
                BusMessage::Bap { request_id, frames } if request_id == request => {
                    if frames[0].value(52).is_some() {
                        return still;
                    }
                    still += 1;
                }
                _ => {}
            }
        }
    }
}

/// Known bug 4 of `behavior-realizer-body.md`: once a gaze finds the neck turned to the right, as the head of 07's
/// boundary turns it after 3.4 s, the head starts 0.05 s earlier with every gaze, so that one frame less sets nothing.
#[test]
fn a_gaze_looks_at_the_neck() {
    // Of the boundary's heads, 8 draws one to the right.
    let mut bench = Bench::drawing(tts(), 8);
    bench.now.set(10.013);
    bench.receive(&request("r1", "07-emotion-tristesse"));
    assert_eq!(still_frames(&mut bench, "r1"), 2);
    bench.poll_at(13.493);
    bench.receive(&request("r2", "15-regard"));
    // Its first frame has the number of the last one of r1: it does not go out.
    assert_eq!(still_frames(&mut bench, "r2"), 0);
    bench.play_to_the_end();
    bench.now.set(30.013);
    bench.receive(&request("r3", "15-regard"));
    assert_eq!(still_frames(&mut bench, "r3"), 1);
}

/// 06 has only speech and a face: its body frames set nothing, but they go out. At its end the planner may draw a head
/// for the boundary, as this one does.
#[test]
fn speech_only_request_sends_empty_frames() {
    let mut bench = Bench::new(tts());
    bench.receive(&request("r1", "06-emotion-joie"));
    let mut empty = 0;
    for message in bench.play_to_the_end() {
        if let BusMessage::Bap { frames, .. } = message {
            assert_eq!(frames[0].values.len(), 295);
            let mut set = (1..=295).filter(|channel| frames[0].value(*channel).is_some());
            match set.next() {
                None => empty += 1,
                Some(first) => assert!(first >= 51 && set.all(|channel| channel <= 71)),
            }
        }
    }
    assert!(empty > 50, "{empty}");
}

/// Each request gets its own number in `content-id`, as `IDProvider` gives.
#[test]
fn requests_are_numbered() {
    let mut bench = Bench::new(tts());
    let mut content_id = |id: &str| {
        let now = &bench.now;
        let out = bench
            .service
            .handle(&request(id, "01-salutation"), &|| now.get());
        let header = out[0].headers.iter().find(|(name, _)| name == "content-id");
        header.unwrap().1.clone()
    };
    let (first, second) = (content_id("a"), content_id("a"));
    assert!(first.starts_with("a_") && second.starts_with("a_"));
    assert_ne!(first, second);
}

/// A body message has its request's number too, then the wall clock's time (`BAPSender.java:56`).
#[test]
fn a_body_message_tells_both_clocks() {
    let mut bench = Bench::new(tts());
    bench.receive(&request("a", "04-geste-battement"));
    bench.receive(&request("b", "04-geste-battement"));
    let out = &bench.service.poll(10.0)[0];
    let header = |wanted: &str| {
        let header = out.headers.iter().find(|(name, _)| name == wanted);
        header.unwrap().1.clone()
    };
    assert_eq!(header("usertime"), "10000");
    let wall = header("content-creation-time");
    assert!(wall.parse::<u64>().unwrap() > 1_700_000_000_000, "{wall}");
    assert_eq!(header("content-id"), format!("b_1{wall}"));
}

/// The clock is read after planning, which includes the TTS: the request starts when it is ready to play.
#[test]
fn a_request_starts_when_its_planning_is_done() {
    let mut bench = Bench::new(tts());
    let reads = Cell::new(0);
    let message = request("r1", "01-salutation");
    let out = bench.service.handle(&message, &|| {
        reads.set(reads.get() + 1);
        20.0 + f64::from(reads.get())
    });
    let published = read(out);
    assert_eq!(
        audio(&published[0]).start_s,
        21.0,
        "first read of the clock"
    );
    // Registered at 22, after its start: `start` goes out with the audio.
    assert_eq!(kinds(&published[1..]), [("r1", FeedbackKind::Start)]);
}
