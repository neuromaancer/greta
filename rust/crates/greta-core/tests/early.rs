//! What of a sentence begins before its voice is there, and how the sentence takes it over.

mod common;

use std::sync::Arc;

use common::{VOICE, camille, fml, tts};
use greta_core::body::Body;
use greta_core::body::pose::Converter;
use greta_core::character::Character;
use greta_core::draw::RandomDraw;
use greta_core::early::{Early, Guess, HELD};
use greta_core::face::Face;
use greta_core::fml::{Intention, first_sentence, meaning, parse, parse_with_bml};
use greta_core::gesture::schedule;
use greta_core::mode::{Mode, Reaction};
use greta_core::planner::plan;
use greta_core::prepare::Preparer;
use greta_core::realizer::{Realized, Realizer};
use greta_core::signals::{Modality, Signal};
use greta_core::speech::Spoken;

const SUGGESTION: &str = "Vous pourriez commencer par un soir par semaine.";

fn suggestion() -> Vec<Intention> {
    meaning(
        first_sentence(SUGGESTION),
        ("performative", "suggest"),
        None,
    )
}

/// The documents of `tests/fml`, by name.
fn documents() -> Vec<String> {
    let files = std::fs::read_dir(common::repo().join("tests/fml")).unwrap();
    let files = files.map(|file| file.unwrap().path());
    let mut names: Vec<String> = files
        .map(|file| file.file_stem().unwrap().to_str().unwrap().to_string())
        .collect();
    names.sort();
    names
}

/// The planned signals of `intentions` on guessed times.
fn guessed(intentions: Vec<Intention>, character: &Character, seed: u64) -> Vec<Signal> {
    let mut draw = RandomDraw::new(seed);
    plan(intentions, character, VOICE, &mut Guess, &mut draw).unwrap()
}

/// What is chosen: everything but the speech, without its times.
fn chosen(signals: &[Signal]) -> Vec<(&str, &str)> {
    let moves = signals.iter().filter(|it| it.modality != Modality::Speech);
    let mut chosen: Vec<_> = moves.map(|it| (&*it.id, &*it.lexeme)).collect();
    chosen.sort_unstable();
    chosen
}

#[test]
fn guessed_times_choose_the_same() {
    let camille = camille();
    let names = documents();
    assert_eq!(names.len(), 16);
    for name in names {
        let intentions = parse(&fml(&name)).unwrap();
        for seed in 0..20 {
            let mut draw = RandomDraw::new(seed);
            let real = plan(intentions.clone(), &camille, VOICE, &mut tts(), &mut draw).unwrap();
            let guess = guessed(intentions.clone(), &camille, seed);
            assert_eq!(chosen(&guess), chosen(&real), "{name}, seed {seed}");
        }
    }
}

#[test]
fn every_marker_has_a_guessed_time() {
    let camille = camille();
    let intentions = parse(&fml("11-phrase-longue")).unwrap();
    let speech = |signals: &[Signal]| -> Spoken {
        let mut speeches = signals.iter().filter_map(|signal| signal.audio.clone());
        speeches.next().unwrap()
    };
    let guess = speech(&guessed(intentions.clone(), &camille, 1));
    let mut draw = RandomDraw::new(1);
    let real = speech(&plan(intentions, &camille, VOICE, &mut tts(), &mut draw).unwrap());
    let names = |spoken: &Spoken| -> Vec<String> {
        let names = spoken.marks.iter().map(|(name, _)| name.clone());
        names.collect()
    };
    assert_eq!(names(&guess), names(&real));
    assert!(guess.marks.is_sorted_by_key(|(_, time)| *time));
    let end = |spoken: &Spoken| spoken.marks.last().unwrap().1;
    // Rough, but of the right size.
    assert!((0.4..1.6).contains(&(end(&guess) / end(&real))));
}

