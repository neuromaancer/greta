//! What a sentence of the counsellor is for: from the dialogue act that its script chose, and from its text. The table
//! follows Pelachaud and Poggi 1998 (a performative has its signals) where they say something, else judgement.

use super::words::shown;
use crate::character::Language;

/// The name and the type of an intention of the lexicon.
pub type Meant = (&'static str, &'static str);

const PROPOSE: Meant = ("performative", "propose");
const SUGGEST: Meant = ("performative", "suggest");
/// Of an act that is itself a question.
const INTEREST: Meant = ("backchannel", "interest");
/// For one sentence of an answer only.
pub const GREET: Meant = ("performative", "greet");

/// The script's labels in its order (`RL_client.agent_da_en`), then its word for no act. `None` where the text of each
/// sentence decides: a turn has one act there, but says several things.
pub const ACTS: [(&str, Option<Meant>); 15] = [
    ("Reflection", None),
    ("Ask for Information", None),
    ("Invite to Shift Outlook", Some(SUGGEST)),
    ("Ask about current Emotions", Some(INTEREST)),
    ("Give Solution", Some(SUGGEST)),
    ("Planning with the Patient", Some(PROPOSE)),
    ("Experience Normalization", None),
    ("Medical Education", None),
    ("Greeting or Closing", Some(GREET)),
    ("Backchannel", Some(("backchannel", "agreement"))),
    ("Ask for Consent", None),
    ("Progress Acknowledgment", Some(("emotion", "joy"))),
    ("Empathic Reaction", Some(("emotion", "sadness"))),
    ("Unknown", None),
    ("Baseline", None),
];

/// The acts for which her eyes stay on the user while she thinks: those about feelings, and those that greet or show
/// that she listens. A judgement: a neutral face seems more empathic with direct gaze, a face of pain with either
/// (Marcoux, Tessier, Jackson 2023).
pub const FACING: [&str; 4] = [
    "Empathic Reaction",
    "Ask about current Emotions",
    "Backchannel",
    "Greeting or Closing",
];

/// What `text` is for in a turn with `act`, and the number of the word that shows it, if it is one; `None` if nothing
/// shows. The act is chosen before the turn is written, so a question asks whatever the act is. A statement without an
/// act shows one of its [`words`](super::words): in 10 of 87 sentences of counsellors (the examples in the script's
/// `therapist_prompts.csv`) there is one, and people move their hands in 16% of their answers (Holler, Kendrick,
/// Levinson 2017).
pub fn of_sentence(
    act: Option<Meant>,
    language: Language,
    text: &str,
) -> Option<(Meant, Option<usize>)> {
    let closing = |c: char| !c.is_alphanumeric() && c != '?';
    let asks = text.trim_end_matches(closing).ends_with('?');
    match act {
        Some(meant @ (GREET | INTEREST)) => Some((meant, None)),
        _ if asks => Some((PROPOSE, None)),
        Some(meant) => Some((meant, None)),
        None => shown(language, text).map(|(word, kind)| (("imageschema", kind), Some(word))),
    }
}
