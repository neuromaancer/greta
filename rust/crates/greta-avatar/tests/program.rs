//! The bridge as a program, between a broker and windows.

mod common;

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::time::{Duration, Instant};

use bytes::Bytes;
use common::bones::figure;
use common::{checkout, repo};
use greta_avatar::bridge::Bridge;
use greta_avatar::server::{listen, serve};
use greta_avatar::wire::{Half, Message, read};
use greta_bus::broker::{Broker, Listen};
use greta_bus::client::BusClient;
use greta_bus::frames::ParamFrame;
use greta_bus::messages::{
    Audio, AudioFormat, BusMessage, FeedbackKind, Topics, encode_audio, encode_bap,
};
use greta_bus::requests::{RequestId, fml_request};
use greta_core::character::Character;
use greta_core::draw::RandomDraw;
use greta_core::options::Asked;
use greta_core::prepare::Preparer;
use greta_core::service::{Service, run};
use greta_core::speech::DEFAULT_VOICE;
use greta_core::ways::Ways;
use greta_tts::worker::Replay;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, BufReader, Lines};
use tokio::net::TcpStream;
use tokio::process::{Child, ChildStdout, Command};
use tokio::time::timeout;

const LONG: Duration = Duration::from_secs(60);

/// A checkout in which Camille is converted; what is in her file is for the window alone.
fn converted(folder: &str) -> PathBuf {
    let repo = checkout(folder, &["camille/body.skeleton"]);
    let characters = repo.join("renderer/characters");
    std::fs::create_dir_all(&characters).unwrap();
    std::fs::write(characters.join("camille.glb"), "for the window").unwrap();
    repo
}

fn program(repo: &Path, args: &[&str]) -> Command {
    let mut program = Command::new(env!("CARGO_BIN_EXE_greta-avatar"));
    program
        .args(args)
        .arg("--greta")
        .arg(repo)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    program
}

/// The program while it runs.
struct Avatar {
    _child: Child,
    output: Lines<BufReader<ChildStdout>>,
    address: String,
}

impl Avatar {
    /// For the core on this port.
    async fn start(folder: &str, core: u16) -> Avatar {
        let port = core.to_string();
        let mut program = program(&converted(folder), &["--port", &port, "--listen", "0"]);
        let mut child = program.stderr(Stdio::inherit()).spawn().unwrap();
        let output = BufReader::new(child.stdout.take().unwrap()).lines();
        let mut avatar = Avatar {
            _child: child,
            output,
            address: String::new(),
        };
        let ready = avatar.says("greta-avatar ready on ").await;
        avatar.address = ready.split_once(": ").unwrap().0.into();
        avatar
    }

    /// Reads on until a line begins like this; the rest of it.
    async fn says(&mut self, start: &str) -> String {
        let said = async {
            while let Some(line) = self.output.next_line().await.unwrap() {
                if let Some(rest) = line.strip_prefix(start) {
                    return rest.to_string();
                }
            }
            panic!("it ended without {start:?}");
        };
        let said = timeout(LONG, said).await;
        said.unwrap_or_else(|_| panic!("it never said {start:?}"))
    }

    async fn hears_the_core(&mut self) {
        self.says("greta-avatar: the core is there").await;
    }

    async fn window(&self) -> Window {
        Window(TcpStream::connect(&self.address).await.unwrap())
    }
}

struct Window(TcpStream);

impl Window {
    async fn next(&mut self) -> Message {
        let message = timeout(LONG, read(&mut self.0)).await.expect("no message");
        message.unwrap().expect("closed")
    }

    /// The numbers of the two poses that come after a hello.
    async fn greeted(&mut self) -> [i32; 2] {
        let hello = self.next().await;
        assert!(matches!(hello, Message::Hello { .. }), "{hello:?}");
        let (body, face) = (pose(&self.next().await), pose(&self.next().await));
        assert_eq!([body.0, face.0], [Half::Body, Half::Face]);
        [body.1, face.1]
    }
}

fn pose(message: &Message) -> (Half, i32) {
    match message {
        Message::Pose { half, frame, .. } => (*half, *frame),
        other => panic!("{other:?}"),
    }
}

fn broker(port: u16) -> Broker {
    Broker::start(Listen::ThisMachine, port).unwrap()
}

/// What stands in for the core, where a test needs no real one.
struct Teller {
    bus: BusClient,
    topics: Topics,
}

impl Teller {
    async fn new(broker: &Broker) -> Teller {
        let topics = Topics::default();
        let bus = BusClient::connect(&broker.address(), topics.clone(), &[])
            .await
            .unwrap();
        Teller { bus, topics }
    }

    async fn body(&mut self, number: i32) {
        let values = vec![Some(number); 295];
        let frame = ParamFrame { number, values };
        let out = encode_bap(&self.topics, "one_1", &frame, 0, 0);
        self.bus.send(out).await.unwrap();
    }

