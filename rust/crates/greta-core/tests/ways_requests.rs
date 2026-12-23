//! The requests that the core makes itself, next to what Greta's own classes made of the same documents
//! (`tests/fixtures/ways/`).

mod common;

use std::cell::Cell;
use std::sync::Arc;

use common::body::{Request, read, session_with};
use common::{VOICE, camille, files, repo};
use greta_bus::frames::ParamFrame;
use greta_bus::messages::{BusMessage, Topics, decode};
use greta_bus::requests::Outgoing;
use greta_core::draw::ReplayDraw;
use greta_core::fml::{Body, Document, parse, parse_with_bml};
use greta_core::mode::Mode;
use greta_core::prepare::Preparer;
use greta_core::service::Service;
use greta_tts::protocol::Event;
use greta_tts::worker::{Synthesis, Synthesizer};

fn document(file: &str) -> Document {
    let bytes = std::fs::read(repo().join("bin").join(file)).unwrap();
    parse_with_bml(&files::as_sent(&bytes)).unwrap_or_else(|e| panic!("{file}: {e}"))
}

/// What the voice of the fixtures says: everything between two markers takes a second, and the sound is silence.
struct SecondsLong;

impl Synthesizer for SecondsLong {
    fn synthesize(&mut self, ssml: &str, _: &str) -> Result<Synthesis, String> {
        let (mut end, mut events) = (0, Vec::new());
        for piece in ssml.split('<') {
            let (tag, text) = piece.split_once('>').unwrap_or((piece, ""));
            if tag.starts_with("bookmark") {
                events.push(Event::Bookmark {
                    name: tag.into(),
                    offset_ms: f64::from(end) * 1000.0,
                });
            }
            end += i32::from(!text.trim().is_empty());
        }
        let wav = vec![0; end as usize * 32_000];
        Ok(Synthesis { wav, events })
    }
}

/// A service whose clock the test moves.
struct Core {
    service: Service,
    preparer: Preparer,
    now: Cell<f64>,
    /// The body frames given out, each with its request.
    frames: Vec<(String, ParamFrame)>,
    /// The sounds, each with its start.
    sounds: Vec<(String, f64)>,
}

impl Core {
    fn new() -> Core {
        let character = Arc::new(camille());
        // The only shape that the wave has.
        let draw = ReplayDraw::new(&[("i1_0", "iconic=HandWave_Ges_R")]);
        Core {
            service: Service::new(Topics::shadow(), &character, 0.0).unwrap(),
            preparer: Preparer::new(character, VOICE, Box::new(SecondsLong), Box::new(draw)),
            now: Cell::new(0.0),
            frames: Vec::new(),
            sounds: Vec::new(),
        }
    }

    fn keep(&mut self, published: Vec<Outgoing>) {
        for out in published {
            match decode(&Topics::shadow(), &out.destination, &out.headers, &out.body).unwrap() {
                BusMessage::Bap { request_id, frames } => {
                    let frames = frames.into_iter();
                    self.frames
                        .extend(frames.map(|frame| (request_id.clone(), frame)));
                }
                BusMessage::Audio(audio) => self.sounds.push((audio.request_id, audio.start_s)),
                _ => {}
            }
        }
    }

    /// Moves the clock from message to message until `now`.
    fn play_until(&mut self, now: f64) {
        while let Some(due) = self.service.next_due().filter(|due| due + 0.001 <= now) {
            let published = self.service.poll(due + 0.001);
            self.keep(published);
        }
        self.now.set(now);
    }

    fn act(&mut self, act: impl FnOnce(&mut Service, &dyn Fn() -> f64) -> Vec<Outgoing>) {
        let now = &self.now;
        let published = act(&mut self.service, &|| now.get());
        self.keep(published);
    }

    fn prepare(&mut self) {
        let intentions = self.service.next_job().unwrap();
        let signals = self.preparer.prepare(intentions);
        self.act(|service, clock| service.prepared(signals, clock));
    }

    /// The frames given out for the `nth` request, all of them being the core's own.
    fn frames_of(&self, nth: usize) -> Vec<&ParamFrame> {
        let id = format!("-{nth}");
        let own = self.frames.iter().filter(|(own, _)| own.ends_with(&id));
        own.map(|(_, frame)| frame).collect()
    }
}

fn session(name: &str) -> Vec<Request> {
    session_with(&format!("ways/{name}"), |_| String::new())
}

fn numbers<'a>(frames: impl IntoIterator<Item = &'a ParamFrame>) -> Vec<i32> {
    frames.into_iter().map(|frame| frame.number).collect()
}