/// The sentence itself is planned as if nothing had begun.
#[test]
fn foreseeing_draws_nothing() {
    let camille = Arc::new(camille());
    let preparer = || {
        let draw = Box::new(RandomDraw::new(1));
        Preparer::new(camille.clone(), VOICE, Box::new(tts()), draw)
    };
    let (mut one, mut other) = (preparer(), preparer());
    for name in ["01-salutation", "04-geste-battement", "11-phrase-longue"] {
        let intentions = parse(&fml(name)).unwrap();
        one.foresee(&intentions);
        let signals = one.prepare(intentions.clone()).unwrap();
        assert_eq!(signals, other.prepare(intentions).unwrap(), "{name}");
    }
}

/// The gesture of the suggestion, which not every draw gives.
fn suggests(camille: &Character) -> Signal {
    let early = |seed| Early::of(&guessed(suggestion(), camille, seed), &camille.libraries);
    let gesture = (0..100).find_map(|seed| early(seed).gesture);
    gesture.expect("no gesture")
}

#[test]
fn the_first_gesture_can_begin() {
    let gesture = suggests(&camille());
    assert_eq!(gesture.lexeme, "performative=Suggest_Ges_B");
}

fn later(signal: &Signal, seconds: f64) -> Signal {
    let later = |time: Option<f64>| time.map(|time| time + seconds);
    Signal {
        start: later(signal.start),
        end: later(signal.end),
        ready: later(signal.ready),
        relax: later(signal.relax),
        ..signal.clone()
    }
}

#[test]
fn a_late_gesture_waits_for_its_word() {
    let camille = camille();
    let gesture = suggests(&camille);
    let of = |signal: &Signal| Early::of(std::slice::from_ref(signal), &camille.libraries);
    assert_eq!(of(&gesture).gesture, Some(gesture.clone()));
    assert!(of(&later(&gesture, 2.0)).is_empty());
}

/// Its only pose is the stroke, which belongs to the word.
#[test]
fn a_gesture_of_one_pose_has_nothing_to_wait_in() {
    let camille = camille();
    let gesture = Signal {
        lexeme: "adjectival=Small_Pos_R".into(),
        ..suggests(&camille)
    };
    assert!(Early::of(&[gesture], &camille.libraries).is_empty());
}

#[test]
fn an_early_face_lasts_until_the_voice() {
    let camille = camille();
    let empathy = meaning(first_sentence(SUGGESTION), ("emotion", "sadness"), None);
    let signals = guessed(empathy, &camille, 1);
    let faces = Early::of(&signals, &camille.libraries).faces;
    let [face] = faces.as_slice() else {
        panic!("{faces:?}");
    };
    assert_eq!(face.lexeme, "faceexp=sadness");
    assert_eq!((face.start, face.end), (Some(0.0), Some(HELD)));
    let late = Signal {
        start: Some(0.3),
        ..face.clone()
    };
    assert!(Early::of(&[late], &camille.libraries).is_empty());
    let unknown = Signal {
        lexeme: "faceexp=frown".into(),
        ..face.clone()
    };
    assert!(Early::of(&[unknown], &camille.libraries).is_empty());
}

/// A sentence whose first gesture begins early: planned on guessed times, and on others as the voice would give them.
struct Sentence {
    gesture: Early,
    signals: Vec<Signal>,
}

/// One for each kind of gesture that the counsellor's acts have. Its real words are a tenth later than the guess.
fn sentences(camille: &Character) -> Vec<Sentence> {
    let acts = [
        ("greet", "performative=GreetNew_Ges_R"),
        ("propose", "performative=Inform_Ges_B_Spread"),
        ("suggest", "performative=Suggest_Ges_B"),
    ];
    let sentences = acts.map(|(act, lexeme)| {
        let intentions = meaning(first_sentence(SUGGESTION), ("performative", act), None);
        let signals = (0..100).map(|seed| guessed(intentions.clone(), camille, seed));
        let mut sentences = signals.map(|signals| Sentence {
            gesture: Early {
                faces: Vec::new(),
                ..Early::of(&signals, &camille.libraries)
            },
            signals: signals.iter().map(slower).collect(),
        });
        let found = sentences.find(|it| {
            let gesture = it.gesture.gesture.as_ref();
            gesture.is_some_and(|gesture| gesture.lexeme == lexeme)
        });
        found.unwrap_or_else(|| panic!("no {lexeme}"))
    });
    sentences.into()
}

