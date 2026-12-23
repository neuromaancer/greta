//! What of a sentence begins before its voice is there: planned once on guessed times, its first gesture and its first
//! faces do. Java begins everything with the sound.

use greta_tts::protocol::Event;
use greta_tts::worker::{Synthesis, Synthesizer};

use crate::gesture::schedule;
use crate::realizer::Libraries;
use crate::signals::{Modality, Signal};

/// How long hands and faces that began early wait for the voice, seconds.
pub const HELD: f64 = 3.0;
/// A gesture that is ready later than this in its sentence does not begin early: it would wait for its word too long.
pub const READY: f64 = 1.0;
/// A face that starts before this belongs to the beginning of the sentence.
const FIRST: f64 = 0.3;

/// What can begin before the voice is there.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Early {
    /// Its first pose waits for the stroke.
    pub gesture: Option<Signal>,
    /// From the start on, for as long as the voice may take.
    pub faces: Vec<Signal>,
}

impl Early {
    /// What of `signals`, planned on guessed times.
    pub fn of(signals: &[Signal], libraries: &Libraries) -> Early {
        let ready = |signal: &Signal| {
            let gesture = schedule(signal, &libraries.gestuary).ok()??;
            // The only pose of a gesture is its stroke.
            (gesture.poses.len() > 1).then_some(gesture.ready)
        };
        let gestures = signals.iter().filter(|it| it.modality == Modality::Gesture);
        let gestures = gestures.filter_map(|gesture| Some((gesture, ready(gesture)?)));
        let first = gestures.min_by(|(_, one), (_, other)| one.total_cmp(other));
        let faces = signals.iter().filter(|it| {
            it.modality == Modality::Face
                && it.start_value() < FIRST
                && libraries.faces.get(&it.lexeme).is_some()
        });
        Early {
            gesture: first
                .filter(|(_, ready)| *ready <= READY)
                .map(|(gesture, _)| gesture.clone()),
            faces: faces
                .map(|face| Signal {
                    start: Some(0.0),
                    end: Some(HELD),
                    ..face.clone()
                })
                .collect(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.gesture.is_none() && self.faces.is_empty()
    }
}

/// A voice that says nothing and only guesses when each marker comes. The planner chooses by which times are far
/// enough apart, so the guess may be rough: over `tests/fml` and 13 sentences recorded in French, up to half too short,
/// the choices were always those made on the real times. The numbers were set by the French ones.
pub struct Guess;

/// Milliseconds before the first word, for each letter or digit, for each word, and after a comma.
const SILENCE: f64 = 40.0;
const LETTER: f64 = 50.0;
const WORD: f64 = 45.0;
const COMMA: f64 = 170.0;

impl Synthesizer for Guess {
    fn synthesize(&mut self, ssml: &str, _voice: &str) -> Result<Synthesis, String> {
        let (mut now, mut events) = (SILENCE, Vec::new());
        for piece in ssml.split('<') {
            let (tag, text) = piece.split_once('>').unwrap_or(("", piece));
            if let Some(name) = value(tag, "bookmark mark=\"") {
                events.push(Event::Bookmark {
                    name: name.to_string(),
                    offset_ms: now,
                });
            }
            let pause = value(tag, "break time=\"").and_then(|time| time.strip_suffix("ms"));
            now += pause.and_then(|ms| ms.parse().ok()).unwrap_or(0.0);
            now += text.split_whitespace().map(lasting).sum::<f64>();
        }
        // Azure's: 16-bit samples, 16 of them in a millisecond.
        let wav = vec![0; now as usize * 32];
        Ok(Synthesis { wav, events })
    }
}

/// The attribute that `tag` begins with.
fn value<'a>(tag: &'a str, attribute: &str) -> Option<&'a str> {
    tag.strip_prefix(attribute)?.split('"').next()
}

fn lasting(word: &str) -> f64 {
    let letters = word.chars().filter(|c| c.is_alphanumeric()).count();
    let said = match letters {
        0 => 0.0,
        letters => WORD + LETTER * letters as f64,
    };
    said + if word.ends_with([',', ';', ':']) {
        COMMA
    } else {
        0.0
    }
}
