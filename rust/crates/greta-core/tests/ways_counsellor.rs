//! The counsellor: a script writes her answers, sentence by sentence.

mod common;

use std::ffi::OsStr;
use std::time::Duration;

use common::made_up::MadeUp;
use common::{VOICE, camille, fake_script, repo};
use greta_core::character::{Character, Language};
use greta_core::draw::RandomDraw;
use greta_core::fml::{Body, Intention, first_sentence, meaning, parse, sentence};
use greta_core::gesture::schedule;
use greta_core::mode::Mode;
use greta_core::planner::plan;
use greta_core::realizer::Realizer;
use greta_core::signals::{Modality, Signal};
use greta_core::speech::ssml_of;
use greta_core::time::TimeRef;
use greta_core::ways::acts::{ACTS, FACING, Meant};
use greta_core::ways::counsellor::{Answer, Counsellor, Settings};
use greta_core::ways::net::Said;
use greta_core::ways::script::{Did, Heard, Script, program};
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};
use tokio::time::timeout;

const PATIENCE: Duration = Duration::from_secs(20);

fn counsellor(language: Language, system_prompt: &str) -> Counsellor {
    let settings = Settings {
        system_prompt: system_prompt.into(),
        ..Settings::default()
    };
    Counsellor::new(language, settings, false)
}

/// What the script gets for `text`.
fn asked(text: &str) -> String {
    let line = counsellor(Language::Fr, "").ask(text).unwrap();
    line.into_iter().map(char::from).collect()
}

#[test]
fn the_request_is_javas() {
    let expected =
        "Online#SEP#FR#SEP#Baseline#SEP#Resistant#SEP#Drinking#SEP#Je suis fatigué#SEP#\n";
    assert_eq!(asked("Je suis fatigué"), expected);
    let settings = Settings {
        condition: "RL".into(),
        user_type: "Open".into(),
        theme: "Sport".into(),
        system_prompt: "Be\nkind".into(),
    };
    let mut english = Counsellor::new(Language::En, settings, false);
    let line = english.stop();
    let expected = b"Online#SEP#EN#SEP#RL#SEP#Open#SEP#Sport#SEP#STOPCONV#SEP#Be kind\n";
    assert_eq!(line, expected);
}

/// The script reads ISO-8859-1, and a request ends with its line.
#[test]
fn what_the_script_cannot_read_is_replaced() {
    assert!(asked("Mon cœur, 5 €").contains("#SEP#Mon c?ur, 5 ?#SEP#"));
    assert!(asked("un\r\ndeux\ntrois").contains("#SEP#un deux trois#SEP#"));
}

#[test]
fn a_second_question_is_dropped() {
    let mut counsellor = counsellor(Language::Fr, "");
    assert!(counsellor.ask("  ").is_err());
    assert!(counsellor.ask("un").is_ok());
    assert!(counsellor.ask("deux").is_err());
    counsellor.read("START:Oui.");
    assert!(counsellor.ask("trois").is_err());
    counsellor.read("STOP");
    assert!(counsellor.ask("quatre").is_ok());
    // To stop does not wait, and is a question too.
    counsellor.stop();
    assert!(counsellor.ask("cinq").is_err());
}

/// Two answers are on their way then, and only the second one counts.
#[test]
fn an_answer_can_be_interrupted() {
    let mut counsellor = counsellor(Language::Fr, "");
    counsellor.ask("un").unwrap();
    counsellor.read("START:Déjà dit.");
    let line = counsellor.interrupt("Déjà dit.", false);
    assert_eq!(line.unwrap(), b"INTERRUPTED#SEP#D\xe9j\xe0 dit.\n");
    assert!(counsellor.ask("deux").is_ok());
    assert!(counsellor.ask("trois").is_err());
    for late in ["Trop tard.", "START:Trop tard.", "STOP"] {
        assert_eq!(counsellor.read(late), Answer::Nothing, "{late}");
    }
    assert_eq!(counsellor.read("START:Oui."), said(true, "Oui."));
    assert_eq!(counsellor.read("STOP"), Answer::End);
    // Nothing is written any more. What was not said is told, and nothing if all was.
    assert_eq!(counsellor.interrupt("Oui.", false), None);
    let line = counsellor.interrupt("", true);
    assert_eq!(line.unwrap(), b"INTERRUPTED#SEP#\n");
}