fn same(ours: Option<i32>, java: Option<i32>) -> bool {
    match (ours, java) {
        (Some(ours), Some(java)) => (ours - java).abs() <= 1,
        (ours, java) => ours == java,
    }
}

/// The channels of the arms and legs, which HALT holds.
fn is_limb(channel: usize) -> bool {
    (4..=47).contains(&channel) || (123..=180).contains(&channel)
}

/// Of the 15 documents of the turn manager, the heads and speeches that Java's planner handed on; but Java has each
/// speech twice (known bug 1 of `fml-with-bml.md`).
#[test]
fn the_documents_hold_what_java_read() {
    let recorded = read("ways/documents.tsv");
    let mut files: Vec<&str> = Vec::new();
    for line in recorded.lines() {
        let file = line.split('\t').next().unwrap();
        if files.last() != Some(&file) {
            files.push(file);
        }
    }
    assert_eq!(files.len(), 15);
    for file in files {
        let Document { intentions, heads } = document(file);
        let mut ours = Vec::new();
        for head in &heads {
            let (id, lexeme) = (&head.id, &head.lexeme);
            let (start, end) = (head.start_value(), head.end_value());
            ours.push(format!("{file}\thead\t{id}\t{lexeme}\t{start:?}\t{end:?}"));
        }
        let speeches = intentions
            .iter()
            .filter(|i| matches!(i.body, Body::Speech(_)));
        for speech in speeches {
            let line = format!("{file}\tspeech\t{}", speech.id);
            ours.extend([line.clone(), line]);
        }
        let java: Vec<&str> = recorded
            .lines()
            .filter(|line| line.split('\t').next() == Some(file))
            .collect();
        assert_eq!(ours, java);
    }
}

#[test]
fn the_nods_are_javas() {
    let mut core = Core::new();
    let requests = session("nods");
    for request in &requests {
        core.play_until(request.clock);
        let heads = document(&format!("Examples/DemoEN/backchannel/{}.xml", request.name)).heads;
        core.act(|service, clock| service.play_now(&request.name, &heads, clock));
    }
    core.play_until(200.0);
    for (nth, request) in requests.iter().enumerate() {
        let ours = core.frames_of(nth);
        let at = format!("{nth}, {}", request.name);
        assert_eq!(
            numbers(ours.iter().copied()),
            numbers(&request.frames),
            "{at}"
        );
        for (ours, java) in ours.iter().zip(&request.frames) {
            for channel in 1..=295 {
                let (mine, theirs) = (ours.value(channel), java.value(channel));
                assert!(
                    same(mine, theirs),
                    "{at}, frame {}, channel {channel}: {mine:?}, Java {theirs:?}",
                    java.number
                );
            }
        }
    }
}

/// She waves and speaks, is silenced, and says the next sentence. As in Java, but for what the port does better on
/// purpose (`cancel-and-composition.md`): what a fade still moves goes on under the next request, where Java leaves it
/// as it is.
#[test]
fn a_turn_shift_is_javas() {
    let mut core = Core::new();
    let requests = session("turnshift");
    let wave = parse(&read("ways/wave.xml")).unwrap();
    let [first, silence, next] = requests.as_slice() else {
        panic!("{} requests", requests.len());
    };
    core.play_until(first.clock);
    core.service.submit("wave", Mode::Blend, wave.clone());
    core.prepare();
    core.play_until(silence.clock);
    core.act(|service, clock| service.silence("silence", clock));
    core.play_until(next.clock);
    core.service.submit("wave", Mode::Append, wave);
    core.prepare();
    core.play_until(200.0);

    let starts: Vec<f64> = core.sounds.iter().map(|sound| sound.1).collect();
    assert_eq!(starts, [first.start, next.start]);
    let silenced = silence.frames[0].number;
    for (nth, request) in requests.iter().enumerate() {
        let ours = core.frames_of(nth);
        assert_eq!(
            numbers(ours.iter().copied()),
            numbers(&request.frames),
            "{nth}"
        );
        for (i, (ours, java)) in ours.iter().zip(&request.frames).enumerate() {
            for channel in 1..=295 {
                let (mine, theirs) = (ours.value(channel), java.value(channel));
                if same(mine, theirs) {
                    continue;
                }
                let at = format!("{nth}, frame {}, channel {channel}", java.number);
                let at = format!("{at}: {mine:?}, Java {theirs:?}");
                assert_eq!(theirs, None, "{at}");
                match nth {
                    // The spine goes back to 0.
                    1 => assert!(i < 10 && !is_limb(channel), "{at}"),
                    // The arms are still held.
                    2 => assert!(ours.number < silenced + 70 && is_limb(channel), "{at}"),
                    _ => panic!("{at}"),
                }
            }
        }
    }
}
