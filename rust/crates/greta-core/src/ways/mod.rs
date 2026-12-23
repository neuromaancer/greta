//! The ways into a conversation beside the FML of the clients: what a user's face, voice and words make her do (step
//! 9, contract `modiff-vq-config.md`). Each is off unless it is asked for.

pub mod modiff;
pub mod net;
pub mod openface;

use std::io::Write;

use greta_bus::requests::Outgoing;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

use crate::options::{Asked, ModiffVq};
use crate::service::Service;
use modiff::Listening;
use net::{Port, Reach, Said};
use openface::Relay;

/// Something that happened at a way in.
#[derive(Debug)]
pub enum Event {
    ModiffVq(Said),
}

/// The ways in that are open.
pub struct Ways {
    /// Kept, so that waiting for the next event never ends when nothing is open.
    tell: UnboundedSender<Event>,
    events: UnboundedReceiver<Event>,
    model: Option<Model>,
    _openface: Option<Relay>,
}

/// MODIFF_VQ.
struct Model {
    _port: Port,
    listening: Listening,
    /// Whether a line of this connection was skipped, which is told once.
    skipped: bool,
}

const MODIFF_VQ: &str = "MODIFF_VQ";

impl Ways {
    /// Opens what is asked for, and says so on the output. An error names the way in that cannot be had.
    pub async fn open(asked: &Asked) -> Result<Ways, String> {
        let (tell, events) = unbounded_channel();
        let mut ways = Ways {
            tell,
            events,
            model: None,
            _openface: None,
        };
        if let Some(ModiffVq { port, units }) = &asked.modiff_vq {
            ways.model = Some(Model {
                _port: ways.port(MODIFF_VQ, *port, Event::ModiffVq).await?,
                listening: Listening::new(units),
                skipped: false,
            });
        }
        // Last, since what is open by now is closed again when another one cannot be had.
        let openface = asked.openface.as_ref();
        ways._openface = openface.map(|asked| Relay::start(&asked.from, &asked.to));
        Ok(ways)
    }

    async fn port(&self, way: &str, port: u16, event: fn(Said) -> Event) -> Result<Port, String> {
        let tell = self.tell.clone();
        // Nobody is left to tell when this program ends.
        let tell = move |said| drop(tell.send(event(said)));
        let port = Port::open(port, Reach::Localhost, None, tell).await;
        let port = port.map_err(|why| format!("{way}: {why}"))?;
        say(way, &format!("port {} is open", port.port()));
        Ok(port)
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
        }
        Vec::new()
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

/// A line on the output. Whoever read it may be gone, which must not end the conversation.
fn say(way: &str, what: &str) {
    let _ = writeln!(std::io::stdout(), "greta-core: {way}: {what}");
}