#[test]
fn the_script_can_end_while_an_interrupted_answer_is_written() {
    let mut counsellor = counsellor(Language::Fr, "");
    counsellor.ask("un").unwrap();
    counsellor.interrupt("", true).unwrap();
    assert!(!counsellor.ended(), "nobody waits for it");
    counsellor.ask("deux").unwrap();
    counsellor.interrupt("", true).unwrap();
    counsellor.ask("trois").unwrap();
    assert!(counsellor.ended());
    assert_eq!(counsellor.read("START:Oui."), said(true, "Oui."));
}

#[test]
fn the_answer_ends_with_the_script() {
    let mut counsellor = counsellor(Language::Fr, "");
    counsellor.ask("un").unwrap();
    counsellor.ended();
    assert!(counsellor.ask("deux").is_ok());
}

fn read(line: &str) -> Answer {
    counsellor(Language::Fr, "").read(line)
}

fn said(first: bool, text: &str) -> Answer {
    let text = text.to_string();
    let meant = None;
    Answer::Sentence { first, text, meant }
}

#[test]
fn only_a_line_of_its_own_ends_an_answer() {
    assert_eq!(read("STOP"), Answer::End);
    assert_eq!(read("STOP "), Answer::End);
    assert_eq!(read("il a dit STOP."), said(false, "il a dit STOP."));
    assert_eq!(read("START:Il faut STOP"), said(true, "Il faut STOP"));
}

#[test]
fn what_it_prints_is_said_sentence_by_sentence() {
    assert_eq!(read("START:Bonjour. "), said(true, "Bonjour. "));
    assert_eq!(read("Ça va ?"), said(false, "Ça va ?"));
    for line in ["", " ", "a", "START:", "START: ", "   "] {
        assert_eq!(read(line), Answer::Nothing, "{line:?}");
    }
}

#[test]
fn diagnostics_are_not_spoken() {
    for line in [
        "[MICounselorIncrementalDA] stream attempt 1 failed: Timeout: x",
        "DA_Server encountered an error: x",
        "DA_Server closed",
        "Error in client connection: x",
    ] {
        assert_eq!(read(line), Answer::Log(line.into()));
    }
}

const PROPOSE: Meant = ("performative", "propose");
const SUGGEST: Meant = ("performative", "suggest");
const GREET: Meant = ("performative", "greet");

/// One whose sentences have a meaning.
fn with_acts() -> Counsellor {
    Counsellor::new(Language::Fr, Settings::default(), true)
}

/// What the sentence in `line` shows, and on which of its words.
fn shows(counsellor: &mut Counsellor, line: &str) -> Option<(Meant, Option<usize>)> {
    match counsellor.read(line) {
        Answer::Sentence { meant, .. } => meant,
        other => panic!("{line:?}: {other:?}"),
    }
}

/// What the sentence in `line` is for.
fn meant(counsellor: &mut Counsellor, line: &str) -> Option<Meant> {
    shows(counsellor, line).map(|(meant, word)| {
        assert_eq!(word, None, "{line:?}");
        meant
    })
}

/// Every intention that all of a sentence can get.
fn meanings() -> Vec<Meant> {
    let acts = ACTS.iter().filter_map(|&(_, meant)| meant);
    let mut all: Vec<Meant> = acts.chain([PROPOSE]).collect();
    all.sort_unstable();
    all.dedup();
    all
}

#[test]
fn every_act_of_the_script_is_known() {
    let file = repo().join("bin/Common/Data/LLM/MICounselorRL/RL_client.py");
    let script = std::fs::read_to_string(file).unwrap();
    let (_, list) = script.split_once("self.agent_da_en = [").unwrap();
    let (list, _) = list.split_once(']').unwrap();
    let labels: Vec<&str> = list.split('"').skip(1).step_by(2).collect();
    let known: Vec<&str> = ACTS.iter().map(|&(label, _)| label).collect();
    assert_eq!(known, [labels.as_slice(), &["Baseline"]].concat());
}

