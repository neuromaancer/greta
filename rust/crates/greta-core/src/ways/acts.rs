//! What a sentence of the counsellor is for: from the dialogue act that its script chose, and from its text. The table
//! follows Pelachaud and Poggi 1998 (a performative has its signals) where they say something, else judgement.

use crate::draw::RandomDraw;

/// The name and the type of an intention of the lexicon.
pub type Meant = (&'static str, &'static str);

const INFORM: Meant = ("performative", "inform");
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

/// How many statements have a meaning that shows. People move their hands in 16% of their answers and 30% of their
/// questions (Holler, Kendrick, Levinson 2017).
const STATEMENTS: f64 = 1.0 / 3.0;

/// What `text` is for in a turn with `act`; `None` if that does not show. The act is chosen before the turn is written,
/// so a question asks whatever the act is. Draws only for a statement without an act.
pub fn of_sentence(act: Option<Meant>, text: &str, draw: &mut RandomDraw) -> Option<Meant> {
    let closing = |c: char| !c.is_alphanumeric() && c != '?';
    let asks = text.trim_end_matches(closing).ends_with('?');
    match act {
        Some(GREET | INTEREST) => act,
        _ if asks => Some(PROPOSE),
        Some(_) => act,
        None => (draw.next_uniform() < STATEMENTS).then_some(INFORM),
    }
}
