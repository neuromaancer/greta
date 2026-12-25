//! The counsellor: what a script is asked, and what its lines mean (`MICounselorRL.java`).

use super::acts::{ACTS, FACING, GREET, Meant, of_sentence};
use crate::character::Language;

/// Between two parts of a request.
const SEPARATOR: &str = "#SEP#";

/// The first part of the line that ends an answer before its end. Java has none.
const INTERRUPTED: &str = "INTERRUPTED";

/// Lines of the script that begin like this are about itself.
const DIAGNOSTICS: [&str; 3] = [
    "[MICounselorIncrementalDA]",
    "DA_Server",
    "Error in client connection:",
];

/// The choices in Java's window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    pub condition: String,
    pub user_type: String,
    pub theme: String,
    pub system_prompt: String,
}

impl Settings {
    pub const CONDITIONS: [&str; 2] = ["Baseline", "RL"];
    pub const USER_TYPES: [&str; 3] = ["Resistant", "Hesitant", "Open"];
    pub const THEMES: [&str; 3] = ["Drinking", "Smoking", "Sport"];
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            condition: Settings::CONDITIONS[0].into(),
            user_type: Settings::USER_TYPES[0].into(),
            theme: Settings::THEMES[0].into(),
            system_prompt: String::new(),
        }
    }
}

/// What a line of the script means.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    /// To be said: the first one instead of what is being said, the others after it.
    Sentence {
        first: bool,
        text: String,
        /// What it is for, if that shows, and the number of the word that shows it, if it is one.
        meant: Option<(Meant, Option<usize>)>,
    },
    /// What it will be for is known, and she may look aside until then.
    Thinks,
    /// The answer is complete.
    End,
    /// Not for the user.
    Log(String),
    Nothing,
}

pub struct Counsellor {
    language: Language,
    settings: Settings,
    /// How many answers are still being written, one after the other.
    answers: usize,
    /// How many of them, from the first one on, nobody waits for any more.
    dropped: usize,
    /// Whether its sentences are to have a meaning.
    acts: bool,
    /// Whether an answer begins with its act.
    early: bool,
    /// What the sentences of this answer are for, if the script has told it and the text does not decide.
    act: Option<Meant>,
    /// Whether she has greeted in this answer.
    greeted: bool,
}

impl Counsellor {
    /// `acts`: whether its sentences are to have a meaning.
    pub fn new(language: Language, settings: Settings, acts: bool) -> Counsellor {
        Counsellor {
            language,
            settings,
            answers: 0,
            dropped: 0,
            acts,
            early: false,
            act: None,
            greeted: false,
        }
    }

    /// One that says when she [thinks](Answer::Thinks).
    pub fn begins_early(self) -> Counsellor {
        Counsellor {
            early: true,
            ..self
        }
    }

    /// The request that begins a conversation. An error says why there is none.
    pub fn start(&mut self) -> Result<Vec<u8>, &'static str> {
        self.ask("LAUNCHCONV")
    }

    /// The request for an answer to `text`. An error says why there is none.
    pub fn ask(&mut self, text: &str) -> Result<Vec<u8>, &'static str> {
        if text.trim().is_empty() {
            return Err("nothing was said");
        }
        if self.answers > self.dropped {
            return Err("still answering");
        }
        Ok(self.request(text))
    }

    /// The user does not wait for the end of her answer, of which `heard` was said, and all of it unless `left_out`. What
    /// tells it to the script, which writes no more of it and remembers only what was said; `None` if the answer was
    /// complete. What still comes of it is [`Answer::Nothing`], and the next question can be asked.
    pub fn interrupt(&mut self, heard: &str, left_out: bool) -> Option<Vec<u8>> {
        let writing = self.answers > self.dropped;
        self.dropped = self.answers;
        (writing || left_out).then(|| line(&[INTERRUPTED, heard]))
    }

    /// The request that ends a conversation, also while an answer is being written.
    pub fn stop(&mut self) -> Vec<u8> {
        self.request("STOPCONV")
    }

    fn request(&mut self, text: &str) -> Vec<u8> {
        self.answers += 1;
        let language = match self.language {
            Language::En => "EN",
            Language::Fr => "FR",
        };
        let Settings {
            condition,
            user_type,
            theme,
            system_prompt,
        } = &self.settings;
        line(&[
            "Online",
            language,
            condition,
            user_type,
            theme,
            text,
            system_prompt,
        ])
    }

    /// Reads a line of the script's output.
    pub fn read(&mut self, line: &str) -> Answer {
        if DIAGNOSTICS.iter().any(|start| line.starts_with(start)) {
            return Answer::Log(line.into());
        }
        let over = line.trim() == "STOP";
        if over {
            (self.act, self.greeted) = (None, false);
            self.answers = self.answers.saturating_sub(1);
        }
        if self.dropped > 0 {
            self.dropped -= usize::from(over);
            return Answer::Nothing;
        }
        if over {
            return Answer::End;
        }
        if let Some(act) = line.strip_prefix("ACT:") {
            return self.hear_act(act.trim());
        }
        const FIRST: &str = "START:";
        let text = line.replace(FIRST, "");
        // Java's length, which leaves out a single letter.
        if text.encode_utf16().count() < 2 || text.trim().is_empty() {
            return Answer::Nothing;
        }
        let first = line.contains(FIRST);
        let meant = self.meant(&text);
        Answer::Sentence { first, text, meant }
    }

    /// The act of the sentences that follow.
    fn hear_act(&mut self, label: &str) -> Answer {
        let known = ACTS.iter().find(|&&(act, _)| act == label);
        let meant = known.and_then(|&(_, meant)| meant);
        self.act = meant.filter(|&meant| meant != GREET || !self.greeted);
        match known {
            Some(_) if self.early && !FACING.contains(&label) => Answer::Thinks,
            Some(_) => Answer::Nothing,
            None => Answer::Log(format!("no such dialogue act: {label:?}")),
        }
    }

    fn meant(&mut self, text: &str) -> Option<(Meant, Option<usize>)> {
        if !self.acts {
            return None;
        }
        let act = self.act;
        if act == Some(GREET) {
            (self.act, self.greeted) = (None, true);
        }
        of_sentence(act, self.language, text)
    }

    /// The script has ended: no answer is being written any more. Whether there was one that somebody waits for.
    pub fn ended(&mut self) -> bool {
        (self.act, self.greeted) = (None, false);
        std::mem::take(&mut self.answers) > std::mem::take(&mut self.dropped)
    }
}

/// A line for the script, in ISO-8859-1.
fn line(parts: &[&str]) -> Vec<u8> {
    let line = parts.join(SEPARATOR).replace("\r\n", " ");
    let line = line.chars().map(|c| match c {
        '\r' | '\n' => b' ',
        c => u8::try_from(c).unwrap_or(b'?'),
    });
    line.chain(*b"\n").collect()
}