/// With their feelings, and to greet them.
#[test]
fn she_looks_at_the_user_for_some_acts() {
    for (label, _) in ACTS {
        let line = format!("ACT:{label}");
        let expected = match FACING.contains(&label) {
            true => Answer::Nothing,
            false => Answer::Thinks,
        };
        assert_eq!(with_acts().begins_early().read(&line), expected, "{label}");
        assert_eq!(with_acts().read(&line), Answer::Nothing, "{label}");
    }
    let labels: Vec<&str> = ACTS.iter().map(|&(label, _)| label).collect();
    assert!(FACING.iter().all(|facing| labels.contains(facing)));
    let unknown = with_acts().begins_early().read("ACT:Dance");
    assert!(matches!(unknown, Answer::Log(_)), "{unknown:?}");
}

#[test]
fn every_meaning_is_in_the_lexicon() {
    let default = "Common/Data/characters/default.ini";
    let default = Character::load(&repo().join("bin"), default.as_ref()).unwrap();
    for character in [camille(), default] {
        for (name, kind) in meanings() {
            assert!(character.lexicon.get(name, kind).is_some(), "{name}-{kind}");
        }
    }
}

#[test]
fn a_sentence_has_the_act_of_its_turn() {
    let mut counsellor = with_acts();
    assert_eq!(counsellor.read("ACT:Give Solution"), Answer::Nothing);
    for line in ["START:Un.", "Deux.", "Trois."] {
        assert_eq!(meant(&mut counsellor, line), Some(SUGGEST), "{line:?}");
    }
}

/// The act is chosen before the turn is written: "I understand. What would you change first?" is one act of sympathy.
#[test]
fn a_question_is_a_question_whatever_the_act_of_its_turn() {
    let own = ["Ask about current Emotions", "Greeting or Closing"];
    for &(act, of_turn) in ACTS.iter().filter(|(act, _)| !own.contains(act)) {
        let mut counsellor = with_acts();
        assert_eq!(counsellor.read(&format!("ACT:{act}")), Answer::Nothing);
        assert_eq!(meant(&mut counsellor, "Et vous ?"), Some(PROPOSE), "{act}");
        if let Some(of_turn) = of_turn {
            assert_eq!(meant(&mut counsellor, "Oui."), Some(of_turn), "{act}");
        }
    }
}

/// This act is itself a question, and has a movement of its own.
#[test]
fn a_question_about_emotions_keeps_its_act() {
    let mut counsellor = with_acts();
    assert_eq!(
        counsellor.read("ACT:Ask about current Emotions"),
        Answer::Nothing
    );
    for line in ["START:Comment vous sentez-vous ?", "Dites-moi."] {
        let interest = Some(("backchannel", "interest"));
        assert_eq!(meant(&mut counsellor, line), interest, "{line:?}");
    }
}

/// A turn that reflects can end with a question, and without the condition `RL` there is no act.
#[test]
fn a_question_proposes() {
    for act in [None, Some("ACT:Reflection"), Some("ACT:Baseline")] {
        let mut counsellor = with_acts();
        if let Some(act) = act {
            assert_eq!(counsellor.read(act), Answer::Nothing);
        }
        for line in ["START:Et vous ?", "Et vous ? ", "« And you? »", "Ah ?!"] {
            assert_eq!(meant(&mut counsellor, line), Some(PROPOSE), "{line:?}");
        }
    }
}

/// Where the act does not say what a sentence is for, a statement shows one of its words, or nothing.
#[test]
fn a_statement_shows_its_word() {
    let down = Some((("imageschema", "down"), Some(5)));
    for act in [None, Some("ACT:Reflection"), Some("ACT:Baseline")] {
        let mut counsellor = with_acts();
        if let Some(act) = act {
            assert_eq!(counsellor.read(act), Answer::Nothing);
        }
        let first = "START:Vous avez réussi à réduire.";
        assert_eq!(shows(&mut counsellor, first), down, "{act:?}");
        assert_eq!(shows(&mut counsellor, "Je vous écoute."), None, "{act:?}");
        let second = "Vous pouvez encore bien réduire. ";
        assert_eq!(shows(&mut counsellor, second), down, "{act:?}");
    }
    let mut english = Counsellor::new(Language::En, Settings::default(), true);
    let next = Some((("imageschema", "right"), Some(4)));
    assert_eq!(shows(&mut english, "See you then next time."), next);
}