    async fn sound(&mut self, request: &str, pcm: Vec<u8>) {
        let audio = Audio {
            request_id: request.into(),
            start_s: 1.0,
            format: AudioFormat {
                encoding: "PCM_SIGNED".into(),
                sample_rate: 16_000.0,
                sample_size_bits: 16,
                channels: 1,
                frame_size: 2,
                frame_rate: 16_000.0,
                big_endian: false,
            },
            pcm,
        };
        let out = encode_audio(&self.topics, &audio, 1);
        self.bus.send(out).await.unwrap();
    }
}

/// A document of `tests/fml/` as greta-core plays it: all that is on the topics is in the window, in that order.
async fn everything_arrives(name: &str) {
    let broker = broker(0);
    let mut avatar = Avatar::start(name, broker.port()).await;
    avatar.hears_the_core().await;
    let mut window = avatar.window().await;
    window.greeted().await;

    let topics = Topics::default();
    let connect = async |topics: &[&String]| {
        let names: Vec<String> = topics.iter().map(|name| name.to_string()).collect();
        BusClient::connect(&broker.address(), Topics::default(), &names)
            .await
            .unwrap()
    };
    let mut bus = connect(&[&topics.fml, &topics.cancel, &topics.conversation]).await;
    let mut listener = connect(&[&topics.fap, &topics.bap, &topics.audio, &topics.feedback]).await;
    let bin = repo().join("bin");
    let ini = "Common/Data/characters/Camille_deterministic.ini";
    let character = Arc::new(Character::load(&bin, ini.as_ref()).unwrap());
    let draw = RandomDraw::new(1);
    let mut ways = Ways::open(&Asked::default(), &bin, character.language, &draw)
        .await
        .unwrap();
    let begun = Instant::now();
    let clock = move || begun.elapsed().as_millis() as f64 / 1000.0;
    let mut service = Service::new(topics.clone(), &character, clock()).unwrap();
    let store = repo().join("tests/tts");
    let voice = Box::new(Replay { store });
    let preparer = Preparer::new(character, DEFAULT_VOICE, voice, Box::new(draw));

    let fml = std::fs::read(repo().join(format!("tests/fml/{name}.xml"))).unwrap();
    let fml = String::from_utf8(fml).unwrap();
    let request = fml_request(&topics, &RequestId::new("r1").unwrap(), &fml).unwrap();
    listener.send(request).await.unwrap();
    let watch = async {
        let (mut poses, mut sounds) = (0, 0);
        loop {
            let said = timeout(LONG, listener.next()).await.expect("no end");
            let (half, frames) = match said.expect("closed").unwrap() {
                BusMessage::Bap { frames, .. } => (Half::Body, frames),
                BusMessage::Fap { frames, .. } => (Half::Face, frames),
                BusMessage::Audio(audio) => {
                    let sound = Message::Sound {
                        request: "r1".into(),
                        start: audio.start_s,
                        rate: 16_000,
                        channels: 1,
                        pcm: Bytes::from(audio.pcm),
                    };
                    assert_eq!(window.next().await, sound);
                    sounds += 1;
                    continue;
                }
                BusMessage::Feedback(told) if told.kind == FeedbackKind::Start => continue,
                BusMessage::Feedback(told) => {
                    assert_eq!(told.kind, FeedbackKind::End);
                    return (poses, sounds);
                }
                other => panic!("{other:?}"),
            };
            for frame in frames {
                assert_eq!(pose(&window.next().await), (half, frame.number));
                poses += 1;
            }
        }
    };
    let (poses, sounds) = tokio::select! {
        ended = run(&mut bus, &mut service, &mut ways, preparer, &clock) => panic!("{ended:?}"),
        seen = watch => seen,
    };
    assert!(poses > 80 && sounds == 1, "{poses} poses, {sounds} sounds");
}

#[tokio::test]
async fn every_frame_and_the_whole_sound_arrive_01() {
    everything_arrives("01-salutation").await;
}

#[tokio::test]
async fn every_frame_and_the_whole_sound_arrive_05() {
    everything_arrives("05-geste-iconique").await;
}

#[tokio::test]
async fn every_frame_and_the_whole_sound_arrive_06() {
    everything_arrives("06-emotion-joie").await;
}

#[tokio::test]
async fn it_waits_for_the_core_and_for_the_window() {
    let port = broker(0).port();
    let mut avatar = Avatar::start("waits", port).await;
    avatar.says("greta-avatar: no core on ").await;
    let mut early = avatar.window().await;
    assert_eq!(early.greeted().await, [-1, -1]);

    let first = broker(port);
    avatar.hears_the_core().await;
    assert_eq!(early.greeted().await, [-1, -1]);
    Teller::new(&first).await.body(900).await;
    assert_eq!(pose(&early.next().await), (Half::Body, 900));
    let mut late = avatar.window().await;
    assert_eq!(late.greeted().await, [900, -1]);

    drop(first);
    avatar.says("greta-avatar: no core on ").await;
    let mut alone = avatar.window().await;
    assert_eq!(alone.greeted().await, [900, -1], "she stands still");
    let second = broker(port);
    avatar.hears_the_core().await;
    let mut teller = Teller::new(&second).await;
    teller.body(2).await;
    for window in [&mut early, &mut late, &mut alone] {
        assert_eq!(window.greeted().await, [-1, -1]);
        assert_eq!(pose(&window.next().await), (Half::Body, 2));
    }
}

