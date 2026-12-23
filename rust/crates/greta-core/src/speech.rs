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
    /// Made from the visemes, in time order.
    pub phonemes: Vec<Phoneme>,
}

impl Spoken {
    /// An empty speech: no sound, and the phonemes of a speech without visemes.
    pub fn nothing() -> Spoken {
        let mut phonemes = Vec::new();
        pad(&mut phonemes);
        Spoken {
            wav: Vec::new(),
            duration: 0.0,
            marks: vec![("end".to_string(), 0.0)],
            phonemes,
        }
    }
}

/// Fewer than 3 phonemes get pauses of `0.1f` (`AzureTTS.java:410-418`).
fn pad(phonemes: &mut Vec<Phoneme>) {
    while phonemes.len() < 3 {
        phonemes.push(Phoneme {
            sound: Sound::pause,
            duration: f64::from(0.1f32),
        });
    }
}

macro_rules! sounds {
    ($($name:ident)*) => {
        /// Java's `Phoneme.PhonemeType`, in its order and spelling, which tells `e1` from `E1`.
        #[allow(non_camel_case_types)]
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum Sound { $($name),* }

        impl Sound {
            pub const ALL: [Sound; 35] = [$(Sound::$name),*];

            pub fn name(self) -> &'static str {
                match self { $(Sound::$name => stringify!($name)),* }
            }
        }
    };
}

sounds! {
    pause a1 a e1 e E1 i1 i o1 o O1 u1 u y b c d f g h k l m n p q r s t v w z SS tS th
}

impl Sound {
    pub fn named(name: &str) -> Option<Sound> {
        Sound::ALL.into_iter().find(|sound| sound.name() == name)
    }

    /// The type AzureTTS makes of a viseme id (table of `behavior-realizer-face.md`).
    pub fn of_viseme(id: u32) -> Option<Sound> {
        use Sound::*;
        const OF_VISEME: [Sound; 22] = [
            pause, a1, a, o, e, e, y, w, o, a, o, a, a, r, l, s, SS, th, f, d, k, p,
        ];
        OF_VISEME.get(usize::try_from(id).ok()?).copied()
    }
}

/// One sound of a sentence. The last one of a recorded sentence lasts less than 0 s: its viseme comes after the end
/// of the audio.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Phoneme {
    pub sound: Sound,
    /// Seconds.
    pub duration: f64,
}

/// How long `phonemes` last together (`PhonemSequence.getDuration`).
pub fn lasting(phonemes: &[Phoneme]) -> f64 {
    phonemes.iter().fold(0.0, |sum, p| sum + p.duration)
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
/// brackets in the text reach the TTS as markup. A character beyond U+FFFF, such as an emoji, is written as its number.
/// Rate and pitch are AzureTTS's fixed 0.0. A pitch accent is an `<emphasis>` around what follows, up to the next
/// accent or the marker that ends it, itself outside.
pub fn ssml_of(speech: &Speech) -> String {
    let mut ssml = String::from("\n");
    ssml.push_str(SPEAK);
    let end = SpeechPart::Mark("end".to_string());
    let mut emphasis: Option<(&str, usize)> = None; // the marker that ends the open one, and where its content starts
    for part in speech.parts.iter().chain([&end]) {
        match part {
            SpeechPart::Text(text) => {
                let text = text.replace('<', "#!").replace('>', "!#");
                ssml.push_str(&text.replace('&', "&amp;"));
            }
            SpeechPart::Mark(name) => {
                if let Some((_, content)) = emphasis.take_if(|(until, _)| name == until) {
                    close_emphasis(&mut ssml, content);
                }
                push_mark(&mut ssml, name);
            }
            SpeechPart::Accent { level, until } => {
                if let Some((_, content)) = emphasis {
                    close_emphasis(&mut ssml, content);
                }
                ssml.push_str(&format!("<emphasis level=\"{}\">", level.as_ssml()));
                emphasis = Some((until, ssml.len()));
            }
            SpeechPart::Boundary { duration, .. } => {
                // Java's `(int)(duration*1000)`: truncated, saturated like Rust's `as`.
                ssml.push_str(&format!(
                    "<break time=\"{}ms\"/>",
                    (duration * 1000.0) as i32
                ));
            }
        }
    }
    if let Some((_, content)) = emphasis {
        close_emphasis(&mut ssml, content);
    }
    ssml.push_str("</prosody></speak>");
    let ssml = ssml.replace("#!", "<").replace("!#", ">");
    let mut written = String::with_capacity(ssml.len());
    for c in ssml.chars() {
        match c {
            '\u{10000}'.. => written.push_str(&format!("&#x{:x};", u32::from(c))),
            _ => written.push(c),
        }
    }
    written
}

/// An element without content is written `<emphasis …/>`.
fn close_emphasis(ssml: &mut String, content: usize) {
    if ssml.len() == content {
        ssml.pop();
        ssml.push_str("/>");
    } else {
        ssml.push_str("</emphasis>");
    }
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
    // order or the end of the audio; fewer than 3 get pauses of `0.1f` (`:410-418`). Java does not expect a viseme it
    // has no phoneme for: its lips would stop with a null pointer.
    let mut visemes: Vec<(f64, u32)> = synthesis
        .events
        .iter()
        .filter_map(|event| match event {
            Event::Viseme { offset_ms, id } => Some((offset_ms / 1000.0, *id)),
            Event::Bookmark { .. } => None,
        })
        .collect();
    visemes.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut phonemes = Vec::new();
    for (i, &(at, id)) in visemes.iter().enumerate() {
        phonemes.push(Phoneme {
            sound: Sound::of_viseme(id).ok_or_else(|| format!("viseme {id} has no phoneme"))?,
            duration: visemes.get(i + 1).map_or(duration, |next| next.0) - at,
        });
    }
    pad(&mut phonemes);
    Ok(Spoken {
        wav: synthesis.wav,
        duration,
        marks,
        phonemes,
    })
}
