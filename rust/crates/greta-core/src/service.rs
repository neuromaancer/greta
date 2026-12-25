//! The core as a service on Greta's bus: FML requests and cancels in; audio, body and face frames and feedback out.
//!
//! [`Service`] decides what to publish, on the clock it is given; [`run`] connects it to a [`BusClient`] and to the
//! [`Preparer`]. One request is prepared at a time, in arrival order, as in Java (`CancelableFMLReceiver`: planning
//! runs in the listener); how it then joins those that still play is its [`Mode`]. A cancel does not wait: it stops
//! every request sent before it, those that are not prepared yet included. The requests that the core cannot play are
//! answered with `dead`, and a log line.
//!
//! A unit ([`Units`]) is prepared in the same queue, but says nothing until it is played, and joins what plays only
//! [`AHEAD`] of its turn: until then it can be revoked without a trace. Java has nothing like it.
//!
//! A sentence takes seconds to make, so the preparer has a thread of its own, and what plays goes on meanwhile. With
//! several voices, those of the requests that wait are made at the same time; the requests are still prepared in order.

use std::collections::VecDeque;
use std::convert::Infallible;
use std::sync::mpsc::{Sender, channel};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use greta_bus::client::{BusClient, BusError};
use greta_bus::messages::{
    Audio, AudioFormat, BusMessage, Feedback, FeedbackKind, Topics, encode_audio, encode_bap,
    encode_fap, encode_feedback,
};
use greta_bus::requests::Outgoing;
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};

use crate::body::Body;
use crate::body::pose::Converter;
use crate::callbacks::{self, Callbacks};
use crate::character::Character;
use crate::early::Early;
use crate::face::units::ActionUnits;
use crate::face::{Direction, Face};
use crate::fml::{self, Body as Meant, Intention};
use crate::mode::{Mode, Reaction};
use crate::prepare::Preparer;
use crate::realizer::{Realized, Realizer};
use crate::signals::{Expressive, Modality, Signal};
use crate::speech::{Spoken, ssml_of};
use crate::units::{Turn, Units};
use crate::ways::Ways;

/// How many requests a cancel can still name (`CancelableFMLReceiver.MAX_REMEMBERED_IDS`).
const REMEMBERED: usize = 200;
/// The name of what begins before the voice, on its frames and in the log.
const EARLY: &str = "idle-early";
/// How long before its turn a unit joins what plays, in seconds: its sound has to get to those who play it, and a face
/// begins a few frames before its time.
const AHEAD: f64 = 0.4;

/// A request that has not started yet.
struct Request {
    id: String,
    mode: Mode,
    /// Whether the core made it itself. A client cannot name it in a cancel, as in Java, where these requests do not
    /// go through the receiver; but every cancel stops it.
    own: bool,
    /// Whether what of it needs no voice begins at once.
    early: bool,
    /// Whether it is a unit, which waits to be played once it is prepared.
    unit: bool,
    /// How many units had [entered the line](Units::entered) when it came: a `replace` takes the place of those too.
    after: u64,
    /// The SSML of its sentences, which can be made ahead.
    sentences: Vec<String>,
}