/// One movement of the hands for a sentence: that of the question, or of the act.
#[test]
fn a_word_does_not_replace_what_the_sentence_is_for() {
    let mut counsellor = with_acts();
    let asks = meant(&mut counsellor, "Voulez-vous vraiment bien réduire ?");
    assert_eq!(asks, Some(PROPOSE));
    counsellor.read("ACT:Give Solution");
    let suggests = meant(&mut counsellor, "Vous pourriez aussi réduire.");
    assert_eq!(suggests, Some(SUGGEST));
}

/// Not with each sentence of a greeting, and not again for the goodbye that the script adds to an answer that closes.
#[test]
fn she_waves_once() {
    let mut counsellor = with_acts();
    counsellor.read("ACT:Greeting or Closing");
    assert_eq!(meant(&mut counsellor, "Bonjour."), Some(GREET));
    assert_eq!(meant(&mut counsellor, "Et vous ?"), Some(PROPOSE));
    counsellor.read("ACT:Greeting or Closing");
    assert_eq!(meant(&mut counsellor, "Et vous ?"), Some(PROPOSE));
    // The next answer can wave again.
    counsellor.read("STOP");
    counsellor.read("ACT:Greeting or Closing");
    assert_eq!(meant(&mut counsellor, "Au revoir ?"), Some(GREET));
}

/// The goodbye after an answer with another act.
#[test]
fn the_next_act_replaces_the_one_before() {
    let mut counsellor = with_acts();
    counsellor.read("ACT:Give Solution");
    assert_eq!(meant(&mut counsellor, "START:Un."), Some(SUGGEST));
    counsellor.read("ACT:Greeting or Closing");
    assert_eq!(meant(&mut counsellor, "Au revoir."), Some(GREET));
    assert_eq!(meant(&mut counsellor, "Et vous ?"), Some(PROPOSE));
}

#[test]
fn an_act_ends_with_its_answer() {
    let mut counsellor = with_acts();
    counsellor.read("ACT:Give Solution");
    counsellor.read("STOP");
    assert_eq!(meant(&mut counsellor, "START:Et vous ?"), Some(PROPOSE));
    // Or with the script.
    counsellor.read("ACT:Give Solution");
    counsellor.ended();
    assert_eq!(meant(&mut counsellor, "START:Et vous ?"), Some(PROPOSE));
}

#[test]
fn an_unknown_act_is_told_and_not_spoken() {
    let mut counsellor = with_acts();
    counsellor.read("ACT:Give Solution");
    let told = Answer::Log("no such dialogue act: \"Dance\"".into());
    assert_eq!(counsellor.read("ACT:Dance"), told);
    assert_eq!(meant(&mut counsellor, "Et vous ?"), Some(PROPOSE));
}

#[test]
fn without_the_option_nothing_is_meant() {
    let mut counsellor = counsellor(Language::Fr, "");
    for _ in 0..2 {
        for line in ["Et vous ?", "Vous avez réussi à réduire."] {
            assert_eq!(shows(&mut counsellor, line), None, "{line:?}");
        }
        assert_eq!(counsellor.read("ACT:Give Solution"), Answer::Nothing);
    }
}

/// The document that `LLMFrame.TextToFML` writes for a sentence.
fn document(text: &str) -> String {
    let mut words: Vec<&str> = text.split(' ').collect();
    while words.last() == Some(&"") {
        words.pop();
    }
    let marked = words.iter().enumerate();
    let marked = marked.map(|(i, word)| format!("\n<tm id=\"tm{}\"/>{word}", i + 1));
    let (marked, last) = (marked.collect::<String>(), words.len() + 1);
    format!(
        "<fml-apml>\n<bml>\n<speech id=\"s1\" language=\"english\" start=\"0.0\" text=\"\" type=\"SAPI4\" \
         voice=\"marytts\" xmlns=\"\">\n<description level=\"1\" type=\"gretabml\"><reference>tmp/from-fml-apml.pho\
         </reference></description>{marked}\n<tm id=\"tm{last}\"/>\n\
         <boundary id=\"b1\" type=\"LL\" start=\"s1:tm1\" end=\"s1:tm{last}\"/>\n</speech>\n</bml>\n\
         <fml>\n</fml>\n</fml-apml>"
    )
}

