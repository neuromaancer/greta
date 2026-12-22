//! The program without Java: its own broker, on a free port.

mod common;

use std::path::PathBuf;
use std::process::Stdio;
use std::time::Duration;

use common::{fml, repo};
use greta_bus::client::BusClient;
use greta_bus::messages::{BusMessage, FeedbackKind, Topics};
use greta_bus::requests::{RequestId, fml_request};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, BufReader, Lines};
use tokio::process::{Child, ChildStdout, Command};
use tokio::time::timeout;

const PATIENCE: Duration = Duration::from_secs(60);

/// The program in this checkout, on any free port.
fn program(environment: &[(&str, &str)]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_greta-core"));
    command
        .arg("--greta")
        .arg(repo())
        .env_remove("GRETA_TTS_WORKER")
        .env_remove("GRETA_TTS_REPLAY")
        .envs(environment.iter().copied())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    command
}

/// A program that runs, and what it said when it was ready.
struct Core {
    /// Ends when this is dropped; only the tests of signals do more with it.
    #[cfg_attr(not(unix), expect(dead_code))]
    child: Child,
    address: String,
    voice: String,
    _output: Lines<BufReader<ChildStdout>>,
}

async fn start(environment: &[(&str, &str)]) -> Core {
    let mut child = program(environment).args(["--port", "0"]).spawn().unwrap();
    let mut output = BufReader::new(child.stdout.take().unwrap()).lines();
    let ready = async {
        while let Some(line) = output.next_line().await.unwrap() {
            if let Some(ready) = line.strip_prefix("greta-core ready on ") {
                return Some(ready.to_string());
            }
        }
        None
    };
    let ready = timeout(PATIENCE, ready).await.expect("not ready");
    let ready = ready.expect("ended before it was ready");
    let (address, voice) = ready.split_once(": ").unwrap();
    Core {
        child,
        address: address.to_string(),
        voice: voice.to_string(),
        _output: output,
    }
}

/// Exit code and error output of a program that ends by itself.
async fn ended(mut command: Command) -> (Option<i32>, String) {
    let mut child = command.spawn().unwrap();
    let mut error = String::new();
    let output = child.stderr.as_mut().unwrap().read_to_string(&mut error);
    timeout(PATIENCE, output)
        .await
        .expect("it goes on")
        .unwrap();
    let status = timeout(PATIENCE, child.wait()).await.unwrap().unwrap();
    (status.code(), error)
}

/// Plays 01 as any client would; what it was answered.
async fn play(address: &str) -> Vec<BusMessage> {
    let topics = Topics::default();
    let all = [&topics.feedback, &topics.bap, &topics.fap, &topics.audio];
    let mut client = BusClient::connect(address, topics.clone(), &all.map(String::clone))
        .await
        .unwrap();
    let id = RequestId::new("r1").unwrap();
    let request = fml_request(&topics, &id, &fml("01-salutation")).unwrap();
    client.send(request).await.unwrap();
    let mut answer = Vec::new();
    loop {
        let message = timeout(PATIENCE, client.next()).await.expect("no end");
        let message = message.expect("closed").unwrap();
        let last = matches!(&message, BusMessage::Feedback(f) if f.kind != FeedbackKind::Start);
        answer.push(message);
        if last {
            return answer;
        }
    }
}

/// The sound of a recording, `start`, frames, `end`.
fn assert_played(answer: &[BusMessage]) {
    let mut told = Vec::new();
    let (mut sounds, mut body, mut face) = (Vec::new(), 0, 0);
    for message in answer {
        match message {
            BusMessage::Feedback(f) => told.push((f.request_id.as_str(), f.kind.clone())),
            BusMessage::Audio(audio) => sounds.push(audio.pcm.clone()),
            BusMessage::Bap { .. } => body += 1,
            BusMessage::Fap { .. } => face += 1,
            other => panic!("{other:?}"),
        }
    }
    let expected = [("r1", FeedbackKind::Start), ("r1", FeedbackKind::End)];
    assert_eq!(told, expected);
    assert!(body > 40 && face > 40, "{body} and {face} frames");
    let recordings = std::fs::read_dir(repo().join("tests/tts")).unwrap();
    let recorded = recordings.filter(|file| {
        let file = file.as_ref().unwrap().path();
        sounds.len() == 1 && std::fs::read(file).unwrap() == sounds[0]
    });
    assert_eq!(recorded.count(), 1, "{} sounds", sounds.len());
}

const RECORDED: (&str, &str) = ("GRETA_TTS_REPLAY", "tests/tts");

#[tokio::test]
async fn it_plays_on_the_real_topics() {
    let core = start(&[RECORDED]).await;
    assert!(core.address.starts_with("127.0.0.1:"), "{}", core.address);
    assert!(core.voice.contains("recorded"), "{}", core.voice);
    assert_played(&play(&core.address).await);
}

#[tokio::test]
async fn a_second_one_is_refused() {
    let core = start(&[RECORDED]).await;
    let (_, port) = core.address.split_once(':').unwrap();
    let mut second = program(&[RECORDED]);
    second.args(["--port", port]);
    let (code, error) = ended(second).await;
    assert_eq!(code, Some(1), "{error}");
    assert!(error.contains(&format!("port {port} is taken")), "{error}");
    assert_played(&play(&core.address).await);
}

