//! The ways into a conversation beside the FML of the clients: what a user's face, voice and words make her do (step
//! 9, contract `modiff-vq-config.md`). Each is off unless it is asked for.

pub mod counsellor;
pub mod modiff;
pub mod net;
pub mod openface;
pub mod script;
pub mod turns;

use std::io::Write;
use std::path::Path;

use greta_bus::requests::Outgoing;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

use crate::character::Language;
use crate::draw::RandomDraw;
use crate::fml::{self, Intention};
use crate::mode::{Mode, Reaction};
use crate::options::{self, Asked, ModiffVq, TurnManager};
use crate::service::Service;
use crate::xml;
use counsellor::{Answer, Counsellor};
use modiff::Listening;
use net::{Port, Reach, Said};
use openface::Relay;
use script::{Did, Heard, Script};
use turns::{Turn, Turns};

/// Something that happened at a way in.
#[derive(Debug)]
pub enum Event {
    ModiffVq(Said),
    /// A word of the turn manager.
    Word(Said),
    /// Where it could hear whether she speaks. It says nothing there.
    Speaks(Said),
    Counsellor(Did),
}

/// The ways in that are open.
pub struct Ways {
    /// Kept, so that waiting for the next event never ends when nothing is open.
    tell: UnboundedSender<Event>,
    events: UnboundedReceiver<Event>,
    model: Option<Model>,
    turn_manager: Option<Manager>,
    counsellor: Option<Answers>,
    _openface: Option<Relay>,
}

/// MODIFF_VQ.
struct Model {
    port: Port,
    listening: Listening,
    /// Whether a line of this connection was skipped, which is told once.
    skipped: bool,
}

/// The turn manager.
struct Manager {
    /// The model does not start without it. As in Java, nothing is sent.
    speaks: Port,
    words: Port,
    turns: Turns,
}

/// The counsellor.
struct Answers {
    script: Script,
    counsellor: Counsellor,
    /// What comes after an answer: `start` and `end` of a request that says nothing.
    end: Vec<Intention>,
}

pub const MODIFF_VQ: &str = "MODIFF_VQ";
/// The port for its words.
pub const TURNS: &str = "turn manager";
/// The port where it could hear whether she speaks.
pub const SPEAKS: &str = "turn manager, second port";
pub const COUNSELLOR: &str = "counsellor";
/// The commands of a client.
const CONVERSATION: &str = "conversation";

impl Ways {
    /// Opens what is asked for. `bin` holds Greta's documents and scripts, `language` is the character's, and `draw` the
    /// seed of this run. An error names the way in that cannot be had.
    pub async fn open(
        asked: &Asked,
        bin: &Path,
        language: Language,
        draw: &RandomDraw,
    ) -> Result<Ways, String> {
        let language = asked.language.unwrap_or(language);
        let (tell, events) = unbounded_channel();
        let mut ways = Ways {
            tell,
            events,
            model: None,
            turn_manager: None,
            counsellor: None,
            _openface: None,
        };
        if let Some(ModiffVq { port, units }) = &asked.modiff_vq {
            ways.model = Some(Model {
                port: ways
                    .port(MODIFF_VQ, *port, Reach::Localhost, None, Event::ModiffVq)
                    .await?,
                listening: Listening::new(units),
                skipped: false,
            });
        }
        if let Some(TurnManager { words, speaks }) = asked.turn_manager {
            let turns = Turns::load(bin, language, draw.apart(TURNS))
                .map_err(|why| format!("{TURNS}: {why}"))?;
            // The model connects to the name of the machine, first to the second port, once to each.
            ways.turn_manager = Some(Manager {
                turns,
                speaks: ways
                    .port(SPEAKS, speaks, Reach::Machine, None, Event::Speaks)
                    .await?,
                words: ways
                    .port(TURNS, words, Reach::Machine, Some(OK), Event::Word)
                    .await?,
            });
        }
        if let Some(asked) = &asked.counsellor {
            let answers = Answers::open(asked, bin, language, ways.tell.clone()).await;
            ways.counsellor = Some(answers.map_err(|why| format!("{COUNSELLOR}: {why}"))?);
        }
        // Last, since what is open by now is closed again when another one cannot be had.
        let openface = asked.openface.as_ref();
        ways._openface = openface.map(|asked| Relay::start(&asked.from, &asked.to));
        Ok(ways)
    }

