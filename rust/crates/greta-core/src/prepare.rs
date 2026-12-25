//! What a request needs before it can play: its plan and its speech.

use std::sync::Arc;

use greta_tts::pool::Pool;
use greta_tts::worker::Synthesizer;

use crate::character::Character;
use crate::draw::Draw;
use crate::early::{Early, Guess};
use crate::fml::Intention;
use crate::planner::plan;
use crate::signals::Signal;

/// Has sentences made before their request is prepared.
pub struct Ahead {
    pool: Pool,
    voice: String,
}

impl Ahead {
    /// `sentences`: the SSML of those that are still to be prepared, the next one first ([`Pool::want`]).
    pub fn want<'a>(&self, sentences: impl Iterator<Item = &'a str>) {
        self.pool.want(sentences, &self.voice);
    }
}

/// Plans requests for one character and speaks their sentences.
pub struct Preparer {
    character: Arc<Character>,
    voice: String,
    tts: Box<dyn Synthesizer + Send>,
    draw: Box<dyn Draw + Send>,
}

impl Preparer {
    pub fn new(
        character: Arc<Character>,
        voice: &str,
        tts: Box<dyn Synthesizer + Send>,
        draw: Box<dyn Draw + Send>,
    ) -> Preparer {
        Preparer {
            character,
            voice: voice.to_string(),
            tts,
            draw,
        }
    }

    /// What makes sentences ahead, if there are several voices.
    pub fn ahead(&self) -> Option<Ahead> {
        self.tts.pool().map(|pool| Ahead {
            pool,
            voice: self.voice.clone(),
        })
    }

    /// What of a request can begin before [`Preparer::prepare`] has its voice; it changes nothing for that. Nothing if the
    /// request cannot be played: `prepare` tells why.
    pub fn foresee(&self, intentions: &[Intention]) -> Early {
        let (character, intentions) = (&self.character, intentions.to_vec());
        let mut draw = self.draw.copied();
        let signals = plan(
            intentions,
            character,
            &self.voice,
            &mut Guess,
            draw.as_mut(),
        );
        signals.map_or(Early::default(), |signals| {
            Early::of(&signals, &character.libraries)
        })
    }

    /// The signals of a request, or why it cannot be played.
    pub fn prepare(&mut self, intentions: Vec<Intention>) -> Result<Vec<Signal>, String> {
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
        Ok(signals)
    }
}