#[tokio::test]
async fn without_a_voice_it_does_not_start() {
    let mut mute = program(&[("GRETA_TTS_WORKER", "no-such-program")]);
    mute.args(["--port", "0"]);
    let (code, error) = ended(mute).await;
    assert_eq!(code, Some(1), "{error}");
    assert!(error.contains("no-such-program"), "{error}");
    assert!(error.contains("GRETA_TTS_REPLAY"), "{error}");
    let mut nothing = program(&[("GRETA_TTS_REPLAY", "tests/no-such-folder")]);
    nothing.args(["--port", "0"]);
    let (code, error) = ended(nothing).await;
    assert_eq!(code, Some(1), "{error}");
    assert!(error.contains("no-such-folder"), "{error}");
}

#[tokio::test]
async fn bad_options_give_2_and_the_usage() {
    let mut bad = program(&[]);
    bad.args(["--host", "h"]);
    let (code, error) = ended(bad).await;
    assert_eq!(code, Some(2), "{error}");
    assert!(error.contains("usage: greta-core"), "{error}");
}

/// The recordings again, but through the protocol of the speech workers. It comes before `GRETA_TTS_REPLAY`, which the
/// worker reads itself.
#[tokio::test]
async fn it_speaks_through_a_worker() {
    let name = format!("greta-tts-worker{}", std::env::consts::EXE_SUFFIX);
    let worker = PathBuf::from(env!("CARGO_BIN_EXE_greta-core")).with_file_name(name);
    if !worker.is_file() {
        eprintln!("skipped: {} is not built", worker.display());
        return;
    }
    let worker = worker.to_str().unwrap();
    let store = repo().join("tests/tts").canonicalize().unwrap();
    let store = ("GRETA_TTS_REPLAY", store.to_str().unwrap());
    let core = start(&[("GRETA_TTS_WORKER", worker), store]).await;
    assert!(core.voice.contains("greta-tts-worker"), "{}", core.voice);
    assert_played(&play(&core.address).await);
}

#[cfg(unix)]
mod signals {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    /// A worker that never ends by itself, and the file into which it writes its number.
    fn worker(name: &str, says: &str) -> (PathBuf, PathBuf) {
        let name = format!("{name}-{}", std::process::id());
        let script = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
        let number = script.with_extension("number");
        let _ = std::fs::remove_file(&number);
        let text = format!(
            "#!/bin/sh\necho $$ > '{}'\n{says}\nsleep 1000\n",
            number.display()
        );
        std::fs::write(&script, text).unwrap();
        std::fs::set_permissions(&script, PermissionsExt::from_mode(0o755)).unwrap();
        (script, number)
    }

    async fn signal(name: &str, process: &str) -> bool {
        let done = Command::new("kill")
            .args([name, process])
            .stderr(Stdio::null())
            .status();
        done.await.unwrap().success()
    }

    /// It ends with 0 and says why, and so has its worker ended, whose files are deleted.
    async fn assert_ends(mut child: Child, name: &str, (script, number): &(PathBuf, PathBuf)) {
        assert!(signal(name, &child.id().unwrap().to_string()).await);
        let status = timeout(PATIENCE, child.wait()).await.expect("it goes on");
        assert_eq!(status.unwrap().code(), Some(0), "{name}");
        let mut said = String::new();
        let output = child.stderr.as_mut().unwrap().read_to_string(&mut said);
        output.await.unwrap();
        let why = if name == "-INT" { "Ctrl+C" } else { "SIGTERM" };
        let last = format!("greta-core: asked to end ({why})");
        assert_eq!(said.lines().last(), Some(&*last), "{said}");
        let worker = std::fs::read_to_string(number).unwrap();
        assert!(!signal("-0", worker.trim()).await, "the worker lives");
        for file in [script, number] {
            std::fs::remove_file(file).unwrap();
        }
    }

    #[tokio::test]
    async fn sigterm_and_ctrl_c_end_it_with_0() {
        for name in ["-TERM", "-INT"] {
            let files = worker(&format!("worker{name}"), "echo ready");
            let core = start(&[("GRETA_TTS_WORKER", files.0.to_str().unwrap())]).await;
            assert_ends(core.child, name, &files).await;
        }
    }

    /// The first start of the Python worker can take minutes.
    #[tokio::test]
    async fn it_can_be_ended_before_it_is_ready() {
        let files = worker("worker-slow", "");
        let mut slow = program(&[("GRETA_TTS_WORKER", files.0.to_str().unwrap())]);
        let mut child = slow.args(["--port", "0"]).spawn().unwrap();
        let started = async {
            while !std::fs::read_to_string(&files.1).is_ok_and(|text| text.ends_with('\n')) {
                assert_eq!(child.try_wait().unwrap(), None, "it ended");
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        };
        timeout(PATIENCE, started).await.expect("no worker");
        assert_ends(child, "-TERM", &files).await;
    }
}
