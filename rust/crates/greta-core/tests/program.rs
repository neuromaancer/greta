//! The program without Java: its own broker, on a free port.

mod common;

use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;
use std::process::Stdio;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use common::files::as_sent;
use common::made_up::MadeUp;
use common::{VOICE, camille, fake_script, fml, repo};
use greta_bus::client::BusClient;
use greta_bus::messages::{Audio, BusMessage, FeedbackKind, Topics};
use greta_bus::requests::{
    RequestId, conversation_request, fml_request, play_request, propose_request, revoke_request,
};
use greta_core::body::joints::{channels, joint};
use greta_core::character::Character;
use greta_core::draw::RandomDraw;
use greta_core::face::Direction;
use greta_core::fml::{Intention, first_sentence, meaning, parse, sentence};
use greta_core::gesture::schedule;
use greta_core::planner::plan;
use greta_core::signals::Modality;
use greta_core::ways::aside::{DRAWS, drawn};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader, Lines};
use tokio::net::{TcpListener, TcpStream};
use tokio::process::{Child, ChildStdout, Command};
use tokio::time::timeout;
use zeromq::{PubSocket, Socket, SocketSend};

const PATIENCE: Duration = Duration::from_secs(60);

/// The program in this checkout, on any free port.
fn program(environment: &[(&str, &str)]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_greta-core"));
    command
        .arg("--greta")
        .arg(repo())
        .env_remove("GRETA_TTS")
        .env_remove("GRETA_TTS_WORKER")
        .env_remove("GRETA_TTS_REPLAY")
        .env_remove("GRETA_TTS_RECORD")
        .env_remove("CEREPROC_SDK_DIR")
        .env_remove("CEREPROC_VOICE")
        .env_remove("CEREPROC_LICENSE")
        .env_remove("GRETA_COUNSELLOR")
        .env_remove("GRETA_DEEPGRAM")
        .envs(environment.iter().copied())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    command
}

/// A program that runs, and what it said when it was ready.
struct Core {
    /// Ends when this is dropped.
    child: Child,
    address: String,
    voice: String,
    /// What it said before it was ready.
    before: Vec<String>,
    output: Lines<BufReader<ChildStdout>>,
}

impl Core {
    /// The port that `way` listens on.
    fn port(&self, way: &str) -> u16 {
        let line = format!("greta-core: {way}: port ");
        let port = self.before.iter().find_map(|l| l.strip_prefix(&line));
        let port = port.and_then(|rest| rest.strip_suffix(" is open"));
        port.unwrap_or_else(|| panic!("no {way} in {:?}", self.before))
            .parse()
            .unwrap()
    }

    /// Reads on until it says `line`, unless it was said before it was ready.
    async fn says(&mut self, line: &str) {
        if self.before.iter().any(|said| said == line) {
            return;
        }
        let said = async {
            while let Some(said) = self.output.next_line().await.unwrap() {
                if said == line {
                    return;
                }
            }
            panic!("it ended without {line:?}");
        };
        let said = timeout(PATIENCE, said).await;
        said.unwrap_or_else(|_| panic!("it never said {line:?}"));
    }
}

impl Core {
    /// Reads on until it says something that begins like this.
    async fn begins(&mut self, start: &str) {
        let said = async {
            while let Some(said) = self.output.next_line().await.unwrap() {
                if said.starts_with(start) {
                    return;
                }
            }
            panic!("it ended without {start:?}");
        };
        let said = timeout(PATIENCE, said).await;
        said.unwrap_or_else(|_| panic!("it never said {start:?}"));
    }
}

async fn start(environment: &[(&str, &str)]) -> Core {
    start_with(environment, &[]).await
}

