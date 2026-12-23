//! The words of a sentence that her hands can show.

mod common;

use common::camille;
use greta_core::character::Language::{self, En, Fr};
use greta_core::fml::{Body, SpeechPart, sentence};

use greta_core::ways::words::{TABLES, shown};

#[test]
fn a_word_shows_what_it_means() {
    for (language, text, expected) in [
        (
            Fr,
            "Vous avez réussi à réduire votre consommation.",
            (5, "down"),
        ),
        (
            Fr,
            "Vous aimeriez changer, mais c'est dur.",
            (4, "contrast"),
        ),
        (Fr, "Nous parlerons de l'avenir.", (4, "right")),
        (Fr, "Nous parlerons de L’AVENIR !", (4, "right")),
        (Fr, "Vous buvez « moins » maintenant.", (4, "small")),
        (Fr, "Vous buvez de plus en plus.", (3, "big")),
        (En, "You want to change, but it is hard.", (5, "contrast")),
        (En, "You drank a lot last week.", (5, "left")),
    ] {
        assert_eq!(shown(language, text), Some(expected), "{text}");
    }
}

/// One gesture for a sentence.
#[test]
fn the_first_of_two_words_shows() {
    let text = "Vous pouvez augmenter ou réduire.";
    assert_eq!(shown(Fr, text), Some((3, "up")));
}

/// Her hands need half a second to come up; the third word of the recorded sentences begins after 0.50 s or later.
#[test]
fn the_first_two_words_come_too_early() {
    assert_eq!(shown(Fr, "Réduire, réduire, voilà."), None);
    assert_eq!(shown(Fr, "Mais vous pouvez réduire."), Some((4, "down")));
}

/// The same word in another sense, and words that only contain one.
#[test]
fn a_word_with_another_sense_shows_nothing() {
    for text in [
        "Vous buvez au moins trois verres.",
        "Je mange en même temps que vous.",
        "Vous ne buvez plus du tout.",
        "Ce n'est pas grand-chose.",
        "On avance ainsi petit à petit.",
        "Il est là-bas.",
        "",
        " ",
        "?",
    ] {
        assert_eq!(shown(Fr, text), None, "{text:?}");
    }
    assert_eq!(shown(En, "It has been fine so far."), None);
}

/// A word of one language is not looked for in the other: "but" is a goal in French.
#[test]
fn each_language_has_its_words() {
    assert_eq!(shown(Fr, "Vous avez un but précis."), None);
    assert_eq!(shown(En, "This has mais in it."), None);
}

/// The number is that of the marker before the word, also where `sentence` leaves out or adds something.
#[test]
fn a_word_has_the_number_of_its_marker() {
    for text in [
        "Vous pouvez réduire un peu.",
        "Vous  pouvez   réduire un peu.",
        " Vous pouvez réduire un peu. ",
        "Vous <b>pouvez</b> réduire un peu.",
        "Vous#!pouvez!#réduire un peu.",
        "Vous pouvez bien aussi\tréduire un peu.",
    ] {
        let (word, _) = shown(Fr, text).unwrap();
        let Body::Speech(speech) = &sentence(text)[0].body else {
            panic!("{text:?}");
        };
        let marker = SpeechPart::Mark(format!("tm{word}"));
        let mut after = speech.parts.iter().skip_while(|&part| *part != marker);
        let said = after.find_map(|part| match part {
            SpeechPart::Text(said) => Some(said.trim()),
            _ => None,
        });
        assert!(said.unwrap().ends_with("réduire"), "{text:?}: {said:?}");
    }
}

/// A gesture that her library does not have is left out without a word: `NEAR` has none for the right hand.
#[test]
fn she_has_every_gesture_of_the_tables() {
    let camille = camille();
    for (_, table) in TABLES {
        for (kind, _) in table.iter().filter(|(kind, _)| !kind.is_empty()) {
            let set = camille.lexicon.get("imageschema", kind);
            let set = set.unwrap_or_else(|| panic!("{kind} is not in the lexicon"));
            for item in &set.signals {
                for shape in &item.shapes {
                    let gesture = camille.libraries.gestuary.get(&shape.name);
                    assert!(gesture.is_some(), "{}", shape.name);
                }
            }
        }
    }
}

/// They are found as they are written there, and by one entry only.
#[test]
fn the_tables_are_in_order() {
    for (language, table) in TABLES {
        let all = table.iter().flat_map(|(_, words)| words.split(", "));
        let mut all: Vec<&str> = all.collect();
        for words in &all {
            let plain = |c: char| c.is_alphanumeric() && !c.is_uppercase();
            let mut each = words.split(' ');
            assert!(
                each.all(|word| !word.is_empty() && word.chars().all(plain)),
                "{words:?}"
            );
        }
        let count = all.len();
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), count, "{language:?}: a word is there twice");
    }
}

#[test]
fn both_languages_have_a_table() {
    let languages: Vec<Language> = TABLES.iter().map(|&(language, _)| language).collect();
    assert_eq!(languages, [Fr, En]);
}