/// A unit that is prepared.
struct Ready {
    /// As for its [`Request`].
    own: bool,
    signals: Vec<Signal>,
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
    units: Units<Ready>,
    realizer: Realizer,
    body: Body,
    face: Face,
    callbacks: Callbacks,
    requests: u64,
    /// How many requests the core made itself.
    own: u64,
    /// The ids of the last requests of clients played, oldest first, over or not.
    played: VecDeque<String>,
    /// The same for the core's own ones.
    begun: VecDeque<String>,
    /// From when to when a sound plays, for each one that no `replace` stopped.
    sounds: Vec<(f64, f64)>,
    /// The feedback published since [`Service::told`].
    told: Vec<Feedback>,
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
            units: Units::default(),
            realizer,
            body,
            face,
            callbacks: Callbacks::default(),
            requests: 0,
            own: 0,
            played: VecDeque::new(),
            begun: VecDeque::new(),
            sounds: Vec::new(),
            told: Vec::new(),
        })
    }

    /// What to publish at once for a message received; `clock` gives the time in seconds. A request that can be played
    /// waits for its turn to be prepared.
    pub fn handle(&mut self, message: &BusMessage, clock: &dyn Fn() -> f64) -> Vec<Outgoing> {
        match message {
            BusMessage::Fml { content_id, fml } => self.receive(content_id, fml, false, clock),
            BusMessage::Cancel { request_id } => self.cancel(request_id, clock),
            BusMessage::Propose { content_id, fml } => self.receive(content_id, fml, true, clock),
            BusMessage::Play { request_id } => {
                if !self.units.play(request_id) {
                    eprintln!("greta-core: play of {request_id}: no such unit waits for that");
                }
                self.take_turns(clock)
            }
            BusMessage::Revoke { request_id } => self.revoke(request_id, clock),
            // The core subscribes to nothing else.
            _ => Vec::new(),
        }
    }

    /// A request or a unit of a client, which waits for its turn to be prepared.
    fn receive(
        &mut self,
        content_id: &Option<String>,
        fml: &str,
        unit: bool,
        clock: &dyn Fn() -> f64,
    ) -> Vec<Outgoing> {
        let root = fml::root(fml).map_err(|e| e.to_string());
        let own = root.as_ref().ok().and_then(|root| root.id.as_ref());
        let id = own.or(content_id.as_ref());
        let id = id.map_or("FMLReceiver", String::as_str).to_string();
        if unit && self.units.has(&id) {
            // Any feedback would be taken for that of the first one.
            eprintln!("greta-core: unit {id} is there already: the second one is ignored");
            return Vec::new();
        }
        match root.and_then(|root| Ok((read(&id, &root, fml)?, root))) {
            Ok((intentions, root)) => {
                // Units come one after the other unless they say something else.
                let mode = match unit && !root.composed {
                    true => Mode::Append,
                    false => root.mode,
                };
                if unit {
                    self.units.propose(&id, mode);
                }
                let request = Request {
                    id,
                    mode,
                    own: false,
                    early: false,
                    unit,
                    after: self.units.entered(),
                    sentences: Vec::new(),
                };
                self.queue(request, intentions);
                Vec::new()
            }
            Err(why) => self.refuse(&id, &why, clock()),
        }
    }

    /// Takes a unit back, also while it is being prepared. Not one whose turn has come: that is a request like any other.
    fn revoke(&mut self, id: &str, clock: &dyn Fn() -> f64) -> Vec<Outgoing> {
        if !self.units.revoke(id) {
            eprintln!("greta-core: revoke of {id}: no such unit, or its turn has come");
            return Vec::new();
        }
        let is_it = |request: &Request| request.unit && request.id == id;
        self.waiting.retain(|(request, _)| !is_it(request));
        self.preparing.take_if(|request| is_it(request));
        let mut published = self.tell_revoked(vec![id.to_string()], clock());
        // It may have held up another one.
        published.extend(self.take_turns(clock));
        published
    }

    fn tell_revoked(&mut self, units: Vec<String>, now: f64) -> Vec<Outgoing> {
        let revoked = units.iter();
        let revoked = revoked.filter_map(|id| callbacks::feedback(id, FeedbackKind::Revoked, now));
        self.tell(revoked.collect::<Vec<_>>())
    }

    /// Starts the units whose turn has come.
    fn take_turns(&mut self, clock: &dyn Fn() -> f64) -> Vec<Outgoing> {
        let mut published = Vec::new();
        while let Some(turn) = self.units.turn(clock() >= self.joins()) {
            let Turn {
                id,
                mode,
                made,
                revoked,
            } = turn;
            published.extend(self.tell_revoked(revoked, clock()));
            let Ready { own, signals } = made;
            let request = Request {
                id,
                mode,
                own,
                early: false,
                unit: true,
                after: 0,
                sentences: Vec::new(),
            };
            published.extend(self.start(&request, &signals, clock));
        }
        published
    }

    /// When the next unit joins what plays.
    fn joins(&self) -> f64 {
        self.realizer.last_keyframe() - AHEAD
    }

    /// A request of the core's own, called `<name>-<number>`, that waits for its turn like a client's. Its id.
    pub fn submit(&mut self, name: &str, mode: Mode, intentions: Vec<Intention>) -> String {
        let request = self.own_request(name, mode);
        self.queue(request, intentions)
    }

    /// The same for one that takes the place of what plays, but what of it can begin before its voice is there does
    /// ([`Service::begin`]).
    pub fn submit_early(&mut self, name: &str, intentions: Vec<Intention>) -> String {
        let request = Request {
            early: true,
            ..self.own_request(name, Mode::Replace(Reaction::None))
        };
        self.queue(request, intentions)
    }

    /// The same for one that follows what plays as a unit in the line: until its turn it can be
    /// [taken back](Service::take_back).
    pub fn submit_unit(&mut self, name: &str, intentions: Vec<Intention>) -> String {
        let request = Request {
            unit: true,
            ..self.own_request(name, Mode::Append)
        };
        self.units.propose(&request.id, request.mode);
        self.units.play(&request.id);
        self.queue(request, intentions)
    }

    fn queue(&mut self, mut request: Request, intentions: Vec<Intention>) -> String {
        let id = request.id.clone();
        let speeches = intentions.iter().filter_map(|it| match &it.body {
            Meant::Speech(speech) => Some(ssml_of(speech)),
            _ => None,
        });
        request.sentences = speeches.collect();
        self.waiting.push_back((request, intentions));
        id
    }

    /// The SSML of every sentence that is still to be prepared, in the order of the requests, the one being prepared
    /// first.
    pub fn unprepared(&self) -> impl Iterator<Item = &str> {
        let waiting = self.waiting.iter().map(|(request, _)| request);
        let requests = self.preparing.iter().chain(waiting);
        requests.flat_map(|request| request.sentences.iter().map(String::as_str))
    }

    /// Whether a request of the core's own plays, or has played. One that is to follow what plays, and is no unit,
    /// counts as soon as it is prepared.
    pub fn has_begun(&self, id: &str) -> bool {
        self.begun.iter().any(|begun| begun == id)
    }

    /// Takes back a request of the core's own that has not [begun](Service::has_begun); nothing happens to one that has.
    /// Nobody was told of it, and nobody is.
    pub fn take_back(&mut self, id: &str) {
        let is_it = |request: &Request| request.own && request.id == id;
        self.waiting.retain(|(request, _)| !is_it(request));
        self.preparing.take_if(|request| is_it(request));
        self.units.revoke(id);
    }

    /// Plays signals that need no voice over what plays, at once: they do not wait for a sentence that is being made.
    pub fn play_now(
        &mut self,
        name: &str,
        signals: &[Signal],
        clock: &dyn Fn() -> f64,
    ) -> Vec<Outgoing> {
        let request = self.own_request(name, Mode::Blend);
        self.start(&request, signals, clock)
    }

    /// Stops what plays, holding the arms for a moment (`TurnManagementModel.triggerHaltInterruption`: an empty
    /// speech that replaces with `HALT`). What waits comes later.
    pub fn silence(&mut self, name: &str, clock: &dyn Fn() -> f64) -> Vec<Outgoing> {
        let speech = Signal {
            id: "s1".to_string(),
            modality: Modality::Speech,
            lexeme: String::new(),
            start: Some(0.0),
            end: Some(0.0),
            ready: None,
            relax: None,
            expressive: Expressive::intensity(1.0),
            target: None,
            audio: Some(Spoken::nothing()),
        };
        let request = self.own_request(name, Mode::Replace(Reaction::Halt));
        self.start(&request, &[speech], clock)
    }

    /// The face of a model that listens, from now on: no request, and no feedback.
    pub fn listen(&mut self, units: &ActionUnits, now: f64) {
        self.face.listen(units, now);
    }

    /// A small movement of the eyes at `now`. It is no request: it has no feedback, and nothing waits for its end.
    pub fn glance(&mut self, direction: Direction, degrees: f64, now: f64) {
        self.face.glance(direction, degrees, now);
    }

    /// Her eyes go aside for a moment ([`Face::look_aside`]). No request either.
    pub fn look_aside(&mut self, direction: Direction, now: f64) {
        self.face.look_aside(direction, now);
    }

    /// Whether one of her sentences sounds at `now`.
    pub fn speaks(&self, now: f64) -> bool {
        let mut sounds = self.sounds.iter();
        sounds.any(|(start, end)| (*start..*end).contains(&now))
    }

    /// The feedback published since the last call. It is kept until then: call it regularly.
    pub fn told(&mut self) -> Vec<Feedback> {
        std::mem::take(&mut self.told)
    }

    /// Without `_` in its name, where the clients cut off the number that the frame messages add to an id.
    fn own_request(&mut self, name: &str, mode: Mode) -> Request {
        let id = format!("{}-{}", name.replace('_', "-"), self.own);
        self.own += 1;
        Request {
            id,
            mode,
            own: true,
            early: false,
            unit: false,
            after: self.units.entered(),
            sentences: Vec::new(),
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

    /// Whether something of the last [`Service::next_job`] is to begin before its voice is there. Not while she speaks:
    /// it would take the hands and the face of that sentence.
    pub fn begins_early(&self, now: f64) -> bool {
        let preparing = self.preparing.as_ref();
        preparing.is_some_and(|request| request.early) && !self.speaks(now)
    }

    /// Begins at `now` what [`Preparer::foresee`] has found in the request being prepared, unless that was cancelled
    /// since. It is no request: it has no feedback, and nothing waits for its end. The sentence takes it over.
    pub fn begin(&mut self, early: &Early, now: f64) {
        if self.preparing.is_none() || early.is_empty() {
            return;
        }
        let realized = self.realizer.begin(early, now);
        let (start, end) = (realized.absolute_start, realized.last_keyframe);
        println!("request {EARLY}: start {start:.3}, end {end:.3}");
        let request = format!("{EARLY}_{}", self.requests);
        self.requests += 1;
        self.body.raise(&request, &realized);
        self.face.begin(&request, &realized);
    }

    /// What to publish once [`Preparer::prepare`] has answered for the last [`Service::next_job`]: the request starts,
    /// at the time that `clock` gives, and a unit is ready; nothing if it was cancelled.
    pub fn prepared(
        &mut self,
        signals: Result<Vec<Signal>, String>,
        clock: &dyn Fn() -> f64,
    ) -> Vec<Outgoing> {
        self.busy = false;
        let Some(request) = self.preparing.take() else {
            return Vec::new();
        };
        if request.unit {
            return self.made(request, signals, clock);
        }
        match signals {
            Ok(signals) => self.start(&request, &signals, clock),
            Err(why) => self.refuse(&request.id, &why, clock()),
        }
    }

    /// A unit is ready, which is told to those who may play it, or cannot be played.
    fn made(
        &mut self,
        unit: Request,
        signals: Result<Vec<Signal>, String>,
        clock: &dyn Fn() -> f64,
    ) -> Vec<Outgoing> {
        let (id, own) = (unit.id.as_str(), unit.own);
        let signals = signals.and_then(|signals| self.realizer.check(&signals).map(|()| signals));
        let mut published = match signals {
            Ok(signals) => {
                self.units.made(id, Ready { own, signals });
                let ready = callbacks::feedback(id, FeedbackKind::Ready, clock());
                self.tell(ready.filter(|_| !own))
            }
            Err(why) => {
                self.units.revoke(id);
                self.refuse(id, &why, clock())
            }
        };
        published.extend(self.take_turns(clock));
        published
    }

    /// Plays a request, or tells that the core cannot.
    fn start(
        &mut self,
        request: &Request,
        signals: &[Signal],
        clock: &dyn Fn() -> f64,
    ) -> Vec<Outgoing> {
        self.play(request, signals, clock)
            .unwrap_or_else(|why| self.refuse(&request.id, &why, clock()))
    }

    /// Stops everything sent before, if one of it is called `id`: `dead` for the requests not prepared yet, in the
    /// order they came, `revoked` for the units, then what a `replace` tells of the others; the rest pose follows.
    fn cancel(&mut self, id: &str, clock: &dyn Fn() -> f64) -> Vec<Outgoing> {
        let waiting = self.waiting.iter().map(|(request, _)| request);
        let mut unprepared = self.preparing.iter().chain(waiting);
        let known = unprepared.any(|request| request.id == id)
            || self.units.has(id)
            || self.played.iter().any(|it| it == id);
        if !known {
            eprintln!("greta-core: cancel of unknown request {id}");
            return Vec::new();
        }
        let now = clock();
        let waiting = self.waiting.drain(..).map(|(request, _)| request);
        let unprepared = self.preparing.take().into_iter().chain(waiting);
        let dead: Vec<Feedback> = unprepared
            .filter(|request| !request.unit)
            .filter_map(|request| self.callbacks.refuse(&request.id, now))
            .collect();
        let mut published = self.tell(dead);
        let units = self.units.revoke_all();
        published.extend(self.tell_revoked(units, now));
        let realized = self.realizer.rest(clock());
        published.extend(self.perform(&format!("cancel-{id}"), realized, clock));
        published
    }

    /// Tells that a request cannot be played.
    fn refuse(&mut self, id: &str, why: &str, now: f64) -> Vec<Outgoing> {
        eprintln!("greta-core: request {id} refused: {why}");
        let dead = self.callbacks.refuse(id, now);
        self.tell(dead)
    }

    /// The messages for `feedback`, which [`Service::told`] will name.
    fn tell(&mut self, feedback: impl IntoIterator<Item = Feedback>) -> Vec<Outgoing> {
        let before = self.told.len();
        self.told.extend(feedback);
        let new = self.told[before..].iter();
        new.map(|feedback| encode_feedback(&self.topics, feedback))
            .collect()
    }

    /// The feedback, the body frames and the face frames due at `now`, and what starts the units whose turn comes.
    pub fn poll(&mut self, now: f64) -> Vec<Outgoing> {
        let feedback = self.callbacks.poll(now);
        let mut published = self.tell(feedback);
        let (clock_ms, wall_ms) = ((now * 1000.0) as u64, wall_ms());
        for (request, frame) in self.body.due(now) {
            let out = encode_bap(&self.topics, &request, &frame, clock_ms, wall_ms);
            published.push(out);
        }
        for (request, frame) in self.face.due(now) {
            published.push(encode_fap(&self.topics, &request, &frame, wall_ms));
        }
        published.extend(self.take_turns(&|| now));
        published
    }

    /// The time after which [`Service::poll`] has something to publish; from the first face on, there always is.
    pub fn next_due(&self) -> Option<f64> {
        let due = [
            self.callbacks.next_due(),
            self.body.next_due(),
            self.face.next_due(),
            self.units.waits_for_the_end().then(|| self.joins()),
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
        remember(
            match request.own {
                true => &mut self.begun,
                false => &mut self.played,
            },
            id,
        );
        let mut published = self.perform(id, realized, clock);
        // Else what was stopped would go on with its next sentence.
        if !request.unit && matches!(request.mode, Mode::Replace(_)) {
            let units = self.units.revoke_line(request.after);
            published.extend(self.tell_revoked(units, clock()));
        }
        Ok(published)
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
        if replaces {
            self.sounds.clear();
        }
        self.sounds.retain(|(_, end)| *end > now);
        self.sounds.extend(realized.sounds());
        let mut published: Vec<Outgoing> = realized
            .audio
            .into_iter()
            .map(|(start_s, wav, rate)| {
                let audio = Audio {
                    request_id: id.to_string(),
                    start_s,
                    format: format(rate),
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
        published.extend(self.tell(feedback));
        published
    }
}

/// Adds `id` to the last ones. As Java's map does, one that is there already keeps its place.
fn remember(ids: &mut VecDeque<String>, id: &str) {
    if ids.iter().any(|known| known == id) {
        return;
    }
    ids.push_back(id.to_string());
    if ids.len() > REMEMBERED {
        ids.pop_front();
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

/// The format Greta gives the TTS's audio: 16-bit, mono.
fn format(rate: u32) -> AudioFormat {
    AudioFormat {
        encoding: "PCM_SIGNED".into(),
        sample_rate: rate.into(),
        sample_size_bits: 16,
        channels: 1,
        frame_size: 2,
        frame_rate: rate.into(),
        big_endian: false,
    }
}

/// Runs `service` on `bus`, and what comes in by `ways`, until something fails, or this future is dropped; a request that `preparer` still works on
/// is then left to its thread.
pub async fn run(
    bus: &mut BusClient,
    service: &mut Service,
    ways: &mut Ways,
    preparer: Preparer,
    clock: &dyn Fn() -> f64,
) -> Result<Infallible, String> {
    const DIED: &str = "the planning has stopped by itself";
    let ahead = preparer.ahead();
    let (jobs, mut made) = start(preparer)?;
    loop {
        let due = [service.next_due(), ways.next_due()];
        let due = due.into_iter().flatten().reduce(f64::min);
        let published = tokio::select! {
            message = bus.next() => match message {
                None => return Err("the broker closed the connection".into()),
                Some(Ok(BusMessage::Conversation { text })) => {
                    ways.command(&text, service, clock());
                    Vec::new()
                }
                Some(Ok(message)) => service.handle(&message, clock),
                Some(Err(BusError::Message(why))) => {
                    eprintln!("greta-core: message skipped: {why}");
                    continue;
                }
                Some(Err(e)) => return Err(e.to_string()),
            },
            made = made.recv() => match made.ok_or(DIED)? {
                Made::Early(early) => {
                    service.begin(&early, clock());
                    Vec::new()
                }
                Made::Whole(signals) => service.prepared(signals, clock),
            },
            event = ways.next() => ways.handle(event, service, clock),
            () = tokio::time::sleep(wait(due, clock())) => {
                ways.poll(service, clock());
                service.poll(clock())
            }
        };
        let told = service.told();
        ways.told(&told, service, clock());
        let next = service.next_job();
        if let Some(ahead) = &ahead {
            // Before the preparer asks for the first one.
            ahead.want(service.unprepared());
        }
        if let Some(intentions) = next {
            let early = service.begins_early(clock());
            jobs.send((intentions, early)).map_err(|_| DIED)?;
        }
        for out in published {
            bus.send(out).await.map_err(|e| e.to_string())?;
        }
    }
}

/// A request, and whether what of it can begin early is wanted.
type Job = (Vec<Intention>, bool);

/// What the preparer makes of a request.
enum Made {
    /// What can begin before the rest is there.
    Early(Box<Early>),
    Whole(Result<Vec<Signal>, String>),
}

/// Puts `preparer` on a thread of its own: requests in, their signals out, one after the other. The thread ends when
/// either end is dropped, once it is through with its request.
fn start(mut preparer: Preparer) -> Result<(Sender<Job>, UnboundedReceiver<Made>), String> {
    let (jobs, inbox) = channel::<Job>();
    let (outbox, made) = unbounded_channel();
    let work = move || {
        for (intentions, early) in inbox {
            if early {
                // If nobody listens any more, the end below notices it.
                let _ = outbox.send(Made::Early(Box::new(preparer.foresee(&intentions))));
            }
            if outbox
                .send(Made::Whole(preparer.prepare(intentions)))
                .is_err()
            {
                break;
            }
        }
    };
    let thread = thread::Builder::new().name("preparer".into()).spawn(work);
    thread.map_err(|e| format!("no thread for the planning: {e}"))?;
    Ok((jobs, made))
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
    use std::sync::Arc;
    use std::sync::mpsc::Receiver;

    use greta_tts::worker::{Synthesis, Synthesizer};

    use super::*;
    use crate::draw::RandomDraw;
    use crate::early::Guess;
    use crate::speech::DEFAULT_VOICE;

    /// Speaks each sentence only when it is told to.
    struct Waits(Receiver<()>);

    impl Synthesizer for Waits {
        fn synthesize(&mut self, ssml: &str, voice: &str) -> Result<Synthesis, String> {
            self.0.recv().map_err(|e| e.to_string())?;
            Guess.synthesize(ssml, voice)
        }
    }

    #[test]
    fn the_early_part_comes_before_the_voice() {
        let bin = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../bin");
        let camille = "Common/Data/characters/Camille_deterministic.ini";
        let camille = Arc::new(Character::load(bin.as_ref(), camille.as_ref()).unwrap());
        let (speak, waits) = channel();
        let (voice, draw) = (Box::new(Waits(waits)), Box::new(RandomDraw::new(1)));
        let preparer = Preparer::new(camille, DEFAULT_VOICE, voice, draw);
        let (jobs, mut made) = start(preparer).unwrap();
        let sentence = fml::meaning(
            fml::first_sentence("Je comprends."),
            ("emotion", "sadness"),
            None,
        );
        jobs.send((sentence.clone(), true)).unwrap();
        let Some(Made::Early(early)) = made.blocking_recv() else {
            panic!("not early");
        };
        assert_eq!(early.faces.len(), 1);
        assert!(made.try_recv().is_err());
        speak.send(()).unwrap();
        assert!(matches!(made.blocking_recv(), Some(Made::Whole(Ok(_)))));
        speak.send(()).unwrap();
        jobs.send((sentence, false)).unwrap();
        assert!(matches!(made.blocking_recv(), Some(Made::Whole(Ok(_)))));
    }

    #[test]
    fn waits_until_just_after_the_next_feedback() {
        assert_eq!(wait(Some(12.0), 10.0), Duration::from_millis(2001));
        assert_eq!(wait(Some(10.0), 10.5), Duration::ZERO);
        assert_eq!(wait(None, 10.0), Duration::from_secs(3600));
        assert_eq!(wait(Some(f64::INFINITY), 10.0), Duration::from_secs(3600));
    }
}
