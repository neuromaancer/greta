//! greta-bus against real frames recorded from Greta (tests/fixtures/, see its README), read with the same codec
//! the client uses. Expected values are read off the fixtures by hand, not computed by the code under test.

use std::path::PathBuf;

use async_stomp::client::ClientCodec;
use async_stomp::{FromServer, Message};
use bytes::BytesMut;
use greta_bus::frames;
use greta_bus::messages::{AudioFormat, BusMessage, Command, Feedback, FeedbackKind, Topics};
use greta_bus::requests::{RequestId, fml_request};
use greta_bus::stomp::{decode_frame, send_frame};
use tokio_util::codec::{Decoder, Encoder};

fn fixture_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(name)
}

/// Every frame of a fixture file, through the client's codec; the whole file must be consumed.
fn frames_of(name: &str) -> Vec<Message<FromServer>> {
    let mut buf = BytesMut::from(&std::fs::read(fixture_path(name)).unwrap()[..]);
    let mut codec = ClientCodec::new();
    let mut out = Vec::new();
    while let Some(frame) = codec.decode(&mut buf).unwrap() {
        out.push(frame);
    }
    assert!(buf.is_empty(), "{name}: {} bytes left undecoded", buf.len());
    out
}

fn one(name: &str) -> Message<FromServer> {
    let mut frames = frames_of(name);
    assert_eq!(frames.len(), 1, "{name}");
    frames.remove(0)
}

fn message(name: &str) -> BusMessage {
    decode_frame(&Topics::default(), &one(name).content)
        .expect("a MESSAGE frame")
        .unwrap()
}

fn raw_body(name: &str) -> Vec<u8> {
    match one(name).content {
        FromServer::Message { body, .. } => body.unwrap_or_default(),
        other => panic!("{name}: not a MESSAGE: {other:?}"),
    }
}

#[test]
fn connected_is_stomp_1_2_and_carries_no_greta_message() {
    let frame = one("connected.stomp");
    assert!(
        matches!(&frame.content, FromServer::Connected { version, .. } if version == "1.2"),
        "{frame:?}"
    );
    assert!(decode_frame(&Topics::default(), &frame.content).is_none());
}

#[test]
fn fap_fixture_decodes_and_reencodes_byte_for_byte() {
    let BusMessage::Fap { request_id, frames } = message("fap.stomp") else {
        panic!("not FAP")
    };
    assert_eq!(request_id, "fx03");
    assert_eq!(frames.len(), 1);
    let frame = &frames[0];
    assert_eq!(frame.number, 342);
    assert_eq!(frame.values.len(), 69);
    assert_eq!(frame.values.iter().flatten().count(), 32);
    assert_eq!(
        (frame.value(3), frame.value(4), frame.value(5)),
        (Some(8), Some(-6), Some(-51))
    );
    assert_eq!(frame.value(1), None);
    assert_eq!(frames::encode(&frames).into_bytes(), raw_body("fap.stomp"));
}

#[test]
fn bap_fixture_decodes_and_reencodes_byte_for_byte() {
    let BusMessage::Bap { request_id, frames } = message("bap.stomp") else {
        panic!("not BAP")
    };
    assert_eq!(request_id, "fx03");
    let frame = &frames[0];
    assert_eq!(frame.number, 343);
    assert_eq!(frame.values.len(), 295);
    assert_eq!(frame.values.iter().flatten().count(), 77);
    assert_eq!(frame.value(32), Some(-62163));
    assert_eq!(frame.value(31), None);
    assert_eq!(frames::encode(&frames).into_bytes(), raw_body("bap.stomp"));
}

#[test]
fn audio_fixture_has_its_format_start_and_whole_pcm() {
    let BusMessage::Audio(audio) = message("audio.stomp") else {
        panic!("not audio")
    };
    assert_eq!(audio.request_id, "fx03");
    assert_eq!(audio.start_s, 13.671);
    assert_eq!(
        audio.format,
        AudioFormat {
            encoding: "PCM_SIGNED".into(),
            sample_rate: 16000.0,
            sample_size_bits: 16,
            channels: 1,
            frame_size: 2,
            frame_rate: 16000.0,
            big_endian: false,
        }
    );
    assert_eq!(audio.pcm.len(), 65_246);
    assert_eq!(audio.duration_s(), 2.0389375);
}

#[test]
fn feedback_fixtures() {
    let cases = [
        ("feedback-start.stomp", "fx03", FeedbackKind::Start, 13_684),
        ("feedback-end.stomp", "fx03", FeedbackKind::End, 16_210),
        (
            "feedback-stopped.stomp",
            "fx11",
            FeedbackKind::Stopped,
            80_375,
        ),
        (
            "feedback-cancel-start.stomp",
            "cancel-fx11",
            FeedbackKind::Start,
            80_375,
        ),
        (
            "feedback-cancel-end.stomp",
            "cancel-fx11",
            FeedbackKind::End,
            81_170,
        ),
    ];
    for (name, id, kind, time_ms) in cases {
        assert_eq!(
            message(name),
            BusMessage::Feedback(Feedback {
                request_id: id.into(),
                kind,
                time_ms
            }),
            "{name}"
        );
    }
}

