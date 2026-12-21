//! The core next to a running Greta. Ignored by default (CI has no Greta); run with
//!     GRETA_TTS_REPLAY=tests/tts ./run.sh minimal-headless-activemq      (see the greta-build-test skill)
//!     uv run python tests/wait_greta.py
//!     cargo test -p greta-core --test live -- --ignored --test-threads=1
//! No other greta-core may run: two would both answer on the shadow topics.

mod common;

use std::process::Stdio;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use common::{fml, repo};
use greta_bus::client::BusClient;
use greta_bus::messages::{Audio, BusMessage, Feedback, FeedbackKind, Topics};
use greta_bus::requests::{RequestId, fml_request};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::{Child, Command};
use tokio::time::timeout;

const BROKER: &str = "127.0.0.1:61613";

/// Starts greta-core and waits until it is subscribed; it is killed when dropped.
async fn core() -> Child {
    let mut child = Command::new(env!("CARGO_BIN_EXE_greta-core"))
        .arg("--greta")
        .arg(repo())
        .args(["--host", "127.0.0.1"])
        .env("GRETA_TTS_REPLAY", "tests/tts")
        .stdout(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
    let ready = async {
        while let Some(line) = lines.next_line().await.unwrap() {
            if line.starts_with("greta-core on ") {
                return true;
            }
        }
        false
    };
    let ready = timeout(Duration::from_secs(20), ready).await;
    assert_eq!(ready, Ok(true), "greta-core did not start");
    // Keep its stdout open, or its next line would fail.
    tokio::spawn(async move { while let Ok(Some(_)) = lines.next_line().await {} });
    // Its subscriptions were sent before that line; the broker handles them in the meantime.
    tokio::time::sleep(Duration::from_millis(300)).await;
    child
}

async fn listen(topics: Topics) -> BusClient {
    let subscribe = [topics.audio.clone(), topics.feedback.clone()];
    BusClient::connect(BROKER, topics, &subscribe)
        .await
        .unwrap()
}

/// The audio and the feedback of request `id`, until its `end`.
async fn until_end(bus: &mut BusClient, id: &RequestId) -> (Vec<Audio>, Vec<Feedback>) {
    let (mut audio, mut feedback) = (Vec::new(), Vec::new());
    loop {
        let message = timeout(Duration::from_secs(30), bus.next())
            .await
            .expect("no message within 30 s")
            .expect("connection closed")
            .unwrap();
        match message {
            BusMessage::Audio(a) if a.request_id == id.as_str() => audio.push(a),
            BusMessage::Feedback(f) if f.request_id == id.as_str() => {
                let ended = f.kind != FeedbackKind::Start;
                feedback.push(f);
                if ended {
                    return (audio, feedback);
                }
            }
            _ => {}
        }
    }
}

#[tokio::test]
#[ignore = "needs Greta running minimal-headless-activemq"]
async fn shadow_01_has_java_audio_and_ends() {
    let _core = core().await;
    let mut java = listen(Topics::default()).await;
    let mut rust = listen(Topics::shadow()).await;
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let id = RequestId::new(&format!("rscore{nanos:x}")).unwrap();
    let request = fml_request(java.topics(), &id, &fml("01-salutation")).unwrap();
    java.send(request).await.unwrap();
    let ((java_audio, java_feedback), (audio, feedback)) =
        tokio::join!(until_end(&mut java, &id), until_end(&mut rust, &id));

    assert_eq!((java_audio.len(), audio.len()), (1, 1));
    assert!(audio[0].pcm == java_audio[0].pcm, "not Java's audio bytes");
    assert_eq!(audio[0].format, java_audio[0].format);

    let kinds: Vec<_> = feedback.iter().map(|f| &f.kind).collect();
    assert_eq!(kinds, [&FeedbackKind::Start, &FeedbackKind::End]);
    let length = |f: &[Feedback]| f[1].time_ms - f[0].time_ms;
    let late = feedback[0].time_ms as f64 - audio[0].start_s * 1000.0;
    println!(
        "end - start: Rust {} ms, Java {} ms; start {late:.0} ms after the audio",
        length(&feedback),
        length(&java_feedback)
    );
    // Acceptance rule 3 of the timing contract; rule 2 (the length) is measured over several passes.
    assert!((0.0..=40.0).contains(&late), "start {late} ms after audio");
}