    async fn port(
        &self,
        way: &str,
        port: u16,
        reach: Reach,
        hello: Option<&'static str>,
        event: fn(Said) -> Event,
    ) -> Result<Port, String> {
        let tell = self.tell.clone();
        // Nobody is left to tell when this program ends.
        let tell = move |said| drop(tell.send(event(said)));
        let port = Port::open(port, reach, hello, tell).await;
        port.map_err(|why| format!("{way}: {why}"))
    }

    /// The ports that are open, each with the name of its way in.
    pub fn ports(&self) -> Vec<(&'static str, u16)> {
        let model = self.model.iter().map(|model| (MODIFF_VQ, &model.port));
        let turns = self.turn_manager.iter();
        let turns = turns.flat_map(|turns| [(SPEAKS, &turns.speaks), (TURNS, &turns.words)]);
        let answers = self.counsellor.iter();
        let answers = answers.map(|answers| (COUNSELLOR, answers.script.port()));
        let ports = model.chain(turns).chain(answers);
        ports.map(|(way, port)| (way, port.port())).collect()
    }

    /// The next thing that happens; never, when nothing is open.
    pub async fn next(&mut self) -> Event {
        match self.events.recv().await {
            Some(event) => event,
            None => std::future::pending().await,
        }
    }

    /// Does what `event` asks for; the messages to publish.
    pub fn handle(
        &mut self,
        event: Event,
        service: &mut Service,
        clock: &dyn Fn() -> f64,
    ) -> Vec<Outgoing> {
        match event {
            Event::ModiffVq(said) => {
                if let Some(model) = &mut self.model {
                    model.handle(said, service, clock());
                }
            }
            Event::Word(said) => {
                if let Some(manager) = &mut self.turn_manager {
                    return manager.handle(said, service, clock);
                }
            }
            Event::Speaks(_) => {}
            Event::Counsellor(did) => {
                if let Some(answers) = &mut self.counsellor {
                    answers.handle(did, service, clock());
                }
            }
        }
        Vec::new()
    }

    /// Does what a client asks for on the topic of the conversation.
    pub fn command(&mut self, text: &str, clock: &dyn Fn() -> f64) {
        // What was said may be private: it is not repeated here.
        const KNOWN: &str = "not one of: start, stop, send <text>, listen, stop listening";
        let (command, text) = match text.trim_start().split_once(char::is_whitespace) {
            Some(("send", text)) => ("send", text),
            _ => (text.trim(), ""),
        };
        match command {
            "start" | "stop" | "send" => match &mut self.counsellor {
                Some(answers) => answers.command(command, text, clock()),
                None => say(CONVERSATION, "the counsellor is off"),
            },
            "listen" | "stop listening" => say(CONVERSATION, "DeepGram is off"),
            _ => say(CONVERSATION, KNOWN),
        }
    }

    /// When to call [`Ways::poll`].
    pub fn next_due(&self) -> Option<f64> {
        self.counsellor.as_ref()?.script.next_due()
    }

    /// Does what is due.
    pub fn poll(&mut self, now: f64) {
        if let Some(answers) = &mut self.counsellor
            && !answers.script.poll(now)
        {
            answers.counsellor.ended();
        }
    }
}

impl Answers {
    async fn open(
        asked: &options::Counsellor,
        bin: &Path,
        language: Language,
        tell: UnboundedSender<Event>,
    ) -> Result<Answers, String> {
        const VARIABLE: &str = "GRETA_COUNSELLOR";
        const SCRIPT: &str = "LLM/MICounselorRL/MICounselorIncrementalDA.py";
        let end = bin.join("fml_endSentence.xml");
        let end = fml::parse(&xml::read_declared(&end)?)
            .map_err(|why| format!("{}: {why}", end.display()))?;
        let program = |port| {
            let python = std::env::var_os(VARIABLE);
            let repo = bin.parent().unwrap_or(bin);
            script::program(VARIABLE, python.as_deref(), SCRIPT, port, repo)
        };
        let tell = move |did| drop(tell.send(Event::Counsellor(did)));
        Ok(Answers {
            script: Script::open(COUNSELLOR, asked.port, program, tell).await?,
            counsellor: Counsellor::new(language, asked.settings.clone()),
            end,
        })
    }