fn slower(signal: &Signal) -> Signal {
    let slower = |time: Option<f64>| time.map(|time| time * 1.1);
    Signal {
        start: slower(signal.start),
        end: slower(signal.end),
        ready: slower(signal.ready),
        relax: slower(signal.relax),
        ..signal.clone()
    }
}

/// When the first pose of a gesture is reached and when its stroke begins, in its request.
fn ready(signal: &Signal, camille: &Character) -> f64 {
    let gesture = schedule(signal, &camille.libraries.gestuary);
    gesture.unwrap().unwrap().ready
}

/// How the body stands after each frame, from the time 10 on, by frame number.
struct Stage {
    body: Body,
    realizer: Realizer,
    stands: Vec<i32>,
    shown: Vec<(i32, Vec<i32>)>,
}

impl Stage {
    fn new(camille: &Character) -> Stage {
        let converter = Converter::new(camille.body.clone()).unwrap();
        Stage {
            body: Body::new(converter, camille.holds),
            realizer: Realizer::new(0.0, camille.libraries.clone()),
            stands: vec![0; CHANNELS],
            shown: Vec::new(),
        }
    }

    fn play_until(&mut self, now: f64) {
        for (_, frame) in self.body.due(now) {
            for (stands, value) in self.stands.iter_mut().zip(&frame.values) {
                *stands = value.unwrap_or(*stands);
            }
            self.shown.push((frame.number, self.stands.clone()));
        }
    }

    fn begin(&mut self, early: &Early, now: f64) {
        self.play_until(now);
        let realized = self.realizer.begin(early, now);
        self.body.raise("early", &realized);
    }

    fn say(&mut self, signals: &[Signal], now: f64) -> Realized {
        self.play_until(now);
        let mode = Mode::Replace(Reaction::None);
        let realized = self.realizer.compose(signals, mode, 0.0, now).unwrap();
        self.body.perform("sentence", &realized);
        realized
    }

    /// The arms at `time`; as after the last frame before it, or at rest.
    fn arms(&self, time: f64) -> Vec<i32> {
        let number = (time * 25.0) as i32;
        let shown = self.shown.iter().rev().find(|(of, _)| *of <= number);
        let stands = shown.map_or(vec![0; CHANNELS], |(_, stands)| stands.clone());
        arms().map(|channel| stands[channel - 1]).collect()
    }

    /// The greatest way that a channel of the arms goes from one frame to the next.
    fn greatest_step(&self) -> i32 {
        let pairs = self.shown.windows(2);
        let step = pairs.flat_map(|pair| {
            let way = |channel: usize| pair[1].1[channel - 1].abs_diff(pair[0].1[channel - 1]);
            arms().map(way)
        });
        step.max().unwrap() as i32
    }
}

/// How many channels a frame of the body has.
const CHANNELS: usize = 295;

/// The channels of the shoulders, elbows, wrists and fingers.
fn arms() -> impl Iterator<Item = usize> {
    (24..=47).chain(123..=170)
}

fn between(one: &[i32], other: &[i32]) -> f64 {
    let pairs = one.iter().zip(other);
    pairs.map(|(a, b)| f64::from(a.abs_diff(*b))).sum()
}

