//! The core as a service on Greta's bus: FML requests and cancels in; audio, body and face frames and feedback out.
//!
//! [`Service`] decides what to publish, on the clock it is given; [`run`] connects it to a [`BusClient`] and to the
//! [`Preparer`]. One request is prepared at a time, in arrival order, as in Java (`CancelableFMLReceiver`: planning runs
//! in the listener); how it then joins those that still play is its [`Mode`]. A cancel does not wait: it stops every
//! request sent before it, those that are not prepared yet included. The requests that the core cannot play are answered
//! with `dead`, and a log line.
//!
//! A sentence takes seconds to make, so the preparer has a thread of its own, and what plays goes on meanwhile.

use std::collections::VecDeque;
use std::sync::mpsc::{Sender, channel};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use greta_bus::client::{BusClient, BusError};
use greta_bus::messages::{
    Audio, AudioFormat, BusMessage, Topics, encode_audio, encode_bap, encode_fap, encode_feedback,
};
use greta_bus::requests::Outgoing;
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};

use crate::body::Body;
use crate::body::pose::Converter;
use crate::callbacks::Callbacks;
use crate::character::Character;
use crate::face::Face;
use crate::fml::{self, Intention};
use crate::mode::Mode;
use crate::prepare::Preparer;
use crate::realizer::{Realized, Realizer};
use crate::signals::Signal;

/// How many requests a cancel can still name (`CancelableFMLReceiver.MAX_REMEMBERED_IDS`).
const REMEMBERED: usize = 200;

/// A request that has not started yet.
struct Request {
    id: String,
    mode: Mode,
}

/// The core's state across requests.
pub struct Service {
    topics: Topics,
    /// The requests to prepare, in the order they came.
    waiting: VecDeque<(Request, Vec<Intention>)>,
    /// Whether one is being prepared.
    busy: bool,
    /// The one being prepared, unless it was cancelled since.
    preparing: Option<Request>,
    realizer: Realizer,
    body: Body,
    face: Face,
    callbacks: Callbacks,
    requests: u64,
    /// The ids of the last requests played, oldest first, over or not.
    played: VecDeque<String>,
}

impl Service {
    /// A service that publishes on `topics`; `now` is the clock's time. An error if the character's skeleton has no
    /// arms.
    pub fn new(topics: Topics, character: &Character, now: f64) -> Result<Service, String> {
        let realizer = Realizer::new(now, character.libraries.clone());
        let body = Body::new(Converter::new(character.body.clone())?, character.holds);
        let face = Face::new(character.units.clone(), character.lips.clone());
        Ok(Service {
            topics,
            waiting: VecDeque::new(),
            busy: false,
            preparing: None,
            realizer,
            body,
            face,
            callbacks: Callbacks::default(),
            requests: 0,
            played: VecDeque::new(),
        })
    }

    /// What to publish at once for a message received; `clock` gives the time in seconds. A request that can be played
    /// waits for its turn to be prepared.
    pub fn handle(&mut self, message: &BusMessage, clock: &dyn Fn() -> f64) -> Vec<Outgoing> {
        match message {
            BusMessage::Fml { content_id, fml } => {
                let root = fml::root(fml).map_err(|e| e.to_string());
                let own = root.as_ref().ok().and_then(|root| root.id.as_ref());
                let id = own.or(content_id.as_ref());
                let id = id.map_or("FMLReceiver", String::as_str).to_string();
                match root.and_then(|root| Ok((root.mode, read(&id, &root, fml)?))) {
                    Ok((mode, intentions)) => {
                        self.waiting.push_back((Request { id, mode }, intentions));
                        Vec::new()
                    }
                    Err(why) => self.refuse(&id, &why, clock()),
                }
            }
            BusMessage::Cancel { request_id } => self.cancel(request_id, clock),
            // The core subscribes to nothing else.
            _ => Vec::new(),
        }
    }

    /// The next request to prepare; none while one is being prepared.
    pub fn next_job(&mut self) -> Option<Vec<Intention>> {
        if self.busy {
            return None;
        }
        let (request, intentions) = self.waiting.pop_front()?;
        self.busy = true;
        self.preparing = Some(request);
        Some(intentions)
    }

    /// What to publish once [`Preparer::prepare`] has answered for the last [`Service::next_job`]: the request starts,
    /// at the time that `clock` gives; nothing if it was cancelled.
    pub fn prepared(
        &mut self,
        signals: Result<Vec<Signal>, String>,
        clock: &dyn Fn() -> f64,
    ) -> Vec<Outgoing> {
        self.busy = false;
        let Some(request) = self.preparing.take() else {
            return Vec::new();
        };
        signals
            .and_then(|signals| self.play(&request, &signals, clock))
            .unwrap_or_else(|why| self.refuse(&request.id, &why, clock()))
    }

