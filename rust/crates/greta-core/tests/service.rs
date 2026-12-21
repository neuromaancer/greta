//! The service without the broker: what it publishes for the messages it receives, on a clock the test moves.

mod common;

use std::cell::Cell;
use std::path::PathBuf;

use common::{VOICE, camille, fml, repo, tts};
use greta_bus::messages::{Audio, BusMessage, Feedback, FeedbackKind, Topics, decode};
use greta_bus::requests::Outgoing;
use greta_core::draw::RandomDraw;
use greta_core::service::Service;
use greta_tts::worker::Replay;
use serde_json::Value;
use sha2::{Digest, Sha256};

/// A service and its clock.
struct Bench {
    service: Service,
    now: Cell<f64>,
}

impl Bench {
    fn new(tts: Replay) -> Bench {
        let service = Service::new(
            Topics::shadow(),
            camille(),
            VOICE,
            Box::new(tts),
            Box::new(RandomDraw::new(1)),
            0.0,
        );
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

    /// Moves the clock from callback to callback until none is left; what was published on the way.
    fn play_to_the_end(&mut self) -> Vec<BusMessage> {
        let mut published = Vec::new();
        while let Some(due) = self.service.next_due() {
            published.extend(self.poll_at(due + 0.001));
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

/// `(request, kind)` of each message, all feedback.
fn kinds(messages: &[BusMessage]) -> Vec<(&str, FeedbackKind)> {
    messages
        .iter()
        .map(|message| match message {
            BusMessage::Feedback(Feedback {
                request_id, kind, ..
            }) => (request_id.as_str(), kind.clone()),
            other => panic!("not feedback: {other:?}"),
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

    let feedback = bench.play_to_the_end();
    assert_eq!(
        kinds(&feedback),
        [("r1", FeedbackKind::Start), ("r1", FeedbackKind::End)]
    );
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