#[test]
fn the_hands_rise_wait_and_go_down() {
    let camille = camille();
    for sentence in sentences(&camille) {
        let mut stage = Stage::new(&camille);
        stage.begin(&sentence.gesture, 10.0);
        stage.play_until(20.0);
        let (raised, still) = (stage.arms(11.0), stage.arms(12.9));
        let lexeme = &sentence.gesture.gesture.unwrap().lexeme;
        assert_eq!(raised, still, "{lexeme}");
        assert!(between(&raised, &stage.arms(9.0)) > 100_000.0, "{lexeme}");
        let mut rest = Stage::new(&camille);
        let realized = rest.realizer.rest(10.0);
        rest.body.perform("rest", &realized);
        rest.play_until(20.0);
        let down = between(&stage.arms(15.0), &rest.arms(15.0));
        assert!(down < 1000.0, "{lexeme}: {down}");
    }
}

/// The arms do not go back on the way: they stay as they are until the stroke.
#[test]
fn the_sentence_takes_the_hands_over() {
    let camille = camille();
    for sentence in sentences(&camille) {
        let mut stage = Stage::new(&camille);
        stage.begin(&sentence.gesture, 10.0);
        let realized = stage.say(&sentence.signals, 10.7);
        stage.play_until(20.0);
        let gesture = sentence.gesture.gesture.unwrap();
        let signal = sentence.signals.iter().find(|it| it.id == gesture.id);
        let stroke = realized.absolute_start + ready(signal.unwrap(), &camille);
        let held = stage.arms(10.7);
        let to_rest = between(&held, &stage.arms(9.0));
        // The frame before the stroke is the last one that is sure to show a time before it.
        let waits = realized.absolute_start..stroke - 0.04;
        for (number, _) in &stage.shown {
            let time = f64::from(*number) / 25.0;
            let away = between(&held, &stage.arms(time + 0.001));
            assert!(
                !waits.contains(&time) || away < 0.01 * to_rest,
                "{}, frame {number}: {away} of {to_rest}",
                gesture.lexeme
            );
        }
        // Then comes the stroke of the sentence alone. It ends a little elsewhere: its way is a curve that also depends
        // on where the hands come from.
        let mut alone = Stage::new(&camille);
        alone.say(&sentence.signals, 10.7);
        alone.play_until(20.0);
        for after in [0.4, 0.8, 1.2] {
            let time = stroke + after;
            let differs = between(&stage.arms(time), &alone.arms(time));
            assert!(differs < 0.05 * to_rest, "{}: {differs}", gesture.lexeme);
        }
    }
}

#[test]
fn they_do_not_jump() {
    let camille = camille();
    for sentence in sentences(&camille) {
        let mut alone = Stage::new(&camille);
        alone.say(&sentence.signals, 10.0);
        alone.play_until(25.0);
        for after in [0.0, 0.1, 0.2, 0.3, 0.7, 1.8, 2.9] {
            let mut stage = Stage::new(&camille);
            stage.begin(&sentence.gesture, 10.0);
            stage.say(&sentence.signals, 10.0 + after);
            stage.play_until(25.0);
            let (ours, usual) = (stage.greatest_step(), alone.greatest_step());
            assert!(
                f64::from(ours) <= 1.2 * f64::from(usual),
                "{:?} after {after} s: {ours}, alone {usual}",
                sentence.gesture.gesture
            );
        }
    }
}

/// The keyframes of a sentence that comes at `now`, after `begin` has raised the hands for `early` at 10 s.
fn keyframes(camille: &Character, early: Option<&Early>, signals: &[Signal], now: f64) -> Realized {
    let mut stage = Stage::new(camille);
    if let Some(early) = early {
        stage.begin(early, 10.0);
    }
    stage.say(signals, now)
}

#[test]
fn hands_that_went_down_are_forgotten() {
    let camille = camille();
    for Sentence { gesture, signals } in sentences(&camille) {
        let alone = |now| keyframes(&camille, None, &signals, now);
        let after = |now| keyframes(&camille, Some(&gesture), &signals, now);
        assert_ne!(after(12.9), alone(12.9));
        assert_eq!(after(13.5), alone(13.5));
    }
}