    /// Stops everything sent before, if one of it is called `id`: `dead` for the requests not prepared yet, in the order
    /// they came, then what a `replace` tells of the others; the rest pose follows.
    fn cancel(&mut self, id: &str, clock: &dyn Fn() -> f64) -> Vec<Outgoing> {
        let waiting = self.waiting.iter().map(|(request, _)| request);
        let mut unprepared = self.preparing.iter().chain(waiting);
        if !unprepared.any(|request| request.id == id) && !self.played.iter().any(|it| it == id) {
            eprintln!("greta-core: cancel of unknown request {id}");
            return Vec::new();
        }
        let now = clock();
        let waiting = self.waiting.drain(..).map(|(request, _)| request);
        let unprepared = self.preparing.take().into_iter().chain(waiting);
        let mut published: Vec<Outgoing> = unprepared
            .filter_map(|request| self.callbacks.refuse(&request.id, now))
            .map(|dead| encode_feedback(&self.topics, &dead))
            .collect();
        let realized = self.realizer.rest(clock());
        published.extend(self.perform(&format!("cancel-{id}"), realized, clock));
        published
    }

    /// Tells that a request cannot be played.
    fn refuse(&self, id: &str, why: &str, now: f64) -> Vec<Outgoing> {
        eprintln!("greta-core: request {id} refused: {why}");
        let dead = self.callbacks.refuse(id, now);
        dead.iter()
            .map(|feedback| encode_feedback(&self.topics, feedback))
            .collect()
    }

    /// The feedback, the body frames and the face frames due at `now`.
    pub fn poll(&mut self, now: f64) -> Vec<Outgoing> {
        let mut published: Vec<Outgoing> = self
            .callbacks
            .poll(now)
            .iter()
            .map(|feedback| encode_feedback(&self.topics, feedback))
            .collect();
        let (clock_ms, wall_ms) = ((now * 1000.0) as u64, wall_ms());
        for (request, frame) in self.body.due(now) {
            let out = encode_bap(&self.topics, &request, &frame, clock_ms, wall_ms);
            published.push(out);
        }
        for (request, frame) in self.face.due(now) {
            published.push(encode_fap(&self.topics, &request, &frame, wall_ms));
        }
        published
    }

    /// The time after which [`Service::poll`] has something to publish; from the first face on, there always is.
    pub fn next_due(&self) -> Option<f64> {
        let due = [
            self.callbacks.next_due(),
            self.body.next_due(),
            self.face.next_due(),
        ];
        due.into_iter().flatten().min_by(f64::total_cmp)
    }

    /// Realizes and performs a request (`CancelableFMLReceiver.onMessage`); an error, and nothing else changed, if the
    /// core cannot play it.
    fn play(
        &mut self,
        request: &Request,
        signals: &[Signal],
        clock: &dyn Fn() -> f64,
    ) -> Result<Vec<Outgoing>, String> {
        let (id, now) = (request.id.as_str(), clock());
        let neck_yaw = self.body.neck_yaw(now);
        let realized = self
            .realizer
            .compose(signals, request.mode, neck_yaw, now)?;
        if !realized.unknown.is_empty() {
            let names = realized.unknown.join(", ");
            eprintln!("greta-core: request {id}: not in the face library: {names}");
        }
        self.remember(id);
        Ok(self.perform(id, realized, clock))
    }

    /// As Java's map does, an id played again keeps its place.
    fn remember(&mut self, id: &str) {
        if self.played.iter().any(|played| played == id) {
            return;
        }
        self.played.push_back(id.to_string());
        if self.played.len() > REMEMBERED {
            self.played.pop_front();
        }
    }

    /// Hands over what was realized (`Realizer.performSignals`). What to publish at once: its audio, then for a
    /// `replace` what becomes of the others, then its `start` if the clock is already past it.
    fn perform(&mut self, id: &str, realized: Realized, clock: &dyn Fn() -> f64) -> Vec<Outgoing> {
        let (start, end) = (realized.absolute_start, realized.last_keyframe);
        println!("request {id}: start {start:.3}, end {end:.3}");
        let (replaces, now) = (matches!(realized.mode, Mode::Replace(_)), realized.now);
        let number = self.requests;
        self.requests += 1;
        let request = format!("{id}_{number}");
        self.body.perform(&request, &realized);
        self.face.perform(&request, &realized);
        let mut published: Vec<Outgoing> = realized
            .audio
            .into_iter()
            .map(|(start_s, wav)| {
                let audio = Audio {
                    request_id: id.to_string(),
                    start_s,
                    format: tts_format(),
                    pcm: wav,
                };
                encode_audio(&self.topics, &audio, number)
            })
            .collect();
        let mut feedback = Vec::new();
        if replaces {
            // Those that started or ended before it, which nobody was told yet, did so.
            feedback.extend(self.callbacks.poll(now));
            feedback.extend(self.callbacks.stop_all(clock()));
        }
        feedback.extend(self.callbacks.register(id, start, end, clock()));
        published.extend(feedback.iter().map(|f| encode_feedback(&self.topics, f)));
        published
    }
}