#[tokio::test]
async fn two_windows_see_the_same() {
    let broker = broker(0);
    let mut avatar = Avatar::start("two windows", broker.port()).await;
    avatar.hears_the_core().await;
    let (mut one, mut other) = (avatar.window().await, avatar.window().await);
    one.greeted().await;
    other.greeted().await;
    let mut teller = Teller::new(&broker).await;
    teller.sound("one", vec![7; 100]).await;
    for number in 0..10 {
        teller.body(number).await;
    }
    for _ in 0..11 {
        assert_eq!(one.next().await, other.next().await);
    }
    // The first leaves; the second does not notice.
    drop(one);
    for number in 10..20 {
        teller.body(number).await;
        assert_eq!(pose(&other.next().await), (Half::Body, number));
    }
}

/// More than the system keeps for a connection by itself.
const SOUNDS: usize = 24;
const SOUND: usize = 1 << 20;

#[tokio::test]
async fn a_window_that_reads_nothing_holds_up_nobody() {
    let broker = broker(0);
    let mut avatar = Avatar::start("reads nothing", broker.port()).await;
    avatar.hears_the_core().await;
    let (mut stuck, mut reads) = (avatar.window().await, avatar.window().await);
    stuck.greeted().await;
    reads.greeted().await;
    let mut teller = Teller::new(&broker).await;
    let is_sound = |message: &Message, number: usize| {
        let Message::Sound { request, pcm, .. } = message else {
            panic!("{:?}", pose(message));
        };
        assert_eq!((request, pcm.len()), (&number.to_string(), SOUND));
    };
    for number in 0..SOUNDS {
        let sound = vec![number as u8; SOUND];
        teller.sound(&number.to_string(), sound).await;
        is_sound(&reads.next().await, number);
    }
    for number in 0..100 {
        teller.body(number).await;
        assert_eq!(pose(&reads.next().await), (Half::Body, number));
    }
    for number in 0..SOUNDS {
        is_sound(&stuck.next().await, number);
    }
    for number in 75..100 {
        assert_eq!(pose(&stuck.next().await), (Half::Body, number));
    }
}

#[tokio::test]
async fn a_window_that_stands_still_is_cut_off() {
    let port = broker(0).port();
    let windows = listen(0).await.unwrap();
    let address = windows.local_addr().unwrap();
    assert!(address.ip().is_loopback());
    let bridge = Bridge::new("lena", figure("lena"), Path::new("lena.glb"));
    let patience = Duration::from_millis(300);
    let test = async {
        let mut window = Window(TcpStream::connect(address).await.unwrap());
        window.greeted().await;
        let broker = broker(port);
        window.greeted().await;
        let mut teller = Teller::new(&broker).await;
        for number in 0..SOUNDS {
            teller.sound(&number.to_string(), vec![0; SOUND]).await;
        }
        tokio::time::sleep(10 * patience).await;
        let mut rest = Vec::new();
        // The end may come as an error, if the system throws away what waits.
        let end = timeout(LONG, window.0.read_to_end(&mut rest)).await;
        let _ = end.expect("it goes on");
        assert!(rest.len() < SOUNDS * SOUND, "{}", rest.len());
    };
    let core = format!("localhost:{port}");
    tokio::select! {
        never = serve(bridge, windows, core, patience) => match never {},
        () = test => {}
    }
}

/// Exit code and error output of a program that ends by itself.
async fn ended(mut program: Command) -> (Option<i32>, String) {
    let output = timeout(LONG, program.output()).await.expect("it goes on");
    let output = output.unwrap();
    let error = String::from_utf8_lossy(&output.stderr).into_owned();
    (output.status.code(), error)
}

#[tokio::test]
async fn a_taken_port_is_named() {
    let taken = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = taken.local_addr().unwrap().port().to_string();
    let program = program(&converted("taken port"), &["--listen", &port]);
    let (code, error) = ended(program).await;
    assert_eq!(code, Some(1), "{error}");
    assert!(error.contains(&format!("port {port} is taken")), "{error}");
}

#[tokio::test]
async fn without_the_glb_it_names_the_command() {
    let repo = checkout("not converted", &["camille/body.skeleton"]);
    let (code, error) = ended(program(&repo, &["--listen", "0"])).await;
    assert_eq!(code, Some(1), "{error}");
    assert!(error.contains("greta-avatar convert camille"), "{error}");
}