/// With other times a planner may choose another one, which gets the same id.
#[test]
fn another_gesture_is_not_taken_for_it() {
    let camille = camille();
    let [greets, proposes, _] = <[Sentence; 3]>::try_from(sentences(&camille)).ok().unwrap();
    let mut other = greets.gesture.clone();
    let id = proposes.gesture.gesture.as_ref().unwrap().id.clone();
    other.gesture.as_mut().unwrap().id = id;
    let alone = keyframes(&camille, None, &proposes.signals, 10.7);
    assert_eq!(
        keyframes(&camille, Some(&other), &proposes.signals, 10.7),
        alone
    );
}

#[test]
fn what_begins_early_puts_nothing_off() {
    let camille = camille();
    for Sentence { gesture, signals } in sentences(&camille) {
        let mut stage = Stage::new(&camille);
        stage.begin(&gesture, 10.0);
        let next = stage.realizer.compose(&signals, Mode::Append, 0.0, 10.5);
        assert_eq!(next.unwrap().absolute_start, 10.5);
    }
}

/// A cancel, and then the same sentence once more.
#[test]
fn after_a_rest_nothing_is_remembered() {
    let camille = camille();
    for Sentence { gesture, signals } in sentences(&camille) {
        let mut stage = Stage::new(&camille);
        stage.begin(&gesture, 10.0);
        let rest = stage.realizer.rest(10.5);
        stage.body.perform("rest", &rest);
        let after = stage.say(&signals, 11.5);
        assert_eq!(after, keyframes(&camille, None, &signals, 11.5));
    }
}

#[test]
fn the_rest_of_the_body_goes_on() {
    let camille = camille();
    let nod = common::repo().join("bin/Examples/DemoEN/backchannel/woz_nod_short.xml");
    let nod = common::files::as_sent(&std::fs::read(nod).unwrap());
    let nod = parse_with_bml(&nod).unwrap().heads;
    let others = |stage: &Stage| -> Vec<(i32, Vec<i32>)> {
        let shown = stage.shown.iter().filter(|(number, _)| *number <= 290);
        let others = |stands: &Vec<i32>| {
            let limbs = |channel: usize| (24..=47).contains(&channel) || channel >= 123;
            let others = (1..=CHANNELS).filter(|channel| !limbs(*channel));
            others.map(|channel| stands[channel - 1]).collect()
        };
        shown.map(|(number, it)| (*number, others(it))).collect()
    };
    let nods = |early: Option<&Early>| {
        let mut stage = Stage::new(&camille);
        let realized = stage.realizer.realize(&nod, 0.0, 9.8);
        stage.body.perform("nod", &realized.unwrap());
        if let Some(early) = early {
            stage.begin(early, 10.0);
        }
        stage.play_until(20.0);
        stage
    };
    let alone = others(&nods(None));
    assert!(
        alone
            .iter()
            .any(|(_, it)| it.iter().any(|value| *value != 0))
    );
    for Sentence { gesture, .. } in sentences(&camille) {
        let ours = others(&nods(Some(&gesture)));
        // The arms go on after the nod.
        assert!(ours.len() >= alone.len());
        assert_eq!(ours[..alone.len()], alone);
    }
}

/// Sadness, from 10 s on: how strong the brows show it in each frame, by number, as a share of the most.
struct Sadness {
    face: Face,
    realizer: Realizer,
    signals: Vec<Signal>,
    shown: Vec<(i32, i32)>,
}

impl Sadness {
    fn new(camille: &Character) -> Sadness {
        let empathy = meaning(first_sentence(SUGGESTION), ("emotion", "sadness"), None);
        Sadness {
            face: Face::new(camille.units.clone(), camille.lips.clone()),
            realizer: Realizer::new(0.0, camille.libraries.clone()),
            signals: guessed(empathy, camille, 1),
            shown: Vec::new(),
        }
    }