#[test]
fn command_fixtures() {
    let info = |has_fap, has_bap| Command::DataInfo {
        has_audio: false,
        has_fap,
        has_bap,
    };
    let command = |name| match message(name) {
        BusMessage::Command { command, .. } => command,
        other => panic!("{name}: {other:?}"),
    };
    assert_eq!(command("command-datainfo-fap.stomp"), info(true, false));
    assert_eq!(command("command-datainfo-bap.stomp"), info(false, true));
    assert_eq!(
        command("command-play.stomp"),
        Command::Play {
            start_at: 0,
            lifetime: 10_000,
            priority: 1
        }
    );
}

#[test]
fn cancel_fixture_names_its_request() {
    assert_eq!(
        message("cancel.stomp"),
        BusMessage::Cancel {
            request_id: "fx11".into()
        }
    );
}

#[test]
fn fml_fixture_is_what_fml_request_builds_from_the_same_file() {
    // The recorder set the id with the Python client's set_fml_id; the Rust one must give the same bytes.
    let file =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../tests/fml/03-geste-pointage.xml");
    let fml = std::fs::read_to_string(file).unwrap();
    let out = fml_request(&Topics::default(), &RequestId::new("fx03").unwrap(), &fml).unwrap();
    assert_eq!(out.body, raw_body("fml.stomp"));
    assert_eq!(
        message("fml.stomp"),
        BusMessage::Fml {
            content_id: Some("fx03".into()),
            fml: String::from_utf8(out.body).unwrap(),
        }
    );
}

#[test]
fn whole_request_decodes_frame_by_frame() {
    let frames = frames_of("request-03.stomp");
    assert_eq!(frames.len(), 126);
    let messages: Vec<BusMessage> = frames
        .iter()
        .map(|f| {
            decode_frame(&Topics::default(), &f.content)
                .unwrap()
                .unwrap()
        })
        .collect();
    let count = |pred: fn(&BusMessage) -> bool| messages.iter().filter(|m| pred(m)).count();
    assert_eq!(count(|m| matches!(m, BusMessage::Fap { .. })), 59);
    assert_eq!(count(|m| matches!(m, BusMessage::Bap { .. })), 63);
    assert_eq!(count(|m| matches!(m, BusMessage::Fml { .. })), 1);
    assert_eq!(count(|m| matches!(m, BusMessage::Audio(_))), 1);
    assert_eq!(count(|m| matches!(m, BusMessage::Feedback(_))), 2);
    // An idle face frame of the previous request arrives first (contract of the FAP Sender).
    assert!(
        matches!(&messages[0], BusMessage::Fap { request_id, .. } if request_id == "gc-607d88cc3611")
    );
    assert!(matches!(
        messages.last(),
        Some(BusMessage::Feedback(Feedback { kind: FeedbackKind::End, request_id, .. })) if request_id == "fx03"
    ));
}

#[test]
fn send_frame_has_no_content_length_for_a_text_body() {
    let out = fml_request(
        &Topics::default(),
        &RequestId::new("fx03").unwrap(),
        "<fml-apml/>",
    )
    .unwrap();
    let mut bytes = BytesMut::new();
    ClientCodec::new()
        .encode(send_frame(out), &mut bytes)
        .unwrap();
    let text = String::from_utf8(bytes.to_vec()).unwrap();
    assert!(text.starts_with("SEND\n"), "{text:?}");
    assert!(
        text.contains("\ndestination:/topic/greta.input.FML\n"),
        "{text:?}"
    );
    assert!(text.contains("\ncontent-id:fx03\n"), "{text:?}");
    assert!(!text.contains("content-length"), "{text:?}");
    assert!(text.ends_with("\n\n<fml-apml id=\"fx03\"/>\0"), "{text:?}");
}

#[test]
fn recording_the_whole_request_keeps_its_own_frames_and_audio() {
    use greta_bus::capture::Recording;
    let mut rec = Recording::new(&RequestId::new("fx03").unwrap());
    let mut ended = false;
    for frame in frames_of("request-03.stomp") {
        let msg = decode_frame(&Topics::default(), &frame.content)
            .unwrap()
            .unwrap();
        ended = rec.feed(&msg);
    }
    assert!(ended);
    assert_eq!(rec.end(), Some("end"));
    // 59 FAP messages, minus the idle one of the previous request; 63 BAP; one audio of 65,246 bytes.
    assert_eq!(frames::decode(&rec.faps_text()).unwrap().len(), 58);
    assert_eq!(frames::decode(&rec.baps_text()).unwrap().len(), 63);
    assert_eq!(rec.audio_text(), "13.671 2.0389375\n");
}