#[test]
fn a_sentence_is_as_its_document() {
    for text in [
        "Bonjour.",
        "Comment allez-vous aujourd'hui ?",
        "two  spaces",
        " at the start",
        "at the end  ",
        "a\ttab",
    ] {
        assert_eq!(sentence(text), parse(&document(text)).unwrap(), "{text:?}");
    }
}

/// The user waits for its first word, before which Java pauses for half a second as in every sentence.
#[test]
fn the_first_sentence_begins_at_once() {
    let text = "Ça va ?";
    let first = first_sentence(text);
    let Body::Speech(speech) = &first[0].body else {
        panic!("{first:?}");
    };
    let ssml = ssml_of(speech);
    let (_, said) = ssml.split_once("rate=\"0.0%\">").unwrap();
    assert_eq!(
        said,
        " <mark name=\"tm1\"/>Ça <mark name=\"tm2\"/>va <mark name=\"tm3\"/>? <mark name=\"tm4\"/> \
         <mark name=\"end\"/></prosody></speak>"
    );
    // What the planner moves her head for is still there.
    assert_eq!(first[1..], sentence(text)[1..]);
}

/// The two ways in which a text becomes a sentence.
const SENTENCES: [fn(&str) -> Vec<Intention>; 2] = [first_sentence, sentence];

/// Ten words.
const LONG: &str = "Vous pourriez commencer par un soir par semaine et voir.";

fn at(marker: usize, offset: f64) -> TimeRef {
    let target = format!("s1:tm{marker}");
    TimeRef::Sync { target, offset }
}

/// The hands need half a second to come up, and go down before the last word; a face or a nod begins with the first.
#[test]
fn a_meaning_is_one_more_intention() {
    let joy = ("emotion", "small_joy");
    for make in SENTENCES {
        for (text, meant, from, to, importance) in [
            (LONG, SUGGEST, at(1, 0.5), at(8, 0.0), 0.0),
            (LONG, joy, at(1, 0.0), at(11, 0.0), 0.0),
            ("Je suis là.", SUGGEST, at(1, 0.5), at(3, 0.0), 0.0),
            ("Je suis là.", joy, at(1, 0.0), at(4, 0.0), 0.0),
            ("Oui.", SUGGEST, at(1, 0.5), at(2, 0.0), 0.0),
            ("Oui.", joy, at(1, 0.0), at(2, 0.0), 0.0),
            ("Oui.", GREET, at(1, 0.5), at(2, 0.0), 1.0),
        ] {
            let all = meaning(make(text), meant, None);
            let (last, before) = all.split_last().unwrap();
            assert_eq!(before, make(text), "{text}");
            let expected = Intention {
                id: "i1".into(),
                name: meant.0.into(),
                kind: meant.1.into(),
                start: from,
                end: to,
                importance,
                target: None,
                body: Body::Basic,
            };
            assert_eq!(*last, expected, "{text}");
        }
    }
}

fn planned(sentence: Vec<Intention>, character: &Character, seed: u64) -> Vec<Signal> {
    let mut draw = RandomDraw::new(seed);
    let voice = &mut MadeUp::default();
    plan(sentence, character, VOICE, voice, &mut draw).unwrap()
}

#[test]
fn the_hands_come_up_in_time_and_go_down_early() {
    let camille = camille();
    let mut gestures = 0;
    for make in SENTENCES {
        for seed in 0..100 {
            let signals = planned(meaning(make(LONG), SUGGEST, None), &camille, seed);
            let spoken = signals.iter().find_map(|signal| signal.audio.as_ref());
            let marks = &spoken.unwrap().marks;
            let last_word = marks.iter().find(|mark| mark.0 == "tm10").unwrap().1;
            for signal in &signals {
                if signal.modality != Modality::Gesture {
                    continue;
                }
                let times = schedule(signal, &camille.libraries.gestuary)
                    .unwrap()
                    .unwrap();
                assert!(times.start > 0.0, "seed {seed}: {times:?}");
                assert!(times.relax <= last_word, "seed {seed}: {times:?}");
                gestures += 1;
            }
        }
    }
    assert!(gestures > 0);
}