    fn play_until(&mut self, now: f64) {
        let first = self.shown.last().map_or(250, |(number, _)| number + 1);
        for number in first..=(now * 25.0) as i32 {
            for (_, frame) in self.face.due(f64::from(number) * 0.04 + 0.013) {
                let brows = (31..=38).map(|fap| frame.values[fap - 1].unwrap_or(0).abs());
                self.shown.push((frame.number, brows.max().unwrap()));
            }
        }
    }

    fn begin(&mut self, now: f64) {
        self.play_until(now);
        let early = Early {
            gesture: None,
            faces: Early::of(&self.signals, &camille().libraries).faces,
        };
        let realized = self.realizer.begin(&early, now);
        self.face.begin("early", &realized);
    }

    fn say(&mut self, now: f64) {
        self.play_until(now);
        let mode = Mode::Replace(Reaction::None);
        let realized = self.realizer.compose(&self.signals, mode, 0.0, now);
        self.face.perform("sentence", &realized.unwrap());
    }

    fn rest(&mut self, now: f64) {
        self.play_until(now);
        let realized = self.realizer.rest(now);
        self.face.perform("rest", &realized);
    }

    /// The weakest from `from` to `to`, as a share of the strongest of all.
    fn weakest(&self, from: f64, to: f64) -> f64 {
        let strongest = self.shown.iter().map(|(_, brows)| *brows).max().unwrap();
        let within = self.shown.iter().filter(|(number, _)| {
            let time = f64::from(*number) / 25.0;
            (from..=to).contains(&time)
        });
        let weakest = within.map(|(_, brows)| *brows).min().unwrap();
        f64::from(weakest) / f64::from(strongest)
    }

    /// How many frames after `now` her brows are at rest.
    fn frames_to_rest(&self, now: f64) -> i32 {
        let start = (now * 25.0) as i32;
        let mut after = self.shown.iter().filter(|(number, _)| *number > start);
        after.find(|(_, brows)| *brows == 0).unwrap().0 - start
    }
}

#[test]
fn an_early_face_does_not_dip() {
    let mut sadness = Sadness::new(&camille());
    sadness.begin(10.0);
    sadness.say(10.72);
    sadness.play_until(11.72);
    let weakest = sadness.weakest(10.72, 11.72);
    assert!(weakest > 0.85, "{weakest}");
}

#[test]
fn an_early_face_goes_away_by_itself() {
    let mut sadness = Sadness::new(&camille());
    sadness.begin(10.0);
    sadness.play_until(15.0);
    assert!(sadness.weakest(10.5, 12.2) > 0.85);
    let after = sadness.shown.iter().filter(|(number, _)| *number >= 350);
    assert!(after.into_iter().all(|(_, brows)| *brows == 0));
}

/// A cancel, and every sentence but the one that the face began for, take the face as they always did.
#[test]
fn only_the_next_sentence_takes_longer() {
    let camille = camille();
    let mut usual = Sadness::new(&camille);
    usual.say(10.0);
    usual.say(10.72);
    usual.rest(11.4);
    usual.play_until(12.0);

    let mut cancelled = Sadness::new(&camille);
    cancelled.begin(10.0);
    cancelled.rest(10.72);
    cancelled.play_until(11.4);
    assert_eq!(cancelled.frames_to_rest(10.72), usual.frames_to_rest(11.4));
    cancelled.say(11.4);
    cancelled.say(12.12);
    cancelled.play_until(13.12);

    let mut second = Sadness::new(&camille);
    second.begin(10.0);
    second.say(10.72);
    second.say(11.44);
    second.play_until(12.44);
    // Not to the frame the same: the clock is cut to whole frames.
    let sinks = [
        usual.weakest(10.72, 11.4),
        cancelled.weakest(12.12, 12.8),
        second.weakest(11.44, 12.12),
    ];
    assert!(sinks.iter().all(|it| (0.55..0.7).contains(it)), "{sinks:?}");
}