async fn start_with(environment: &[(&str, &str)], options: &[&str]) -> Core {
    let mut child = program(environment)
        .args(["--port", "0"])
        .args(options)
        .spawn()
        .unwrap();
    let mut output = BufReader::new(child.stdout.take().unwrap()).lines();
    let mut before = Vec::new();
    let ready = async {
        while let Some(line) = output.next_line().await.unwrap() {
            if let Some(ready) = line.strip_prefix("greta-core ready on ") {
                return Some(ready.to_string());
            }
            before.push(line);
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
        before,
        output,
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
async fn nothing_is_open_without_options() {
    let core = start(&[RECORDED]).await;
    let open = core.before.iter().filter(|line| line.contains("port"));
    assert_eq!(open.count(), 0, "{:?}", core.before);
}

/// The lines of a model move her face without any request, and she still speaks.
#[tokio::test]
async fn a_model_moves_the_face() {
    let mut core = start_with(&[RECORDED], &["--modiff-vq=0"]).await;
    let topics = Topics::default();
    let mut client = BusClient::connect(&core.address, topics.clone(), &[topics.fap])
        .await
        .unwrap();
    let port = core.port("MODIFF_VQ");
    let mut model = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
    core.says("greta-core: MODIFF_VQ: connected").await;
    let lines = repo().join("rust/crates/greta-core/tests/fixtures/ways/modiff.lines");
    let lines = std::fs::read(lines).unwrap();
    model.write_all(&lines).await.unwrap();
    let (mut numbers, mut moved) = (Vec::new(), false);
    while numbers.len() < 10 {
        let message = timeout(PATIENCE, client.next()).await.expect("no face");
        let Some(Ok(BusMessage::Fap { request_id, frames })) = message else {
            panic!("{message:?}");
        };
        assert_eq!(request_id, "From-AU-Parser");
        for frame in frames {
            moved |= frame.values.iter().flatten().any(|value| *value != 0);
            numbers.push(frame.number);
        }
    }
    assert!(moved);
    assert!(numbers.windows(2).all(|two| two[0] < two[1]), "{numbers:?}");
    assert_played(&play(&core.address).await);
    drop(model);
    core.says("greta-core: MODIFF_VQ: the connection has ended")
        .await;
}

/// Nobody asked her for anything, and what a client asks for plays as without them.
#[tokio::test]
async fn her_eyes_move_by_themselves() {
    let core = start_with(&[RECORDED], &["--microsaccades"]).await;
    let topics = Topics::default();
    let mut client = BusClient::connect(&core.address, topics.clone(), &[topics.fap])
        .await
        .unwrap();
    let mut moves = Vec::new();
    while moves.len() < 40 {
        let message = timeout(PATIENCE, client.next()).await.expect("no face");
        let Some(Ok(BusMessage::Fap { request_id, frames })) = message else {
            panic!("{message:?}");
        };
        assert_eq!(request_id, "idle-Microsaccard");
        moves.extend(frames);
    }
    assert!(
        moves
            .windows(2)
            .all(|two| two[0].number + 1 == two[1].number)
    );
    let eyes = |fap: usize| (19..=26).contains(&fap);
    for frame in &moves {
        let mut set = (1..)
            .zip(&frame.values)
            .filter(|(_, value)| value.is_some());
        assert!(set.all(|(fap, _)| eyes(fap)), "{frame:?}");
    }
    assert_ne!(moves[0].values[22..26], moves[39].values[22..26]);
    assert_played(&play(&core.address).await);
}

/// The model of the turn manager connects to the name of the machine, twice, and waits for each answer.
#[tokio::test]
async fn a_word_of_the_turn_manager_makes_her_nod() {
    let mut core = start_with(&[RECORDED], &["--turn-manager=0,0"]).await;
    let topics = Topics::default();
    let mut client = BusClient::connect(&core.address, topics.clone(), &[topics.bap])
        .await
        .unwrap();
    let speaks = ("127.0.0.1", core.port("turn manager, second port"));
    let _speaks = TcpStream::connect(speaks).await.unwrap();
    let words = ("127.0.0.1", core.port("turn manager"));
    let mut model = BufReader::new(TcpStream::connect(words).await.unwrap()).lines();
    let mut answers = Vec::new();
    for line in [
        "[RealTimeGreta] Generator started\r\nnothing\r\n",
        "shortNod\r\n",
    ] {
        answers.push(model.next_line().await.unwrap().unwrap());
        model.get_mut().write_all(line.as_bytes()).await.unwrap();
    }
    answers.push(model.next_line().await.unwrap().unwrap());
    assert_eq!(answers, ["ok", "ok", "ok"]);
    core.says("greta-core: turn manager: connected").await;
    let nod = async {
        loop {
            let message = client.next().await.expect("closed").unwrap();
            if let BusMessage::Bap { request_id, .. } = message {
                return request_id;
            }
        }
    };
    let id = timeout(PATIENCE, nod).await.expect("no nod");
    assert_eq!(id, "woz-nod-short-0");
    #[cfg(unix)]
    {
        let pid = core.child.id().unwrap().to_string();
        let kill = Command::new("kill").args(["-TERM", &pid]).status().await;
        assert!(kill.unwrap().success());
        let last = timeout(PATIENCE, model.next_line()).await.expect("no end");
        assert_eq!(last.unwrap().as_deref(), Some("kill"));
    }
}

/// The sentences are made at the same time, but planned and said in the order in which they came.
#[tokio::test]
async fn several_voices_say_what_one_says() {
    let names = [
        "01-salutation",
        "12-deux-phrases",
        "01-salutation",
        "16-hochement",
    ];
    let mut said: Vec<Vec<(String, Vec<u8>)>> = Vec::new();
    for voices in ["1", "3"] {
        let environment = [RECORDED, ("GRETA_CORE_SEED", "1")];
        let core = start_with(&environment, &["--voices", voices]).await;
        let topics = Topics::default();
        let audio = [topics.audio.clone()];
        let mut client = BusClient::connect(&core.address, topics.clone(), &audio)
            .await
            .unwrap();
        for (n, name) in names.iter().enumerate() {
            let appended = fml(name).replacen("<fml-apml", r#"<fml-apml composition="append""#, 1);
            let id = RequestId::new(&format!("r{n}")).unwrap();
            let request = fml_request(&topics, &id, &appended).unwrap();
            client.send(request).await.unwrap();
        }
        let mut sounds = Vec::new();
        // The second request has two sentences.
        while sounds.len() < 5 {
            let message = timeout(PATIENCE, client.next()).await.expect("no sound");
            let Some(Ok(BusMessage::Audio(audio))) = message else {
                panic!("{message:?}");
            };
            sounds.push((audio.request_id, audio.pcm));
        }
        said.push(sounds);
    }
    let ids: Vec<&str> = said[0].iter().map(|(id, _)| id.as_str()).collect();
    assert_eq!(ids, ["r0", "r1", "r1", "r2", "r3"]);
    assert!(said[0] == said[1]);
}

/// Two characters whose clocks began at the same moment, though they started one after the other.
#[tokio::test]
async fn characters_can_share_a_clock() {
    let millis = || {
        let since = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
        since.as_millis() as u64
    };
    let zero = millis() - 60_000;
    for _ in 0..2 {
        let core = start_with(&[RECORDED], &["--time-zero", &zero.to_string()]).await;
        let topics = Topics::default();
        let feedback = [topics.feedback.clone()];
        let mut client = BusClient::connect(&core.address, topics.clone(), &feedback)
            .await
            .unwrap();
        let id = RequestId::new("r1").unwrap();
        let request = fml_request(&topics, &id, &fml("01-salutation")).unwrap();
        client.send(request).await.unwrap();
        let message = timeout(PATIENCE, client.next()).await.expect("no start");
        let now = (millis() - zero) as i64;
        let Some(Ok(BusMessage::Feedback(start))) = message else {
            panic!("{message:?}");
        };
        // The start is told when it comes, and gives the time of it.
        assert!((start.time_ms - now).abs() < 2000, "{start:?} {now}");
    }
    let seconds = ["--port", "0", "--time-zero", "1700000000"];
    let output = program(&[RECORDED]).args(seconds).output().await.unwrap();
    let error = String::from_utf8_lossy(&output.stderr).into_owned();
    assert!(error.contains("not within the last day"), "{error}");
}

/// From OpenFace to a model, through the program.
#[tokio::test]
async fn openface_reaches_a_model() {
    let mut openface = PubSocket::new();
    let from = openface.bind("tcp://127.0.0.1:0").await.unwrap();
    let from = from.to_string().replace("tcp://", "");
    let model = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let to = model.local_addr().unwrap().to_string();
    let options = [&format!("--openface={from}"), "--pass-on", &to];
    let mut core = start_with(&[RECORDED], &options).await;
    let (model, _) = timeout(PATIENCE, model.accept()).await.unwrap().unwrap();
    let mut model = BufReader::new(model).lines();
    let line = async {
        loop {
            for message in ["HEADER:timestamp,AU01_r", "DATA:1.5,2.5"] {
                openface.send(message.into()).await.unwrap();
            }
            let wait = Duration::from_millis(20);
            if let Ok(line) = timeout(wait, model.next_line()).await {
                return line.unwrap().unwrap();
            }
        }
    };
    let line = timeout(PATIENCE, line).await.expect("no line");
    assert!(line.starts_with("1.5,0.5,0,"), "{line}");
    core.says("greta-core: OpenFace: connected").await;
}

/// A folder with what the scripts answer and a voice that can say it; deleted afterwards.
struct Answers(PathBuf);

impl Answers {
    /// `answers` as the counsellor prints them, with `--` between two; `spoken` are the sentences in them.
    fn new(name: &str, answers: &str, spoken: &[&str]) -> Answers {
        let name = format!("{name}-{}", std::process::id());
        let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("MICounselorIncrementalDA.txt"), answers).unwrap();
        let end = std::fs::read_to_string(repo().join("bin/fml_endSentence.xml")).unwrap();
        let mut voice = MadeUp::default();
        for text in spoken {
            // As the first one of an answer and as a later one.
            say(first_sentence(text), &mut voice);
            say(sentence(text), &mut voice);
        }
        say(parse(&end).unwrap(), &mut voice);
        voice.write(&folder).unwrap();
        Answers(folder)
    }

    async fn start(&self, options: &[&str]) -> Core {
        self.start_in(&[], options).await
    }

    /// With `more` in its environment.
    async fn start_in(&self, more: &[(&str, &str)], options: &[&str]) -> Core {
        let (folder, script) = (self.0.to_str().unwrap(), fake_script());
        let script = script.to_str().unwrap();
        let environment = [
            ("GRETA_TTS_REPLAY", folder),
            ("GRETA_COUNSELLOR", script),
            ("GRETA_DEEPGRAM", script),
            ("FAKE_SCRIPT", folder),
        ];
        start_with(&[&environment, more].concat(), options).await
    }

    /// What the voice was given for `sound`.
    fn ssml_of(&self, sound: &Audio) -> String {
        let recordings = std::fs::read_dir(&self.0).unwrap();
        let mut recordings = recordings.map(|file| file.unwrap().path());
        let recording = recordings.find(|file| std::fs::read(file).unwrap() == sound.pcm);
        let ssml = recording.expect("no such sound").with_extension("ssml");
        std::fs::read_to_string(ssml).unwrap()
    }
}

impl Drop for Answers {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn say(intentions: Vec<Intention>, voice: &mut MadeUp) {
    plan(
        intentions,
        &camille(),
        VOICE,
        voice,
        &mut RandomDraw::new(0),
    )
    .unwrap();
}

/// The second sentence is the longest: in Java, the third could overtake it.
#[tokio::test]
async fn an_answer_is_spoken_in_order() {
    let sentences = [
        "Bonjour, je suis là.",
        "Dites-moi ce qui vous amène aujourd'hui & ce que vous en pensez vous-même.",
        "Oui ?",
    ];
    let [first, second, third] = sentences;
    let answers = format!("START:{first}\n{second}\n[MICounselorIncrementalDA] x\n{third}\nSTOP\n");
    let answers = Answers::new("in-order", &answers, &sentences);
    let mut core = answers.start(&["--counsellor=0"]).await;
    let topics = Topics::default();
    let all = [topics.feedback.clone(), topics.audio.clone()];
    let mut client = BusClient::connect(&core.address, topics.clone(), &all)
        .await
        .unwrap();
    let start = conversation_request(&topics, "start");
    client.send(start).await.unwrap();

    let (mut sounds, mut told) = (Vec::new(), Vec::new());
    while !matches!(told.last(), Some((_, FeedbackKind::End))) {
        let message = timeout(PATIENCE, client.next()).await.expect("no end");
        match message.expect("closed").unwrap() {
            BusMessage::Audio(audio) => sounds.push(audio),
            BusMessage::Feedback(f) => told.push((f.request_id, f.kind)),
            other => panic!("{other:?}"),
        }
    }
    let end = "fml-endSentence-3".to_string();
    let expected = [(end.clone(), FeedbackKind::Start), (end, FeedbackKind::End)];
    assert_eq!(told, expected);
    let ids: Vec<&str> = sounds.iter().map(|sound| &*sound.request_id).collect();
    let sentence = |n: usize| format!("fml-mistral-midSentence-{n}");
    // The end has a sound too: a pause of its own.
    let end = "fml-endSentence-3".to_string();
    assert_eq!(ids, [sentence(0), sentence(1), sentence(2), end]);
    for (sound, text) in sounds.iter().zip(sentences) {
        let ssml = answers.ssml_of(sound);
        let word = text.split(' ').next().unwrap();
        assert!(ssml.contains(word), "{text}: {ssml}");
    }
    for two in sounds.windows(2) {
        let (end, next) = (two[0].start_s + two[0].duration_s(), two[1].start_s);
        // A sound lasts whole milliseconds, as in Java.
        assert!(
            next > end - 0.001,
            "{next} s, but the one before ends at {end} s"
        );
    }
    core.says("greta-core: counsellor: [MICounselorIncrementalDA] x")
        .await;
}

/// The user waits for the first word of an answer. The sentences after it keep Java's pause.
#[tokio::test]
async fn an_answer_begins_without_a_pause() {
    let sentences = ["Bonjour, je suis là.", "Oui ?"];
    let answers = format!("START:{}\nSTOP\n", sentences.join("\n"));
    let answers = Answers::new("no-pause", &answers, &sentences);
    let core = answers.start(&["--counsellor=0"]).await;
    let topics = Topics::default();
    let audio = [topics.audio.clone()];
    let mut client = BusClient::connect(&core.address, topics.clone(), &audio)
        .await
        .unwrap();
    let start = conversation_request(&topics, "start");
    client.send(start).await.unwrap();
    for (text, pause) in sentences.into_iter().zip([false, true]) {
        let message = timeout(PATIENCE, client.next()).await.expect("no sound");
        let Some(Ok(BusMessage::Audio(audio))) = message else {
            panic!("{message:?}");
        };
        let ssml = answers.ssml_of(&audio);
        assert_eq!(ssml.contains("<break"), pause, "{text}: {ssml}");
    }
}

/// A line that tells an act would be spoken without the option, so what is left in the terminal does not count.
#[tokio::test]
async fn the_script_is_asked_for_the_acts() {
    let answers = Answers::new("asks-for-acts", "STOP\n", &[]);
    for (left, options, told) in [
        ("0", &["--counsellor=0", "--dialogue-acts"][..], "1"),
        ("1", &["--counsellor=0"], "0"),
    ] {
        let left = [("GRETA_DIALOGUE_ACTS", left)];
        let mut core = answers.start_in(&left, options).await;
        let mut error = BufReader::new(core.child.stderr.take().unwrap()).lines();
        let topics = Topics::default();
        let mut client = BusClient::connect(&core.address, topics.clone(), &[])
            .await
            .unwrap();
        let start = conversation_request(&topics, "start");
        client.send(start).await.unwrap();
        let acts = async {
            while let Some(line) = error.next_line().await.unwrap() {
                if let Some((_, acts)) = line.split_once("DA acts ") {
                    return acts.to_string();
                }
            }
            panic!("it ended");
        };
        let acts = timeout(PATIENCE, acts).await.expect("no script");
        assert_eq!(acts, told, "{options:?}");
    }
}

/// The act of an answer is not spoken, but seen.
#[tokio::test]
async fn an_act_moves_her_hands() {
    let text = "Vous pourriez commencer par un soir par semaine.";
    let camille = camille();
    let seed = (0..100).find(|&seed| {
        let suggestion = meaning(first_sentence(text), ("performative", "suggest"), None);
        let (mut voice, mut draw) = (MadeUp::default(), RandomDraw::new(seed));
        let signals = plan(suggestion, &camille, VOICE, &mut voice, &mut draw).unwrap();
        let gestures = signals.iter().filter(|it| it.modality == Modality::Gesture);
        let mut gestures = gestures.map(|it| schedule(it, &camille.libraries.gestuary));
        gestures.any(|gesture| gesture.unwrap().is_some())
    });
    let seed = seed.expect("she never moves her hands").to_string();
    let elbows = ["l_elbow", "r_elbow"].map(|name| channels(joint(name).unwrap())[0]);
    for (act, options, moves) in [
        (
            "ACT:Give Solution\n",
            &["--counsellor=0", "--dialogue-acts"][..],
            true,
        ),
        ("", &["--counsellor=0"], false),
    ] {
        let answers = format!("{act}START:{text}\nSTOP\n");
        let answers = Answers::new("act", &answers, &[text]);
        let seed = [("GRETA_CORE_SEED", seed.as_str())];
        let core = answers.start_in(&seed, options).await;
        let topics = Topics::default();
        let all = [&topics.feedback, &topics.bap, &topics.audio].map(String::clone);
        let mut client = BusClient::connect(&core.address, topics.clone(), &all)
            .await
            .unwrap();
        let start = conversation_request(&topics, "start");
        client.send(start).await.unwrap();
        let (mut sounds, mut bent) = (Vec::new(), BTreeSet::new());
        loop {
            let message = timeout(PATIENCE, client.next()).await.expect("no end");
            match message.expect("closed").unwrap() {
                BusMessage::Audio(audio) => sounds.push(audio.request_id),
                BusMessage::Bap { frames, .. } => {
                    for frame in frames {
                        bent.insert(elbows.map(|elbow| frame.values[elbow - 1]));
                    }
                }
                BusMessage::Feedback(told) if told.kind == FeedbackKind::End => break,
                BusMessage::Feedback(_) => {}
                other => panic!("{other:?}"),
            }
        }
        // The sentence, and the pause at the end.
        assert_eq!(sounds, ["fml-mistral-midSentence-0", "fml-endSentence-1"]);
        assert_eq!(bent.len() > 1, moves, "{options:?}: {bent:?}");
    }
}

/// What begins before the voice is no request of its own, and does not change what is said.
#[tokio::test]
async fn an_answer_that_begins_early_is_said_as_before() {
    let text = "Je comprends que ce soit difficile.";
    let answers = format!("ACT:Empathic Reaction\nSTART:{text}\nSTOP\n");
    let answers = Answers::new("early", &answers, &[text]);
    let usual = ["--counsellor=0", "--dialogue-acts"];
    let early = ["--counsellor=0", "--dialogue-acts", "--begin-early"];
    let mut said = Vec::new();
    for options in [&usual[..], &early] {
        let mut core = answers.start_in(&[("GRETA_CORE_SEED", "1")], options).await;
        let topics = Topics::default();
        let all = [&topics.feedback, &topics.audio].map(String::clone);
        let mut client = BusClient::connect(&core.address, topics.clone(), &all)
            .await
            .unwrap();
        let start = conversation_request(&topics, "start");
        client.send(start).await.unwrap();
        if options.contains(&"--begin-early") {
            core.begins("request idle-early: ").await;
        }
        let (mut sounds, mut told) = (Vec::new(), Vec::new());
        while !told.ends_with(&[("fml-endSentence-1".to_string(), FeedbackKind::End)]) {
            let message = timeout(PATIENCE, client.next()).await.expect("no end");
            match message.expect("closed").unwrap() {
                BusMessage::Audio(audio) => sounds.push((audio.request_id, audio.pcm.len())),
                BusMessage::Feedback(it) => told.push((it.request_id, it.kind)),
                other => panic!("{other:?}"),
            }
        }
        assert_eq!(sounds.len(), 2);
        said.push((sounds, told));
    }
    assert_eq!(said[0], said[1]);
}

#[tokio::test]
async fn her_eyes_go_aside_before_an_answer() {
    let text = "Vous pourriez commencer par un soir par semaine.";
    let answers = format!("ACT:Give Solution\nSTART:{text}\nSTOP\n");
    let answers = Answers::new("aside", &answers, &[text]);
    let left =
        |seed: &u64| drawn(&mut RandomDraw::new(*seed).apart(DRAWS)) == Some(Direction::Left);
    let seed = (0..100).find(left).unwrap().to_string();
    for (options, moves) in [
        (
            &["--counsellor=0", "--dialogue-acts", "--begin-early"][..],
            true,
        ),
        (&["--counsellor=0", "--dialogue-acts"], false),
    ] {
        let seed = [("GRETA_CORE_SEED", seed.as_str())];
        let core = answers.start_in(&seed, options).await;
        let topics = Topics::default();
        let all = [&topics.feedback, &topics.fap].map(String::clone);
        let mut client = BusClient::connect(&core.address, topics.clone(), &all)
            .await
            .unwrap();
        let start = conversation_request(&topics, "start");
        client.send(start).await.unwrap();
        let mut yaw = BTreeSet::new();
        loop {
            let message = timeout(PATIENCE, client.next()).await.expect("no end");
            match message.expect("closed").unwrap() {
                BusMessage::Fap { frames, .. } => {
                    yaw.extend(frames.iter().filter_map(|frame| frame.values[22]));
                }
                BusMessage::Feedback(told) if told.kind == FeedbackKind::End => break,
                BusMessage::Feedback(_) => {}
                other => panic!("{other:?}"),
            }
        }
        let most = yaw.last().copied().unwrap_or(0);
        assert_eq!(most > 10_000, moves, "{options:?}: {yaw:?}");
    }
}

/// Also while the one before is still being said.
#[tokio::test]
async fn the_first_sentence_of_an_answer_replaces_the_rest() {
    let long = "Je vais vous raconter une longue histoire que vous n'avez pas envie d'entendre.";
    let answers = format!("START:{long}\nSTOP\n--\nSTART:Pardon.\nSTOP\n");
    let answers = Answers::new("replaces", &answers, &[long, "Pardon."]);
    let core = answers.start(&["--counsellor=0"]).await;
    let topics = Topics::default();
    let audio = [topics.audio.clone()];
    let mut client = BusClient::connect(&core.address, topics.clone(), &audio)
        .await
        .unwrap();
    let mut sounds = Vec::new();
    for (command, id) in [("start", "midSentence-0"), ("send Stop !", "midSentence-2")] {
        let command = conversation_request(&topics, command);
        client.send(command).await.unwrap();
        loop {
            let message = timeout(PATIENCE, client.next()).await.expect("no sound");
            let Some(Ok(BusMessage::Audio(audio))) = message else {
                panic!("{message:?}");
            };
            if audio.request_id.ends_with(id) {
                sounds.push(audio);
                break;
            }
        }
    }
    let end = sounds[0].start_s + sounds[0].duration_s();
    assert!(
        sounds[1].start_s < end,
        "{} s, after {end} s",
        sounds[1].start_s
    );
}

/// While the script still writes the answer, and when it is through but she is not.
#[tokio::test]
async fn an_answer_is_interrupted() {
    const LONG: &str = "Je vais vous raconter une longue histoire que vous connaissez peut-être.";
    let options = ["--counsellor=0", "--interruptible"];
    let spoken = [LONG, "La voici.", "Trop tard.", "Pardon."];
    // To the first question, to the interruption, and to the second question.
    for (name, answers) in [
        (
            "writing",
            format!("START:{LONG}\nLa voici.\n--\nTrop tard.\nSTOP\n--\nSTART:Pardon.\nSTOP\n"),
        ),
        (
            "written",
            format!("START:{LONG}\nLa voici.\nSTOP\n--\n--\nSTART:Pardon.\nSTOP\n"),
        ),
    ] {
        let answers = Answers::new(name, &answers, &spoken);
        let mut core = answers.start(&options).await;
        let mut error = BufReader::new(core.child.stderr.take().unwrap()).lines();
        let topics = Topics::default();
        let all = [&topics.feedback, &topics.audio].map(String::clone);
        let mut client = BusClient::connect(&core.address, topics.clone(), &all)
            .await
            .unwrap();
        let ask = conversation_request(&topics, "send Racontez.");
        client.send(ask).await.unwrap();
        let (mut sounds, mut told) = (Vec::new(), Vec::new());
        while told.last() != Some(&FeedbackKind::End) {
            let message = timeout(PATIENCE, client.next()).await.expect("no end");
            match message.expect("closed").unwrap() {
                BusMessage::Audio(audio) => {
                    sounds.push(audio);
                    if sounds.len() == 1 {
                        let stop = conversation_request(&topics, "send Stop !");
                        client.send(stop).await.unwrap();
                    }
                }
                BusMessage::Feedback(feedback) => {
                    assert!(feedback.request_id.starts_with("fml-endSentence"));
                    told.push(feedback.kind);
                }
                other => panic!("{other:?}"),
            }
        }
        // One end, that of the second answer; the pause at the end is a sound too.
        assert_eq!(told, [FeedbackKind::Start, FeedbackKind::End], "{name}");
        let said: Vec<String> = sounds.iter().map(|it| answers.ssml_of(it)).collect();
        assert_eq!(said.len(), 3, "{name}: {said:?}");
        assert!(said[0].contains("histoire") && said[1].contains("Pardon"));
        core.child.start_kill().unwrap();
        let mut got = Vec::new();
        while let Some(line) = error.next_line().await.unwrap() {
            got.extend(line.split_once("DA got ").map(|(_, got)| got.to_string()));
        }
        assert_eq!(got.len(), 3, "{name}: {got:?}");
        assert_eq!(got[1], format!("INTERRUPTED#SEP#{LONG}"));
        assert!(got[2].contains("#SEP#Stop !#SEP#"), "{got:?}");
    }
}

/// What the user says goes to the script; a second question must wait for the answer to the first.
#[tokio::test]
async fn a_command_that_cannot_be_done_is_told() {
    let answers = Answers::new("commands", "Oui.\n--\nNon.\nSTOP\n", &["Oui.", "Non."]);
    let mut core = answers.start(&["--counsellor=0"]).await;
    let topics = Topics::default();
    let mut client = BusClient::connect(&core.address, topics.clone(), &[])
        .await
        .unwrap();
    for (text, said) in [
        ("hello", "conversation: not one of"),
        ("listen", "conversation: DeepGram is off"),
        ("send ", "counsellor: nothing was said"),
        ("send Ça va ?", "counsellor: asked \"Ça va ?\""),
        ("start", "counsellor: still answering"),
        ("stop", "counsellor: asked to stop"),
    ] {
        let command = conversation_request(&topics, text);
        client.send(command).await.unwrap();
        core.begins(&format!("greta-core: {said}")).await;
    }
}

/// In the middle of an answer: in Java, no question is taken any more.
#[tokio::test]
async fn a_script_that_ends_is_started_again() {
    let answers = Answers::new("again", "exit\n", &[]);
    let mut core = answers.start(&["--counsellor=0"]).await;
    let topics = Topics::default();
    let feedback = [topics.feedback.clone()];
    let mut client = BusClient::connect(&core.address, topics.clone(), &feedback)
        .await
        .unwrap();
    for n in 0..2 {
        let start = conversation_request(&topics, "start");
        client.send(start).await.unwrap();
        for said in ["asked to start", "the script has ended"] {
            let said = format!("greta-core: counsellor: {said}");
            core.begins(&said).await;
        }
        // The end of an answer comes all the same: DeepGram and the clients wait for it.
        for kind in [FeedbackKind::Start, FeedbackKind::End] {
            let message = timeout(PATIENCE, client.next()).await.expect("no end");
            let Some(Ok(BusMessage::Feedback(told))) = message else {
                panic!("{message:?}");
            };
            let id = format!("fml-endSentence-{n}");
            assert_eq!((told.request_id, told.kind), (id, kind));
        }
    }
}

#[tokio::test]
async fn without_its_variable_the_core_does_not_start() {
    let script = fake_script();
    let counsellor = ("GRETA_COUNSELLOR", script.to_str().unwrap());
    for (environment, missing) in [
        (&[RECORDED][..], "GRETA_COUNSELLOR"),
        (&[RECORDED, counsellor], "GRETA_DEEPGRAM"),
    ] {
        let mut alone = program(environment);
        alone.args(["--port", "0", "--counsellor=0", "--deepgram=0"]);
        let (code, error) = ended(alone).await;
        assert_eq!(code, Some(1), "{error}");
        assert!(error.contains(missing), "{error}");
    }
}

/// Not even when a client has asked for the answer.
#[tokio::test]
async fn she_does_not_listen_to_herself() {
    let answers = Answers::new("herself", "START:Bonjour.\nSTOP\n", &["Bonjour."]);
    std::fs::write(answers.0.join("DeepGram.txt"), "").unwrap();
    let options = ["--counsellor=0", "--deepgram=0", "--listen-automatically"];
    let mut core = answers.start(&options).await;
    let topics = Topics::default();
    let mut client = BusClient::connect(&core.address, topics.clone(), &[])
        .await
        .unwrap();
    core.begins("greta-core: DeepGram: listens: ").await;
    let start = conversation_request(&topics, "start");
    client.send(start).await.unwrap();
    for said in [
        "greta-core: DeepGram: listens no more",
        "request fml-mistral-midSentence-0: start ",
        "request fml-endSentence-1: start ",
        "greta-core: DeepGram: listens: ",
    ] {
        core.begins(said).await;
    }
}

/// The user speaks, the counsellor answers, and she listens again when that was said, twice in a row.
#[tokio::test]
async fn a_conversation_goes_round() {
    let answers = "START:Oui, et vous ?\nSTOP\n--\nSTART:Au revoir.\nSTOP\n";
    let answers = Answers::new("round", answers, &["Oui, et vous ?", "Au revoir."]);
    let heard = "Speech Started\nInterim Results: private\nIs Final: private\nSpeech Final: Ça va ?\n--\n\
        Utterance End: private\nSpeech Final: Très bien.\n";
    std::fs::write(answers.0.join("DeepGram.txt"), heard).unwrap();
    let options = [
        "--counsellor=0",
        "--deepgram=0",
        "--listen-automatically",
        "--language",
        "FR",
    ];
    let mut core = answers.start(&options).await;
    let mut error = BufReader::new(core.child.stderr.take().unwrap()).lines();
    let (mut deepgram, mut counsellor) = (Vec::new(), Vec::new());
    let round = async {
        while deepgram.len() < 5 {
            let line = error.next_line().await.unwrap().expect("it ended");
            if let Some(got) = line.strip_prefix("fake_script: DeepGram got ") {
                deepgram.push(got.to_string());
            } else if let Some((_, got)) = line.split_once("DA got ") {
                counsellor.push(got.to_string());
            }
        }
    };
    let round = timeout(PATIENCE, round).await;
    assert_eq!(deepgram, ["FR", "STOP", "FR", "STOP", "FR"], "{round:?}");
    assert_eq!(counsellor.len(), 2, "{counsellor:?}");
    for (got, said) in counsellor.iter().zip(["Ça va ?", "Très bien."]) {
        assert!(got.contains(&format!("#SEP#{said}#SEP#")), "{got}");
    }
    // What was not sent to the counsellor is not repeated.
    core.child.start_kill().unwrap();
    let mut said = core.before.clone();
    while let Some(line) = core.output.next_line().await.unwrap() {
        said.push(line);
    }
    let asked = said.iter().filter(|line| line.contains("asked")).count();
    assert_eq!(asked, 2, "{said:?}");
    assert!(
        !said.iter().any(|line| line.contains("private")),
        "{said:?}"
    );
}

/// Every way in, open for a minute: she listens and answers all the time, with nods and words of the turn manager, the
/// face of a model at 25 lines a second and OpenFace beside it:
///     cargo test --release -p greta-core --test program everything -- --ignored --nocapture
#[tokio::test(flavor = "multi_thread")]
#[ignore = "takes a minute"]
async fn everything_at_once() {
    const LASTS: Duration = Duration::from_secs(60);
    const LENA: &str = "Common/Data/characters/Lena.ini";
    const ROUNDS: usize = 40;
    // What the user says, and three sentences for each.
    let said = |round: usize| format!("C'est la question {round}.");
    let sentences: Vec<String> = (0..ROUNDS)
        .flat_map(|round| {
            [
                format!("Voici ma réponse {round}, et je vous écoute."),
                format!("Pour la question {round}, dites-moi ce que vous en pensez vous-même, sans vous presser."),
                format!("Alors, {round} ?"),
            ]
        })
        .collect();
    let answers = sentences
        .chunks(3)
        .map(|three| format!("START:{}\nSTOP\n", three.join("\n")));
    let answers = answers.collect::<Vec<_>>().join("--\n");
    let answers = Answers::new("everything", &answers, &[]);
    let lena = Character::load(&repo().join("bin"), LENA.as_ref()).unwrap();
    let mut voice = MadeUp::default();
    // How each of these sounds.
    let mut sound = |intentions| {
        let mut alone = MadeUp::default();
        plan(
            intentions,
            &lena,
            VOICE,
            &mut alone,
            &mut RandomDraw::new(0),
        )
        .unwrap();
        let (key, said) = alone.said.pop_first().unwrap();
        let wav = said.1.wav.clone();
        voice.said.insert(key, said);
        wav
    };
    let expected: Vec<Vec<u8>> = sentences
        .iter()
        .enumerate()
        .map(|(n, text)| match n % 3 {
            0 => sound(first_sentence(text)),
            _ => sound(sentence(text)),
        })
        .collect();
    for kind in ["continuer", "assessment"] {
        let words = "bin/Examples/DemoFR/backchannel/verbal_backchannel";
        for file in std::fs::read_dir(repo().join(words).join(kind)).unwrap() {
            let word = std::fs::read(file.unwrap().path()).unwrap();
            sound(parse(&as_sent(&word)).unwrap());
        }
    }
    voice.write(&answers.0).unwrap();
    let heard: Vec<String> = (0..ROUNDS)
        .map(|round| format!("Speech Final: {}\n", said(round)))
        .collect();
    std::fs::write(answers.0.join("DeepGram.txt"), heard.join("--\n")).unwrap();

    let mut openface = PubSocket::new();
    let from = openface.bind("tcp://127.0.0.1:0").await.unwrap();
    let from = from.to_string().replace("tcp://", "");
    let features = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let to = features.local_addr().unwrap().to_string();
    let core = answers
        .start(&[
            "--character",
            LENA,
            "--modiff-vq=0",
            &format!("--openface={from}"),
            "--pass-on",
            &to,
            "--turn-manager=0,0",
            "--counsellor=0",
            "--deepgram=0",
            "--listen-automatically",
            "--microsaccades",
        ])
        .await;
    // Before anything happens.
    let topics = Topics::default();
    let all = [&topics.feedback, &topics.bap, &topics.fap, &topics.audio].map(String::clone);
    let mut client = BusClient::connect(&core.address, topics.clone(), &all)
        .await
        .unwrap();
    let began = Instant::now();
    let connect = |way: &str| TcpStream::connect(("127.0.0.1", core.port(way)));

    // The model gets a line for each picture, and sends one.
    let mut model = connect("MODIFF_VQ").await.unwrap();
    let pictures = tokio::spawn(async move {
        let lines = repo().join("rust/crates/greta-core/tests/fixtures/ways/modiff.lines");
        let lines = std::fs::read_to_string(lines).unwrap();
        let mut every = tokio::time::interval(Duration::from_millis(40));
        for (number, line) in lines.lines().cycle().enumerate() {
            every.tick().await;
            if number % 25 == 0 {
                let header = "HEADER:timestamp,AU01_r".to_string();
                openface.send(header.into()).await.unwrap();
            }
            let picture = format!("DATA:{number},2.5");
            openface.send(picture.into()).await.unwrap();
            model
                .write_all(format!("{line}\n").as_bytes())
                .await
                .unwrap();
        }
    });
    let passed_on = tokio::spawn(async move {
        let (features, _) = features.accept().await.unwrap();
        let mut features = BufReader::new(features).lines();
        let mut last = None;
        let mut count = 0;
        while let Ok(Some(line)) = features.next_line().await {
            let number: f64 = line.split(',').next().unwrap().parse().unwrap();
            assert!(
                last.is_none_or(|last| number == last + 1.0),
                "{number} after {last:?}"
            );
            (last, count) = (Some(number), count + 1);
            if began.elapsed() > LASTS {
                break;
            }
        }
        count
    });
    let speaks = connect("turn manager, second port").await.unwrap();
    let mut manager = BufReader::new(connect("turn manager").await.unwrap()).lines();
    let words = tokio::spawn(async move {
        let _speaks = speaks;
        let words = [
            "shortNod",
            "continuerBC",
            "nothing",
            "longNod",
            "assessmentBC",
            "longNodTwice",
        ];
        let mut answered = Vec::new();
        assert_eq!(manager.next_line().await.unwrap().as_deref(), Some("ok"));
        for word in words.into_iter().cycle() {
            let line = format!("{word}\r\n");
            manager.get_mut().write_all(line.as_bytes()).await.unwrap();
            let answer = timeout(Duration::from_secs(1), manager.next_line()).await;
            assert_eq!(answer.expect(word).unwrap().as_deref(), Some("ok"));
            answered.push(word);
            tokio::time::sleep(Duration::from_millis(1700)).await;
            // What the last one does must come before the end.
            if began.elapsed() + Duration::from_secs(1) > LASTS {
                break;
            }
        }
        // The connection stays.
        (answered, manager, _speaks)
    });
    let Core {
        mut child,
        mut output,
        ..
    } = core;
    let mut error = BufReader::new(child.stderr.take().unwrap()).lines();
    let output = tokio::spawn(async move {
        let mut said = Vec::new();
        while let Ok(Some(line)) = output.next_line().await {
            said.push(line);
        }
        said
    });
    let error = tokio::spawn(async move {
        let mut said = Vec::new();
        while let Ok(Some(line)) = error.next_line().await {
            said.push(line);
        }
        said
    });
    let pid = child.id().unwrap();
    let memory = tokio::spawn(async move {
        tokio::time::sleep(Duration::from_secs(10)).await;
        let early = memory_kb(pid).await;
        tokio::time::sleep_until((began + LASTS).into()).await;
        (early, memory_kb(pid).await)
    });

    let (mut body, mut face, mut sounds, mut told) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    while began.elapsed() < LASTS {
        let message = timeout(PATIENCE, client.next()).await.expect("nothing");
        let at = began.elapsed().as_secs_f64();
        match message.expect("closed").unwrap() {
            BusMessage::Audio(audio) => sounds.push(audio),
            BusMessage::Feedback(f) => told.push((f.request_id, f.kind)),
            BusMessage::Bap { request_id, frames } => {
                body.extend(
                    frames
                        .iter()
                        .map(|frame| (at, frame.number, request_id.clone())),
                );
            }
            BusMessage::Fap { request_id, frames } => {
                face.extend(
                    frames
                        .iter()
                        .map(|frame| (at, frame.number, request_id.clone())),
                );
            }
            other => panic!("{other:?}"),
        }
    }
    let (early, late) = memory.await.unwrap();
    let (answered, ..) = words.await.unwrap();
    let passed_on = passed_on.await.unwrap();
    pictures.abort();
    child.start_kill().unwrap();
    let (output, error) = (output.await.unwrap(), error.await.unwrap());

    // A body that starts half-way between two frames may lose one, as in Java (a known bug of Java's).
    let starts = output.iter().filter_map(|line| {
        let (id, rest) = line.strip_prefix("request ")?.split_once(": start ")?;
        let start: f64 = rest.split(',').next()?.parse().ok()?;
        Some((id, (start * 1000.0).round() as i64 % 40 == 20))
    });
    let half_way: HashMap<&str, bool> = starts.collect();
    for (name, frames) in [("face", &face), ("body", &body)] {
        let delay = |(at, number, _): &(f64, i32, String)| at - f64::from(*number) * 0.04;
        let mut delays: Vec<f64> = frames.iter().map(delay).collect();
        delays.sort_by(f64::total_cmp);
        let (median, most) = (delays[delays.len() / 2], delays[delays.len() - 1]);
        println!(
            "{name}: {} frames, at most {:.1} ms late",
            frames.len(),
            (most - median) * 1000.0
        );
        for two in frames.windows(2) {
            let ((_, before, id), (_, number, next)) = (&two[0], &two[1]);
            assert!(
                before < number,
                "{name}: {number} of {next} after {before} of {id}"
            );
            // Her body rests between two requests; her face never does.
            if name == "face" || id == next {
                let lost = name == "body" && half_way[id.as_str()] && before + 1 != *number;
                assert_eq!(
                    before + 1 + i32::from(lost),
                    *number,
                    "{name}: {next} after {id}"
                );
            }
        }
    }
    println!(
        "{} words answered, {passed_on} lines of OpenFace passed on",
        answered.len()
    );
    println!("{early:?} KB after 10 s, {late:?} KB after a minute");

    // One answer after the other, each sentence after the one before.
    sounds.retain(|sound: &Audio| sound.request_id.starts_with("fml-mistral-midSentence-"));
    println!("{} sentences", sounds.len());
    assert!(sounds.len() >= 20);
    for (number, (sound, expected)) in sounds.iter().zip(&expected).enumerate() {
        assert!(
            sound.pcm == *expected,
            "{} is not {:?}",
            sound.request_id,
            sentences[number]
        );
    }
    for two in sounds.windows(2) {
        let end = two[0].start_s + two[0].duration_s();
        assert!(
            two[1].start_s > end - 0.001,
            "{} s, before {end} s",
            two[1].start_s
        );
    }
    let asked = output
        .iter()
        .filter(|line| line.contains("counsellor: asked \"C'est la question "));
    let asked: Vec<bool> = (0..)
        .zip(asked)
        .map(|(round, line)| line.ends_with(&format!("{:?}", said(round))))
        .collect();
    assert!(
        asked.len() * 3 >= sounds.len() && asked.iter().all(|right| *right),
        "{output:#?}"
    );
    // One that an answer replaces in the same millisecond is told `dead`, and never starts.
    let begun: Vec<&str> = told
        .iter()
        .filter(|(_, kind)| matches!(kind, FeedbackKind::Start | FeedbackKind::Dead))
        .filter_map(|(id, _)| id.rsplit_once('-').map(|(name, _)| name))
        .filter(|name| !name.starts_with("fml-"))
        .collect();
    let does: Vec<&str> = answered
        .iter()
        .filter_map(|word| match *word {
            "shortNod" => Some("woz-nod-short"),
            "longNod" => Some("woz-nod-long"),
            "longNodTwice" => Some("woz-nod-long-twice"),
            "continuerBC" => Some("continuer-"),
            "assessmentBC" => Some("assessment-"),
            _ => None,
        })
        .collect();
    assert_eq!(begun.len(), does.len(), "{begun:?}");
    for (begun, does) in begun.iter().zip(&does) {
        assert!(begun.starts_with(does), "{begun}, not {does}");
    }
    assert!(passed_on > 1400);
    // Neither has Java's library that face.
    let known = |line: &&String| {
        line.starts_with("fake_script: ")
            || line.starts_with("greta-core: draws seeded with ")
            || line.ends_with("not in the face library: faceexp=frown")
    };
    let wrong: Vec<_> = error.iter().filter(|line| !known(line)).collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
    if let (Some(early), Some(late)) = (early, late) {
        assert!(
            late * 10 <= early * 11,
            "{late} KB, but {early} KB after 10 s"
        );
    }
}

/// How much memory a program holds, where `ps` tells it.
async fn memory_kb(pid: u32) -> Option<u64> {
    let ps = Command::new("ps")
        .args(["-o", "rss=", "-p", &pid.to_string()])
        .output()
        .await;
    String::from_utf8(ps.ok()?.stdout).ok()?.trim().parse().ok()
}

#[tokio::test]
async fn a_taken_port_of_a_way_in_is_told() {
    let core = start_with(&[RECORDED], &["--modiff-vq=0"]).await;
    let port = core.port("MODIFF_VQ");
    let mut second = program(&[RECORDED]);
    second.args(["--port", "0", &format!("--modiff-vq={port}")]);
    let (code, error) = ended(second).await;
    assert_eq!(code, Some(1), "{error}");
    let taken = format!("MODIFF_VQ: port {port} is taken");
    assert!(error.contains(&taken), "{error}");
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

/// The pretend engine, asked for by its files; then what it said, without it.
#[cfg(feature = "cereproc")]
#[tokio::test]
async fn it_speaks_with_cereproc_at_the_rate_of_the_voice() {
    let pretend = common::cereproc::Pretend::new("program", "fr-FR", "Suzanne");
    let text = |path: &std::path::Path| path.to_str().unwrap().to_string();
    let store = text(&pretend.folder.join("recorded"));
    let sdk = text(pretend.library.parent().unwrap());
    let (voice, licence) = (text(&pretend.files.voice), text(&pretend.files.licence));
    let mut environment = vec![
        ("GRETA_TTS", "cereproc"),
        ("CEREPROC_SDK_DIR", &sdk),
        ("CEREPROC_VOICE", &voice),
        ("CEREPROC_LICENSE", &licence),
        ("GRETA_TTS_RECORD", &store),
    ];
    let core = start(&environment).await;
    assert!(
        core.voice.contains("cerevoice_Suzanne_48k_standard"),
        "{}",
        core.voice
    );
    let answer = play(&core.address).await;
    let sound = |answer: &[BusMessage]| {
        let mut sounds = answer.iter().filter_map(|message| match message {
            BusMessage::Audio(audio) => Some(audio.clone()),
            _ => None,
        });
        let sound = sounds.next().unwrap();
        assert!(sounds.next().is_none());
        (sound.format, sound.pcm)
    };
    let (format, pcm) = sound(&answer);
    assert_eq!(
        (format.sample_rate, format.frame_rate),
        (48_000.0, 48_000.0)
    );
    // The first samples of the pretend engine.
    assert_eq!(
        pcm[..4],
        [(-10_005i16).to_le_bytes(), (-2_086i16).to_le_bytes()].concat()
    );

    environment.truncate(1);
    environment.push(("GRETA_TTS_REPLAY", &store));
    let core = start(&environment).await;
    assert_eq!(sound(&play(&core.address).await), (format, pcm));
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

    /// Also when it waits for something else, and does not see that the connection has ended.
    #[tokio::test]
    async fn a_script_ends_with_the_core() {
        let answers = Answers::new("ends", "busy\n", &[]);
        let mut core = answers.start(&["--counsellor=0"]).await;
        let mut error = BufReader::new(core.child.stderr.take().unwrap()).lines();
        let topics = Topics::default();
        let mut client = BusClient::connect(&core.address, topics.clone(), &[])
            .await
            .unwrap();
        let start = conversation_request(&topics, "start");
        client.send(start).await.unwrap();
        let script = async {
            let mut number = String::new();
            while let Some(line) = error.next_line().await.unwrap() {
                let line = line.strip_prefix("fake_script: MICounselorIncrementalDA ");
                match line.and_then(|line| line.split_once(' ')) {
                    Some(("is", script)) => number = script.to_string(),
                    Some(("got", _)) => return number,
                    _ => {}
                }
            }
            panic!("no script");
        };
        let script = timeout(PATIENCE, script).await.expect("no script");
        assert!(signal("-0", &script).await);
        assert!(signal("-TERM", &core.child.id().unwrap().to_string()).await);
        let status = timeout(PATIENCE, core.child.wait())
            .await
            .expect("it goes on");
        assert_eq!(status.unwrap().code(), Some(0));
        assert!(!signal("-0", &script).await, "the script lives");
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

/// Three sentences are planned; while she says the first, a director takes the other two back and has her say another.
#[tokio::test]
async fn a_director_changes_what_comes_next() {
    use FeedbackKind::{End, Ready, Revoked, Start};
    let core = start(&[("GRETA_TTS_REPLAY", "tests/tts")]).await;
    let topics = Topics::default();
    let all = [&topics.feedback, &topics.audio].map(String::clone);
    let client = BusClient::connect(&core.address, topics.clone(), &all).await;
    let mut client = client.unwrap();
    let id = |name: &str| RequestId::new(name).unwrap();
    let propose = |name: &str, says: &str| propose_request(&topics, &id(name), &fml(says)).unwrap();
    let first = [
        ("u1", "02-phrase-neutre"),
        ("u2", "01-salutation"),
        ("u3", "04-geste-battement"),
    ];
    for (name, says) in first {
        client.send(propose(name, says)).await.unwrap();
        client.send(play_request(&topics, &id(name))).await.unwrap();
    }
    let (mut told, mut sounds) = (Vec::new(), Vec::new());
    while told.last() != Some(&("u4".to_string(), End)) {
        let message = timeout(PATIENCE, client.next()).await.expect("no end");
        match message.expect("closed").unwrap() {
            BusMessage::Audio(audio) => sounds.push(audio),
            BusMessage::Feedback(it) => {
                told.push((it.request_id.clone(), it.kind.clone()));
                // The other two are ready by now, or are not made at all.
                if (it.request_id.as_str(), it.kind) == ("u1", Start) {
                    client
                        .send(revoke_request(&topics, &id("u2")))
                        .await
                        .unwrap();
                    client
                        .send(revoke_request(&topics, &id("u3")))
                        .await
                        .unwrap();
                    client.send(propose("u4", "06-emotion-joie")).await.unwrap();
                    client.send(play_request(&topics, &id("u4"))).await.unwrap();
                }
            }
            other => panic!("{other:?}"),
        }
    }
    let of = |name: &str| {
        let kinds = told.iter().filter(|(id, _)| id == name);
        kinds.map(|(_, kind)| kind.clone()).collect::<Vec<_>>()
    };
    assert_eq!(of("u1"), [Ready, Start, End]);
    assert_eq!(of("u4"), [Ready, Start, End]);
    for name in ["u2", "u3"] {
        let told = of(name);
        assert!(
            told == [Ready, Revoked] || told == [Revoked],
            "{name}: {told:?}"
        );
    }
    let heard: Vec<&str> = sounds.iter().map(|it| it.request_id.as_str()).collect();
    assert_eq!(heard, ["u1", "u4"]);
    let silence = sounds[1].start_s - (sounds[0].start_s + sounds[0].duration_s());
    assert!((0.0..1.0).contains(&silence), "{silence} s between them");
}