/// She shows a word while she says it: her hands are up when it begins. They stay for two more words at most.
#[test]
fn a_gesture_is_on_its_word() {
    let camille = camille();
    let last = LONG.split(' ').count();
    for make in SENTENCES {
        for (word, seed) in (3..=last).flat_map(|word| (0..30).map(move |seed| (word, seed))) {
            let sentence = meaning(make(LONG), ("imageschema", "down"), Some(word));
            let signals = planned(sentence, &camille, seed);
            let spoken = signals.iter().find_map(|signal| signal.audio.as_ref());
            let marks = &spoken.unwrap().marks;
            let begins = |word: usize| {
                let mark = format!("tm{word}");
                marks.iter().find(|(name, _)| *name == mark).unwrap().1
            };
            let hands = signals.iter().filter(|it| it.modality == Modality::Gesture);
            let hands: Vec<_> = hands.filter(|it| it.id.starts_with("i1")).collect();
            let [down] = hands[..] else {
                panic!("word {word}, seed {seed}: {hands:?}");
            };
            assert!(down.lexeme.starts_with("imageschema=DOWN_Ges_"));
            let times = schedule(down, &camille.libraries.gestuary);
            let times = times.unwrap().unwrap();
            let until = begins((word + 3).min(last + 1));
            assert_eq!(
                (times.ready, times.relax),
                (begins(word), until),
                "word {word}"
            );
            assert!(times.start > 0.0, "word {word}, seed {seed}: {times:?}");
        }
    }
}

/// The small faces of the lexicon have half the strength of these, and could not be seen in the window.
#[test]
fn sympathy_and_praise_have_a_clear_face() {
    let camille = camille();
    for (act, face) in [
        ("Empathic Reaction", "faceexp=sadness"),
        ("Progress Acknowledgment", "faceexp=joy"),
    ] {
        let known = ACTS.iter().find(|(name, _)| *name == act).unwrap();
        for seed in 0..100 {
            let signals = planned(
                meaning(sentence(LONG), known.1.unwrap(), None),
                &camille,
                seed,
            );
            let faces = signals.iter().filter(|it| it.modality == Modality::Face);
            let faces: Vec<_> = faces.filter(|it| it.id.starts_with("i1")).collect();
            assert!(
                matches!(faces[..], [one] if one.lexeme == face),
                "{act}, seed {seed}: {faces:?}"
            );
        }
    }
}

/// Some sets of the lexicon name gestures and faces that she does not have.
#[test]
fn every_act_can_be_seen() {
    let camille = camille();
    let libraries = &camille.libraries;
    for meant in meanings() {
        let (mut seen, mut hands) = (false, false);
        for seed in 0..100 {
            let signals = planned(meaning(sentence(LONG), meant, None), &camille, seed);
            for signal in signals.iter().filter(|signal| signal.id.starts_with("i1")) {
                match signal.modality {
                    Modality::Gesture => {
                        hands |= schedule(signal, &libraries.gestuary).unwrap().is_some();
                    }
                    Modality::Face => seen |= libraries.faces.get(&signal.lexeme).is_some(),
                    Modality::Head => seen = true,
                    _ => {}
                }
            }
        }
        assert!(seen || hands, "{meant:?}");
        assert_eq!(hands, meant.0 == "performative", "{meant:?}");
    }
}

#[test]
fn the_shortest_sentences_are_spoken() {
    let camille = camille();
    let libraries = &camille.libraries;
    for (text, meant) in ["Oui.", "Oui ?", "...", "a  b"]
        .iter()
        .flat_map(|text| meanings().into_iter().map(move |meant| (text, meant)))
    {
        for make in SENTENCES {
            for seed in 0..20 {
                let signals = planned(meaning(make(text), meant, None), &camille, seed);
                let sounds = signals.iter().filter(|signal| signal.audio.is_some());
                assert_eq!(sounds.count(), 1, "{text:?} {meant:?}");
                let mut realizer = Realizer::new(0.0, libraries.clone());
                let realized = realizer.compose(&signals, Mode::Append, 0.0, 0.0);
                assert!(realized.is_ok(), "{text:?} {meant:?}: {realized:?}");
            }
        }
    }
}

