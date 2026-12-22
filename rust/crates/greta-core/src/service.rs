//! The core as a service on Greta's bus: FML requests and cancels in; audio, body and face frames and feedback out.
//!
//! [`Service`] decides what to publish, on the clock it is given; [`run`] connects it to a [`BusClient`]. One request
//! is planned at a time, in arrival order, as in Java (`CancelableFMLReceiver`: planning runs in the listener); how a
//! planned request joins those that still play is its [`Mode`]. A cancel waits for its turn too, and then stops every
//! request sent before it. The requests that the core cannot play are answered with `dead`, and a log line.
//!
//! Planning runs inside [`run`]'s loop, TTS included: with replayed sentences it takes milliseconds. A synthesizer that
//! takes longer must leave this loop, since Java's callbacks have their own thread and do not wait for it.

use std::collections::VecDeque;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use greta_bus::client::{BusClient, BusError};
use greta_bus::messages::{
    Audio, AudioFormat, BusMessage, Topics, encode_audio, encode_bap, encode_fap, encode_feedback,
};
use greta_bus::requests::Outgoing;
use greta_tts::worker::Synthesizer;

use crate::body::Body;
use crate::body::pose::Converter;
use crate::callbacks::Callbacks;
use crate::character::Character;
use crate::draw::Draw;
use crate::face::Face;
use crate::fml;
use crate::mode::Mode;
use crate::planner::plan;
use crate::realizer::{Realized, Realizer};

/// How many requests a cancel can still name (`CancelableFMLReceiver.MAX_REMEMBERED_IDS`).
const REMEMBERED: usize = 200;

/// The core's state across requests.
pub struct Service {
    topics: Topics,
    character: Character,
    voice: String,
    tts: Box<dyn Synthesizer>,
    draw: Box<dyn Draw>,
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
    pub fn new(
        topics: Topics,
        character: Character,
        voice: &str,
        tts: Box<dyn Synthesizer>,
        draw: Box<dyn Draw>,
        now: f64,
    ) -> Result<Service, String> {
        let realizer = Realizer::new(now, character.libraries.clone());
        let body = Body::new(Converter::new(character.body.clone())?, character.holds);
        let face = Face::new(character.units.clone(), character.lips.clone());
        Ok(Service {
            topics,
            character,
            voice: voice.to_string(),
            tts,
            draw,
            realizer,
            body,
            face,
            callbacks: Callbacks::default(),
            requests: 0,
            played: VecDeque::new(),
        })
    }

    /// What to publish for a message received. `clock` gives the time in seconds; it is read once the request is
    /// planned, which is when it starts.
    pub fn handle(&mut self, message: &BusMessage, clock: &dyn Fn() -> f64) -> Vec<Outgoing> {
        match message {
            BusMessage::Fml { content_id, fml } => {
                let root = fml::root(fml).map_err(|e| e.to_string());
                let own = root.as_ref().ok().and_then(|root| root.id.as_ref());
                let id = own.or(content_id.as_ref());
                let id = id.map_or("FMLReceiver", String::as_str).to_string();
                root.and_then(|root| self.play(&id, &root, fml, clock))
                    .unwrap_or_else(|why| {
                        eprintln!("greta-core: request {id} refused: {why}");
                        let dead = self.callbacks.refuse(&id, clock());
                        let dead = dead.iter();
                        dead.map(|f| encode_feedback(&self.topics, f)).collect()
                    })
            }
            BusMessage::Cancel { request_id } if !self.played.contains(request_id) => {
                eprintln!("greta-core: cancel of unknown request {request_id}");
                Vec::new()
            }
            BusMessage::Cancel { request_id } => {
                let realized = self.realizer.rest(clock());
                self.perform(&format!("cancel-{request_id}"), realized, clock)
            }
            // The core subscribes to nothing else.
            _ => Vec::new(),
        }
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

    /// Plans, realizes and performs one request (`CancelableFMLReceiver.onMessage`); an error, and nothing else changed,
    /// if the core cannot play it.
    fn play(
        &mut self,
        id: &str,
        root: &fml::Root,
        xml: &str,
        clock: &dyn Fn() -> f64,
    ) -> Result<Vec<Outgoing>, String> {
        if id.contains("stop") || id.contains("renew") {
            return Err(format!(
                "id {id:?} is one of the Realizer's special cases, not ported"
            ));
        }
        for attribute in &root.ignored {
            eprintln!("greta-core: request {id}: {attribute} ignored");
        }
        let intentions = fml::parse(xml).map_err(|e| e.to_string())?;
        let signals = plan(
            intentions,
            &self.character,
            &self.voice,
            self.tts.as_mut(),
            self.draw.as_mut(),
        )?;
        for spoken in signals.iter().filter_map(|signal| signal.audio.as_ref()) {
            self.character.lips.check(&spoken.phonemes)?;
        }
        let now = clock();
        let neck_yaw = self.body.neck_yaw(now);
        let realized = self.realizer.compose(&signals, root.mode, neck_yaw, now)?;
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

/// Runs `service` on `bus` until the broker closes the connection.
pub async fn run(
    bus: &mut BusClient,
    service: &mut Service,
    clock: &dyn Fn() -> f64,
) -> Result<(), BusError> {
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
                Some(Err(e)) => return Err(e),
            },
            () = tokio::time::sleep(wait(due, clock())) => service.poll(clock()),
        };
        for out in published {
            bus.send(out).await?;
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
