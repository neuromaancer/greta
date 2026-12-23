//! What a sentence of the counsellor is for: from the dialogue act that its script chose, or from its text. The table
//! follows Pelachaud and Poggi 1998 (a performative has its signals) where they say something, else judgement.

use crate::draw::RandomDraw;

/// The name and the type of an intention of the lexicon.
pub type Meant = (&'static str, &'static str);

const INFORM: Meant = ("performative", "inform");
const PROPOSE: Meant = ("performative", "propose");
const SUGGEST: Meant = ("performative", "suggest");
/// For one sentence of an answer only.
pub const GREET: Meant = ("performative", "greet");

/// The script's labels in its order (`RL_client.agent_da_en`), then its word for no act. `None` where the text of each
/// sentence decides: a turn has one act there, but says several things.
pub const ACTS: [(&str, Option<Meant>); 15] = [
    ("Reflection", None),
    ("Ask for Information", None),
    ("Invite to Shift Outlook", Some(SUGGEST)),
    (
        "Ask about current Emotions",
        Some(("backchannel", "interest")),
    ),
    ("Give Solution", Some(SUGGEST)),
    ("Planning with the Patient", Some(PROPOSE)),
    ("Experience Normalization", None),
    ("Medical Education", None),
    ("Greeting or Closing", Some(GREET)),
    ("Backchannel", Some(("backchannel", "agreement"))),
    ("Ask for Consent", None),
    ("Progress Acknowledgment", Some(("emotion", "small_joy"))),
    ("Empathic Reaction", Some(("emotion", "small_sadness"))),
    ("Unknown", None),
    ("Baseline", None),
];

/// How many statements have a meaning that shows. People move their hands in 16% of their answers and 30% of their
/// questions (Holler, Kendrick, Levinson 2017).
const STATEMENTS: f64 = 1.0 / 3.0;

/// What `text` alone says that it is for; `None` if that does not show. Draws for a statement only.
pub fn of_text(text: &str, draw: &mut RandomDraw) -> Option<Meant> {
    let closing = |c: char| !c.is_alphanumeric() && c != '?';
    if text.trim_end_matches(closing).ends_with('?') {
        return Some(PROPOSE);
    }
    (draw.next_uniform() < STATEMENTS).then_some(INFORM)
}