/// What a language model writes must not break the voice's document, in which Java takes `<` for a tag.
#[test]
fn any_text_is_spoken() {
    for (text, spoken) in [
        ("R&D & moi", "R&D & moi"),
        ("un <b>gros</b> mot", "un b gros /b mot"),
        ("3 < 4 > 2", "3 4 2"),
        ("\"été\", 'œuf' \u{1F600}", "\"été\", 'œuf' \u{1F600}"),
        ("et #!hop!# là", "et hop là"),
        ("&amp; <mark name=\"x\"/>", "&amp; mark name=\"x\"/"),
    ] {
        let intentions = sentence(text);
        let Body::Speech(speech) = &intentions[0].body else {
            panic!("{intentions:?}");
        };
        let ssml = ssml_of(speech);
        let document = roxmltree::Document::parse(ssml.trim()).unwrap();
        let texts = document.descendants().filter(|node| node.is_text());
        let texts: String = texts.filter_map(|node| node.text()).collect();
        let words: Vec<&str> = texts.split_whitespace().collect();
        assert_eq!(words.join(" "), spoken, "{ssml}");
    }
}

/// A script that runs as the core runs it, and what it does.
struct Open {
    script: Script,
    did: UnboundedReceiver<Did>,
}

const COUNSELLOR: &str = "LLM/MICounselorRL/MICounselorIncrementalDA.py";

impl Open {
    async fn new(name: &str) -> Result<Open, String> {
        let (tell, did) = unbounded_channel();
        let name = name.to_string();
        let program = move |port| {
            program(
                "GRETA_X",
                Some(OsStr::new(&name)),
                COUNSELLOR,
                port,
                &repo(),
            )
        };
        let tell = move |did| drop(tell.send(did));
        let script = Script::open("test", 0, program, tell).await?;
        Ok(Open { script, did })
    }

    async fn fake() -> Open {
        Open::new(fake_script().to_str().unwrap()).await.unwrap()
    }

    /// The next thing that matters.
    async fn next(&mut self, now: f64) -> Heard {
        loop {
            let did = timeout(PATIENCE, self.did.recv()).await;
            let did = did.expect("it does nothing").unwrap();
            match self.script.handle(did, now) {
                Heard::Nothing => {}
                heard => return heard,
            }
        }
    }

    async fn line(&mut self, now: f64) -> String {
        match self.next(now).await {
            Heard::Line(line) => line,
            other => panic!("{other:?}"),
        }
    }
}

/// It starts with the core; what it is asked meanwhile is sent once it has connected.
#[tokio::test]
async fn a_request_waits_for_the_script() {
    let mut open = Open::fake().await;
    assert!(open.script.send(b"one\n".to_vec(), 0.0));
    assert!(open.script.send(b"two\n".to_vec(), 0.0));
    assert_eq!(open.next(0.0).await, Heard::Came);
    assert_eq!([open.line(0.0).await, open.line(0.0).await], ["one", "two"]);
    assert!(open.script.send(b"three\n".to_vec(), 0.0));
    assert_eq!(open.line(0.0).await, "three");
}

/// ISO-8859-1 on its port, UTF-8 on its output, on every system.
#[tokio::test]
async fn accents_survive() {
    let mut open = Open::fake().await;
    assert!(
        open.script
            .send(b"\xe9t\xe9 \xab \xe7a \xbb\n".to_vec(), 0.0)
    );
    assert_eq!(open.next(0.0).await, Heard::Came);
    assert_eq!(open.line(0.0).await, "été « ça »");
}

