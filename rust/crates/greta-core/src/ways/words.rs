//! The words of a sentence that her hands can show: "reduce" goes down, "but" goes to the other side.
//!
//! The words come from the lists of Java's Meaning Miner (`imageschemaSynset.xml`, `lemma_trans_dict_en2fr.csv`), which
//! give a meaning of WordNet its image schema. Here a word is found as it is written, without a parser and without a
//! process for each sentence, so the tables have the forms of a word and leave out:
//! - words with many meanings (`plus` is also "no longer", `avant` mostly "before");
//! - translations that miss the meaning (`rien` for "left", `juste` for "right", `plan` for "plane"); for "small" there
//!   was only the noun `petitesse`, here it is `petit`;
//! - `near`, whose gesture for the right hand Camille does not have.

use crate::character::Language;
use crate::fml::words;

/// The type of an `imageschema` of the lexicon, and the words that mean it, as they are compared: in small letters, and
/// without the signs around them and the apostrophe within. No type: these words mean something else than the words in
/// them.
type Table = [(&'static str, &'static str)];

pub const TABLES: [(Language, &Table); 2] = [(Language::Fr, &FRENCH), (Language::En, &ENGLISH)];

const FRENCH: [(&str, &str); 20] = [
    (
        "",
        "au moins, à moins, du moins, plus ou moins, petit à petit, petit déjeuner, petits déjeuners, en même temps, \
         de temps en temps, tout le temps",
    ),
    (
        "up",
        "améliorer, améliorez, améliore, améliorent, amélioré, améliorée, augmenter, augmentez, augmente, augmentent, \
         augmenté, augmentée, monter, montez, monte, montent, monté, lever, levez, élever, élevé, élevée, élevés, \
         élevées, réveiller, réveillez, réveille, en haut",
    ),
    (
        "down",
        "réduire, réduisez, réduit, réduite, réduits, réduis, réduisant, diminuer, diminuez, diminue, diminuent, \
         diminué, baisser, baissez, baisse, baissent, baissé, descendre, descendez, descend, descendu, bas, basse, \
         faible, faibles, inférieur, inférieure",
    ),
    (
        "big",
        "augmentation, hausse, croissance, grand, grande, grands, grandes, ajouter, ajoutez, ajoute, ajouté, \
         de plus en plus, beaucoup plus",
    ),
    (
        "small",
        "moins, de moins en moins, réduction, diminution, petit, petite, petits, petites",
    ),
    (
        "left",
        "gauche, dernier, dernière, derniers, dernières, le passé, du passé, au passé",
    ),
    (
        "right",
        "droite, prochain, prochaine, prochains, prochaines, avenir, futur, future, futurs, futures",
    ),
    (
        "front",
        "devant, en avant, de l avant, en face, face à, communiquer",
    ),
    ("back", "arrière, derrière, retourner, retournez"),
    ("far", "loin, distance"),
    ("interval", "durée, longueur, temps"),
    ("container", "contenir, contient, contiennent"),
    ("in", "entrer, entrez, dedans, intérieur"),
    (
        "out",
        "dehors, sortir, sortez, sorti, sortie, sorties, enlever, enlevez, extérieur",
    ),
    (
        "full",
        "plein, pleine, pleins, pleines, pleinement, remplir, rempli, remplie",
    ),
    ("empty", "vide, vides, vider"),
    (
        "enablement",
        "aide, aides, aider, aidez, aidé, soutien, soutenir, soutenez, soutient, soutenu, appui, permettre, permet, \
         permettent, permettra, permettrait, autoriser, accepter, acceptez, accepté",
    ),
    (
        "iteration",
        "répéter, répétez, répète, répétition, reproduire, reproduit, deuxièmement, troisièmement",
    ),
    (
        "contrast",
        "mais, pourtant, cependant, toutefois, néanmoins, sinon, autrement",
    ),
    (
        "merging",
        "rassembler, rassemblez, réunir, réunissez, réunion, regrouper, mélanger, mélangez, mélange, mélanges, \
         combinaison, intégrer, intégrez",
    ),
];

const ENGLISH: [(&str, &str); 20] = [
    ("", "so far, next to, help but, nothing but, anything but"),
    (
        "up",
        "increase, increases, increasing, increased, improve, improves, improving, improved, raise, raised, rise",
    ),
    (
        "down",
        "decrease, decreases, decreasing, decreased, reduce, reduces, reducing, reduced, lower, lowered, lowering, \
         low, cut down, cutting down",
    ),
    ("big", "big, bigger, add, adding, more and more, much more"),
    ("small", "less, fewer, small, smaller"),
    (
        "left",
        "the past, last week, last month, last year, last time, last night",
    ),
    ("right", "next, future"),
    ("front", "in front, communicate"),
    (
        "back",
        "go back, going back, look back, looking back, come back",
    ),
    ("far", "far, distance"),
    ("interval", "duration, length"),
    ("container", "contain, contains"),
    ("in", "inside, enter"),
    ("out", "outside, remove, removing"),
    ("full", "full, fully, fill, filled"),
    ("empty", "empty"),
    (
        "enablement",
        "help, helps, helping, helped, support, supports, supporting, supported, supportive, allow, allows, allowing, \
         accept, accepting",
    ),
    ("iteration", "repeat, repeated, repeatedly, repetition"),
    ("contrast", "but, however, otherwise, though, although"),
    (
        "merging",
        "gather, gathering, combination, combine, combining, integrate, mix, mixed",
    ),
];

/// Her hands need up to 0.49 s to come up. In the recorded sentences the third word begins after 0.50 s or later, the
/// second one after 0.26 s.
const FIRST: usize = 3;

/// The first word of `text` that a gesture can show, by the number of the marker before it, and the type of the
/// `imageschema`.
pub fn shown(language: Language, text: &str) -> Option<(usize, &'static str)> {
    let (_, table) = TABLES.iter().find(|&&(of, _)| of == language)?;
    let mut said: Vec<(usize, String)> = Vec::new();
    for (marker, marked) in (1..).zip(words(text)) {
        for word in marked.split(|c: char| c.is_whitespace() || matches!(c, '\'' | '’')) {
            let word = word.trim_matches(|c: char| !c.is_alphanumeric());
            if !word.is_empty() {
                said.push((marker, word.to_lowercase()));
            }
        }
    }
    let mut rest = said.as_slice();
    while let [(marker, _), ..] = rest {
        // The longest one, so that "at least" is found before "least".
        let found = table.iter().flat_map(|&(kind, words)| {
            let here = words.split(", ").filter(|words| begins(rest, words));
            here.map(move |words| (words.split(' ').count(), kind))
        });
        let (length, kind) = found.max_by_key(|&(length, _)| length).unwrap_or((1, ""));
        if !kind.is_empty() && *marker >= FIRST {
            return Some((*marker, kind));
        }
        rest = &rest[length..];
    }
    None
}

fn begins(said: &[(usize, String)], words: &str) -> bool {
    let mut said = said.iter();
    words
        .split(' ')
        .all(|word| said.next().is_some_and(|(_, one)| one == word))
}