/// The intentions of a request, or why the core cannot play it.
fn read(id: &str, root: &fml::Root, xml: &str) -> Result<Vec<Intention>, String> {
    if id.contains("stop") || id.contains("renew") {
        return Err(format!(
            "id {id:?} is one of the Realizer's special cases, not ported"
        ));
    }
    for attribute in &root.ignored {
        eprintln!("greta-core: request {id}: {attribute} ignored");
    }
    fml::parse(xml).map_err(|e| e.to_string())
}

/// The wall clock, which Java writes into its frame messages.
fn wall_ms() -> u64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    now.map_or(0, |now| now.as_millis() as u64)
}

/// The format Greta gives the TTS's audio (contract `activemq-audio-sender.md`): 16 kHz, 16-bit, mono.
fn tts_format() -> AudioFormat {
    AudioFormat {
        encoding: "PCM_SIGNED".into(),
        sample_rate: 16000.0,
        sample_size_bits: 16,
        channels: 1,
        frame_size: 2,
        frame_rate: 16000.0,
        big_endian: false,
    }
}

/// Runs `service` on `bus` until the broker closes the connection, or `stop` completes. A request that `preparer` still
/// works on is then left to its thread.
pub async fn run(
    bus: &mut BusClient,
    service: &mut Service,
    preparer: Preparer,
    clock: &dyn Fn() -> f64,
    stop: impl Future<Output = ()>,
) -> Result<(), String> {
    let (jobs, prepared) = start(preparer)?;
    tokio::select! {
        ended = serve(bus, service, jobs, prepared, clock) => ended,
        () = stop => Ok(()),
    }
}

type Prepared = Result<Vec<Signal>, String>;

/// Puts `preparer` on a thread of its own: requests in, their signals out, one after the other. The thread ends when
/// either end is dropped, once it is through with its request.
fn start(
    mut preparer: Preparer,
) -> Result<(Sender<Vec<Intention>>, UnboundedReceiver<Prepared>), String> {
    let (jobs, inbox) = channel();
    let (outbox, prepared) = unbounded_channel();
    let work = move || {
        for intentions in inbox {
            if outbox.send(preparer.prepare(intentions)).is_err() {
                break;
            }
        }
    };
    let thread = thread::Builder::new().name("preparer".into()).spawn(work);
    thread.map_err(|e| format!("no thread for the planning: {e}"))?;
    Ok((jobs, prepared))
}

async fn serve(
    bus: &mut BusClient,
    service: &mut Service,
    jobs: Sender<Vec<Intention>>,
    mut prepared: UnboundedReceiver<Prepared>,
    clock: &dyn Fn() -> f64,
) -> Result<(), String> {
    const DIED: &str = "the planning has stopped by itself";
    loop {
        let due = service.next_due();
        let published = tokio::select! {
            message = bus.next() => match message {
                None => return Ok(()),
                Some(Ok(message)) => service.handle(&message, clock),
                Some(Err(BusError::Message(why))) => {
                    eprintln!("greta-core: message skipped: {why}");
                    continue;
                }
                Some(Err(e)) => return Err(e.to_string()),
            },
            signals = prepared.recv() => service.prepared(signals.ok_or(DIED)?, clock),
            () = tokio::time::sleep(wait(due, clock())) => service.poll(clock()),
        };
        if let Some(intentions) = service.next_job() {
            jobs.send(intentions).map_err(|_| DIED)?;
        }
        for out in published {
            bus.send(out).await.map_err(|e| e.to_string())?;
        }
    }
}

/// How long to sleep before polling: until a millisecond after `due`, since feedback goes out once the clock is past
/// its time, and that brings a frame's number past the rounding of its time; an hour at most, and when nothing is due
/// (polling then does nothing).
fn wait(due: Option<f64>, now: f64) -> Duration {
    const HOUR: f64 = 3600.0;
    let seconds = due.map_or(HOUR, |due| (due - now + 0.001).clamp(0.0, HOUR));
    Duration::from_secs_f64(seconds)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waits_until_just_after_the_next_feedback() {
        assert_eq!(wait(Some(12.0), 10.0), Duration::from_millis(2001));
        assert_eq!(wait(Some(10.0), 10.5), Duration::ZERO);
        assert_eq!(wait(None, 10.0), Duration::from_secs(3600));
        assert_eq!(wait(Some(f64::INFINITY), 10.0), Duration::from_secs(3600));
    }
}