/// By the next request, but not before 5 s after its last start.
#[tokio::test]
async fn a_script_that_ends_is_started_again() {
    let mut open = Open::fake().await;
    assert_eq!(open.next(1.0).await, Heard::Came);
    assert!(open.script.send(b"exit\n".to_vec(), 1.0));
    assert_eq!(open.next(1.0).await, Heard::Ended);
    assert_eq!(open.script.next_due(), None);

    assert!(open.script.send(b"one\n".to_vec(), 2.0));
    assert_eq!(open.script.next_due(), Some(5.0));
    assert!(open.script.poll(4.9));
    assert_eq!(open.script.next_due(), Some(5.0));
    assert!(open.script.poll(5.0));
    assert_eq!(open.script.next_due(), None);
    assert_eq!(open.next(5.5).await, Heard::Came);
    assert_eq!(open.line(5.5).await, "one");

    // Long after its start, at once.
    assert!(open.script.send(b"exit\n".to_vec(), 60.0));
    assert_eq!(open.next(60.0).await, Heard::Ended);
    assert!(open.script.send(b"two\n".to_vec(), 60.0));
    assert_eq!(open.script.next_due(), None);
    assert_eq!(open.next(60.0).await, Heard::Came);
    assert_eq!(open.line(60.0).await, "two");
}

/// The end of its output and that of its connection come by two ways, so the second may be told when the next one runs.
#[tokio::test]
async fn a_late_goodbye_does_not_end_the_next_script() {
    let mut open = Open::fake().await;
    assert_eq!(open.next(1.0).await, Heard::Came);
    assert!(open.script.send(b"exit\n".to_vec(), 60.0));
    let (mut left, mut over) = (None, None);
    while left.is_none() || over.is_none() {
        let did = timeout(PATIENCE, open.did.recv()).await;
        match did.expect("it does nothing").unwrap() {
            did @ Did::Port(Said::Left) => left = Some(did),
            did @ Did::Output(None) => over = Some(did),
            other => panic!("{other:?}"),
        }
    }
    assert_eq!(open.script.handle(over.unwrap(), 60.0), Heard::Ended);
    assert!(open.script.send(b"two\n".to_vec(), 60.0));
    assert_eq!(open.script.handle(left.unwrap(), 60.0), Heard::Nothing);
    assert_eq!(open.next(60.0).await, Heard::Came);
    assert_eq!(open.line(60.0).await, "two");
    assert!(open.script.send(b"three\n".to_vec(), 60.0));
    assert_eq!(open.line(60.0).await, "three");
}

/// What was asked of a script that ends before it connects is lost, or it would be started for it again and again.
#[cfg(unix)]
#[tokio::test]
async fn a_script_that_never_connects_is_given_up() {
    let mut open = Open::new("true").await.unwrap();
    assert!(open.script.send(b"one\n".to_vec(), 0.0));
    assert_eq!(open.next(1.0).await, Heard::Ended);
    assert_eq!(open.script.next_due(), None);
}

#[tokio::test]
async fn a_python_that_is_not_there_is_named() {
    let error = Open::new("no-such-python").await.err().unwrap();
    assert!(error.contains("no-such-python"), "{error}");
}

#[test]
fn the_variable_names_a_python() {
    let of = |value: Option<&str>| {
        program(
            "GRETA_X",
            value.map(OsStr::new),
            COUNSELLOR,
            4000,
            "/g".as_ref(),
        )
    };
    let named = of(Some("python3")).unwrap();
    assert_eq!(named.path, "python3".as_ref() as &std::path::Path);
    let folder = std::path::Path::new("/g/bin/Common/Data/LLM/MICounselorRL");
    assert_eq!(named.dir, folder);
    let script = folder.join("MICounselorIncrementalDA.py");
    let [unbuffered, file, port] = named.args.as_slice() else {
        panic!("{named:?}");
    };
    assert_eq!((unbuffered, port), (&"-u".into(), &"4000".into()));
    assert_eq!(std::path::Path::new(file), script);
    assert_eq!(named.env, [("PYTHONIOENCODING".into(), "utf-8".into())]);
    let relative = of(Some("envs/a/python")).unwrap().path;
    assert_eq!(relative, std::path::Path::new("/g/envs/a/python"));
    for nothing in [None, Some("")] {
        let error = of(nothing).unwrap_err();
        assert!(error.contains("GRETA_X"), "{error}");
    }
}