    fn handle(&mut self, did: Did, service: &mut Service, now: f64) {
        match self.script.handle(did, now) {
            Heard::Nothing | Heard::Came => {}
            Heard::Ended => self.counsellor.ended(),
            Heard::Line(line) => match self.counsellor.read(&line) {
                Answer::Sentence { first, text } => {
                    let mode = match first {
                        true => Mode::Replace(Reaction::None),
                        false => Mode::Append,
                    };
                    service.submit("fml_mistral_midSentence", mode, fml::sentence(&text));
                }
                Answer::End => {
                    service.submit("fml_endSentence", Mode::Append, self.end.clone());
                }
                Answer::Log(line) => say(COUNSELLOR, &line),
                Answer::Nothing => {}
            },
        }
    }

    /// `start`, `stop`, or `send` with what the user said.
    fn command(&mut self, command: &str, text: &str, now: f64) {
        let (request, asked) = match command {
            "start" => (self.counsellor.start(), "asked to start".to_string()),
            "stop" => (Ok(self.counsellor.stop()), "asked to stop".to_string()),
            _ => (self.counsellor.ask(text), format!("asked {text:?}")),
        };
        match request {
            Ok(line) => {
                say(COUNSELLOR, &asked);
                if !self.script.send(line, now) {
                    self.counsellor.ended();
                }
            }
            Err(why) => say(COUNSELLOR, &format!("{why}: the request is dropped")),
        }
    }
}

impl Model {
    fn handle(&mut self, said: Said, service: &mut Service, now: f64) {
        match said {
            Said::Came => {
                self.skipped = false;
                say(MODIFF_VQ, "connected");
            }
            Said::Line(line) => match self.listening.read(&line) {
                Ok(units) => service.listen(&units, now),
                Err(why) if !self.skipped => {
                    self.skipped = true;
                    say(MODIFF_VQ, &format!("a line was skipped: {why}"));
                }
                Err(_) => {}
            },
            Said::Left => say(MODIFF_VQ, "the connection has ended"),
        }
    }
}

/// What the model waits for after each word.
const OK: &str = "ok\r\n";

impl Manager {
    fn handle(
        &mut self,
        said: Said,
        service: &mut Service,
        clock: &dyn Fn() -> f64,
    ) -> Vec<Outgoing> {
        match said {
            Said::Came => say(TURNS, "connected"),
            Said::Left => say(TURNS, "the connection has ended"),
            // Once, before its words. It does not wait for an answer, and would take it for that to its first word.
            Said::Line(line) if line.contains("Generator started") => {}
            Said::Line(line) => return self.word(line.trim(), service, clock),
        }
        Vec::new()
    }

    fn word(
        &mut self,
        word: &str,
        service: &mut Service,
        clock: &dyn Fn() -> f64,
    ) -> Vec<Outgoing> {
        if word.is_empty() {
            return Vec::new();
        }
        self.words.send(OK.as_bytes());
        match self.turns.word(word) {
            Turn::Nothing => {}
            Turn::Nod { name, heads } => return service.play_now(&name, &heads, clock),
            Turn::Say { name, intentions } => service.submit(&name, Mode::Blend, intentions),
            Turn::Silence if service.speaks(clock()) => {
                return service.silence("TurnManagementModel-HALT", clock);
            }
            Turn::Silence => say(TURNS, "a turn shift, but she does not speak"),
            Turn::Unknown => {
                let word: String = word.chars().take(40).collect();
                say(TURNS, &format!("not a word of this model: {word:?}"));
            }
        }
        Vec::new()
    }
}

impl Drop for Manager {
    fn drop(&mut self) {
        self.words.send(b"kill\r\n");
    }
}

/// A line on the output. Whoever read it may be gone, which must not end the conversation.
fn say(way: &str, what: &str) {
    let _ = writeln!(std::io::stdout(), "greta-core: {way}: {what}");
}
