//! Speech through the TTS, as `AzureTTS.compute` does it (contract `azuretts.md`): the SSML Java sends to its worker,
//! then the audio, its duration and the marker times from a [`Synthesizer`].

use greta_tts::protocol::Event;
use greta_tts::ssml::{adapt, python_strip};
use greta_tts::worker::Synthesizer;

use crate::fml::{Speech, SpeechPart};

/// The voice of the test configurations: `AzureTTSFrame.DEFAULT_VOICE` (contract `azuretts.md`).
pub const DEFAULT_VOICE: &str = "en-GB-AdaMultilingualNeural";

/// A speech once spoken.
#[derive(Debug, Clone, PartialEq)]
pub struct Spoken {
    /// The WAV file, header included: Java plays and times it whole (known bug, `azuretts.md`).
    pub wav: Vec<u8>,
    /// Seconds: `Audio.getDuration()`, the whole milliseconds of `wav.len() / 32` (16 kHz, 16-bit, mono).
    pub duration: f64,
    /// Seconds from the speech's start, for each marker a bookmark set (`tm…` in order), then always `end`.
    pub marks: Vec<(String, f64)>,
    /// Seconds: the total duration of the phonemes made from the visemes (`PhonemSequence.getDuration`).
    pub phonemes: f64,
}

const SPEAK: &str = concat!(
    "<speak version=\"1.0\" xml:lang=\"en-US\" xmlns=\"http://www.w3.org/2001/10/synthesis\" ",
    "xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" ",
    "xsi:schemaLocation=\"http://www.w3.org/2001/10/synthesis http://www.w3.org/TR/speech-synthesis/synthesis.xsd\">",
    "<prosody pitch=\"0.0%\" rate=\"0.0%\">"
);

/// The SSML AzureTTS sends to its worker (`AzureTTS.java:275-287`, `Speech.toSSML`, `Speech.java:379-470`): what the
/// JDK 8 serializer writes after the XML declaration (a line break, then `<speak>`, attributes in alphabetical
/// order), every part but the implicit start marker, the `end` marker included. Text is written with `<` and `>`
/// turned into `#!` and `!#` and `&` escaped; then `#!` and `!#` become `<` and `>` in the whole document, so
/// brackets in the text reach the TTS as markup. Rate and pitch are AzureTTS's fixed 0.0.
pub fn ssml_of(speech: &Speech) -> String {
    let mut ssml = String::from("\n");
    ssml.push_str(SPEAK);
    for part in &speech.parts {
        match part {
            SpeechPart::Text(text) => {
                let text = text.replace('<', "#!").replace('>', "!#");
                ssml.push_str(&text.replace('&', "&amp;"));
            }
            SpeechPart::Mark(name) => push_mark(&mut ssml, name),
            SpeechPart::Boundary { duration, .. } => {
                // Java's `(int)(duration*1000)`: truncated, saturated like Rust's `as`.
                ssml.push_str(&format!(
                    "<break time=\"{}ms\"/>",
                    (duration * 1000.0) as i32
                ));
            }
        }
    }
    push_mark(&mut ssml, "end");
    ssml.push_str("</prosody></speak>");
    ssml.replace("#!", "<").replace("!#", ">")
}

fn push_mark(ssml: &mut String, name: &str) {
    let name = name
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;");
    ssml.push_str(&format!("<mark name=\"{name}\"/>"));
}

/// Speaks `speech` with `voice`: sends the SSML as the worker receives it (stripped, adapted to the voice), then
/// times the markers as `AzureTTS.compute` does (`:266-271`, `:340-368`, `trimUnprocessedEventsBuffer` `:554-648`).
/// Bookmark names are ignored: sorted by time, with one more at the audio's duration, the n-th bookmark sets the n-th
/// marker of `[start, tm…, end]` after `start`; extra bookmarks are dropped; `end` is its own bookmark or else the
/// latest time set (0 when none). An error of the TTS is returned as it is (Java logs "no audio for this speech").
pub fn speak(speech: &Speech, voice: &str, tts: &mut dyn Synthesizer) -> Result<Spoken, String> {
    let ssml = adapt(python_strip(&ssml_of(speech)), voice);
    let synthesis = tts.synthesize(&ssml, voice)?;
    // `Audio.getDurationMillis()`: `(long)(bytes / ((16000 / 1000.0) * 2))`.
    let duration = (synthesis.wav.len() as f64 / 32.0) as i64 as f64 / 1000.0;

    let mut times: Vec<f64> = synthesis
        .events
        .iter()
        .filter_map(|event| match event {
            Event::Bookmark { offset_ms, .. } => Some(offset_ms / 1000.0),
            Event::Viseme { .. } => None,
        })
        .collect();
    times.push(duration);
    times.sort_by(f64::total_cmp); // stable, as Java's List.sort

    let names: Vec<&str> = speech
        .parts
        .iter()
        .filter_map(|part| match part {
            SpeechPart::Mark(name) => Some(name.as_str()),
            _ => None,
        })
        .chain(["end"])
        .collect();
    let mut marks = Vec::new();
    let mut end = 0.0;
    for (position, &time) in times.iter().enumerate().take(names.len()) {
        if position == names.len() - 1 {
            end = time;
        } else {
            marks.push((names[position].to_string(), time));
            if end < time {
                end = time;
            }
        }
    }
    marks.push(("end".to_string(), end));

    // Phonemes (`:371-396`, `trimUnprocessedEventsBuffer`): one per viseme, lasting until the next viseme in time
    // order or the end of the audio; fewer than 3 get pauses of `0.1f` (`:410-418`). `PhonemSequence.getDuration`
    // sums them in that order.
    let mut visemes: Vec<f64> = synthesis
        .events
        .iter()
        .filter_map(|event| match event {
            Event::Viseme { offset_ms, .. } => Some(offset_ms / 1000.0),
            Event::Bookmark { .. } => None,
        })
        .collect();
    visemes.sort_by(f64::total_cmp);
    let mut phonemes = 0.0;
    for (i, &at) in visemes.iter().enumerate() {
        phonemes += visemes.get(i + 1).copied().unwrap_or(duration) - at;
    }
    for _ in visemes.len()..3 {
        phonemes += f64::from(0.1f32);
    }
    Ok(Spoken {
        wav: synthesis.wav,
        duration,
        marks,
        phonemes,
    })
}
