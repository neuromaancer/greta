//! The face of a model that listens, under that of the requests, against Java's module, its Face Blender and the lip
//! blender behind them (contracts `modiff-vq.md` and `face-blender.md`; fixtures in `tests/fixtures/ways/`).

mod common;

use common::body::read;
use common::camille;
use common::face::{Request, frames, stream_in};
use greta_bus::frames::ParamFrame;
use greta_bus::messages::Topics;
use greta_core::face::units::{ActionUnits, Fap, Side};
use greta_core::face::{Face, blender};
use greta_core::fml;
use greta_core::realizer::Realizer;
use greta_core::service::Service;
use greta_core::ways::modiff::{Listening, UNITS};

type Frames = Vec<(String, ParamFrame)>;

/// The id of a frame that shows the model's face.
const MODEL: &str = "From-AU-Parser_0";
/// The time of a line, and 17 units: a face of no expression.
const REST: &str = "0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0";
/// How far ahead the face of a request is without a model.
const LEAD: usize = 4;

fn face() -> Face {
    let camille = camille();
    Face::new(camille.units, camille.lips)
}

fn realizer() -> Realizer {
    Realizer::new(0.0, camille().libraries)
}

/// 13 ms into a frame.
fn clock(number: i32) -> f64 {
    f64::from(number) * 0.04 + 0.013
}

fn play(face: &mut Face, numbers: impl IntoIterator<Item = i32>) -> Frames {
    let frames = numbers.into_iter().map(|number| face.due(clock(number)));
    frames.flatten().collect()
}

fn units(line: &str) -> ActionUnits {
    Listening::new(&UNITS).read(line).unwrap()
}

/// The first words of a line are its frame.
fn chain_lines() -> Vec<(i32, String)> {
    let text = read("ways/chain.lines");
    let lines = text.lines().map(|line| line.split_once('\t').unwrap());
    lines
        .map(|(frame, line)| (frame.parse().unwrap(), line.to_string()))
        .collect()
}

/// Two seconds of a smile, from 0.2 s on, performed at `number`; and where it is over.
fn smile(face: &mut Face, number: i32) -> i32 {
    let joy = Request {
        clock: clock(number),
        ..stream_in("ways", "chain").0.remove(0)
    };
    face.perform("joy", &joy.realized(&mut realizer()));
    number + 55
}

/// The values of our frame are Java's, within 1; how many.
fn assert_same(at: &str, ours: &[Option<i32>], java: &[Option<i32>]) -> usize {
    assert_eq!(ours.len(), java.len(), "{at}");
    let mut values = 0;
    for (fap, pair) in (1..).zip(ours.iter().zip(java)) {
        match pair {
            (None, None) => {}
            (Some(ours), Some(java)) if ours.abs_diff(*java) <= 1 => values += 1,
            pair => panic!("{at}, FAP {fap}: {pair:?}"),
        }
    }
    values
}

/// Sixty lines, some with a field that Java does not read.
#[test]
fn lines_give_javas_faces() {
    let (lines, java) = (read("ways/modiff.lines"), frames("ways/modiff.fap"));
    assert_eq!(lines.lines().count(), java.len());
    let (library, mut listening) = (camille().units, Listening::new(&UNITS));
    let mut values = 0;
    for (i, (line, java)) in lines.lines().zip(&java).enumerate() {
        let faps = library.faps(&listening.read(line).unwrap());
        values += assert_same(&format!("line {}", i + 1), &faps[1..], &java.values);
    }
    assert!(values > 2000, "{values}");
}

#[test]
fn faces_blend_as_in_java() {
    let text = read("ways/blend.tsv");
    let mut pairs = 0;
    for (i, line) in text.lines().enumerate() {
        let mut faces = line.split('\t').map(fap);
        let [listening, asked, java] = [(); 3].map(|()| faces.next().unwrap());
        assert_eq!(blender::blend(&listening, &asked), java, "pair {}", i + 1);
        pairs += 1;
    }
    assert_eq!(pairs, 200);
}

/// `<fap>=<value> …`
fn fap(text: &str) -> Fap {
    let mut face: Fap = [None; 70];
    for word in text.split_whitespace() {
        let (fap, value) = word.split_once('=').unwrap();
        face[fap.parse::<usize>().unwrap()] = Some(value.parse().unwrap());
    }
    face
}

/// A model that begins before a smile, and falls silent during the sentence that comes over it; then five seconds of
/// what stays.
#[test]
fn the_chain_is_javas() {
    let (requests, java) = stream_in("ways", "chain");
    let lines = chain_lines();
    let (mut face, mut realizer) = (face(), realizer());
    let mut listening = Listening::new(&UNITS);
    let mut rust = Frames::new();
    let (mut waiting, mut lines) = (requests.iter().peekable(), lines.iter().peekable());
    for number in java[0].1.number..=java.last().unwrap().1.number {
        let now = clock(number);
        while let Some((_, line)) = lines.next_if(|(frame, _)| *frame <= number) {
            face.listen(&listening.read(line).unwrap(), now);
        }
        rust.extend(face.due(now));
        // A request comes after the frame of its time, as in the probe.
        while let Some(request) = waiting.next_if(|r| (r.clock * 25.0) as i32 == number) {
            face.perform(&request.name, &request.realized(&mut realizer));
        }
    }
    assert!(waiting.next().is_none() && lines.next().is_none());

    assert_eq!(rust.len(), java.len());
    let mut values = 0;
    for ((id, frame), (java_id, java)) in rust.iter().zip(&java) {
        let at = format!("frame {}", java.number);
        assert_eq!(frame.number, java.number);
        // Java gives each line of the model an id of its own.
        assert_eq!(id, java_id.as_deref().unwrap_or(MODEL), "{at}");
        values += assert_same(&at, &frame.values, &java.values);
    }
    assert!(values > 7000, "{values}");
}

#[test]
fn a_broken_line_is_skipped() {
    let [first, second] = ["0.5", "0.8"].map(|value| REST.replace(",0", &format!(",{value}")));
    let mut undisturbed = Listening::new(&UNITS);
    undisturbed.read(&first).unwrap();
    let expected = undisturbed.read(&second).unwrap();

    let words = ["word"; 18].join(",");
    let mut listening = Listening::new(&UNITS);
    listening.read(&first).unwrap();
    for broken in ["", "nan", "0.04,1,2", "hello, world", &words] {
        assert!(listening.read(broken).is_err(), "{broken:?}");
    }
    assert_eq!(listening.read(&second).unwrap(), expected);
}

/// Java reads `[-+ ]?\d*\.?\d+`; what it does not read leaves the unit out of this one frame.
#[test]
fn a_field_that_is_no_number_leaves_its_unit_out() {
    for (text, read) in [
        ("0.8", true),
        (".8", true),
        ("+0.8", true),
        ("-0.8", true),
        (" 0.8", true),
        ("8", true),
        ("", false),
        ("8.", false),
        ("  0.8", false),
        ("+-8", false),
        ("0.8.1", false),
        ("8e-1", false),
        ("nan", false),
        ("inf", false),
        ("٣", false),
    ] {
        let mut listening = Listening::new(&UNITS);
        listening.read(&REST.replace(",0", ",1")).unwrap();
        let line = REST.replacen(",0", &format!(",{text}"), 1);
        let units = listening.read(&line).unwrap();
        assert_eq!(units.get(1, Side::Left).is_some(), read, "{text:?}");
        assert_eq!(units.get(2, Side::Right), Some(47), "{text:?}");
        // The next one goes on from the last value that was read.
        let next = listening.read(REST).unwrap().get(1, Side::Left).unwrap();
        assert!(read || next == 47, "{text:?}: {next}");
    }
}

#[test]
fn units_left_out_do_not_move() {
    let line = REST.replace(",0", ",1");
    let units = Listening::new(&[1, 2, 4]).read(&line).unwrap();
    let set: Vec<usize> = (1..=64)
        .filter(|unit| units.get(*unit, Side::Left).is_some())
        .collect();
    assert_eq!(set, [1, 2, 4]);
}

#[test]
fn the_face_goes_on_after_the_model() {
    let (mut face, mut listening) = (face(), Listening::new(&UNITS));
    assert_eq!(face.next_due(), None);
    let line = REST.replace(",0", ",2");
    for number in 100..125 {
        face.listen(&listening.read(&line).unwrap(), clock(number));
        let frames = play(&mut face, [number]);
        assert_eq!(frames.len(), 1);
        assert_eq!((frames[0].0.as_str(), frames[0].1.number), (MODEL, number));
    }
    let after = play(&mut face, 125..375);
    assert_eq!(after.len(), 250);
    let last = camille().units.faps(&listening.read(&line).unwrap());
    assert!(last[31].is_some());
    assert!(after.iter().all(|(id, frame)| id == MODEL
        && frame.values == after[0].1.values
        && frame.values[31].is_some()));
}

/// The lead that the face of a request has without a model is gone with one: it stands still for as long, and goes on.
#[test]
fn a_model_that_comes_during_a_smile_does_not_make_it_jump() {
    let (first, there) = (100, 130_usize);
    let mut alone = face();
    let over = smile(&mut alone, first);
    let alone = play(&mut alone, first..=over);
    let (mut face, mut rust) = (face(), Frames::new());
    smile(&mut face, first);
    for number in first..=over {
        if number == there as i32 {
            // Its units move none of what is looked at.
            let units = Listening::new(&[26]).read(REST).unwrap();
            face.listen(&units, clock(number));
        }
        rust.extend(play(&mut face, [number]));
    }
    assert_eq!(rust.len(), alone.len());
    let eyelids = |frames: &Frames, number: usize| {
        let (_, frame) = &frames[number - first as usize];
        assert_eq!(frame.number, number as i32);
        frame.values[18..22].to_vec()
    };
    let mut moved = 0;
    for number in first as usize..=over as usize {
        let as_alone = match number {
            before if before < there => before,
            waiting if waiting < there + LEAD => there - 1,
            after => after - LEAD,
        };
        let now = eyelids(&rust, number);
        assert_eq!(now, eyelids(&alone, as_alone), "frame {number}");
        moved += usize::from(now.iter().flatten().any(|value| *value != 0));
    }
    assert!(moved > 20, "{moved}");
}

/// What the frames still show of a request that was over long ago is not the model's.
#[test]
fn a_model_that_comes_after_a_smile_is_alone() {
    let mut face = face();
    let over = smile(&mut face, 100);
    play(&mut face, 100..=over + 25);
    let line = REST.replace(",0", ",1");
    face.listen(&units(&line), clock(over + 26));
    let frames = play(&mut face, [over + 26]);
    assert_eq!(frames[0].1.values, camille().units.faps(&units(&line))[1..]);
}

#[test]
fn a_cancel_leaves_the_face_to_the_model() {
    let (mut face, line) = (face(), REST.replace(",0", ",1"));
    face.listen(&units(&line), clock(100));
    play(&mut face, [100]);
    smile(&mut face, 100);
    let playing = play(&mut face, 101..=130);
    let model = camille().units.faps(&units(&line));
    assert_ne!(playing[29].1.values, model[1..]);
    let mut realizer = realizer();
    face.perform("cancel", &realizer.rest(clock(130)));
    let after = play(&mut face, 131..=150);
    assert_eq!(after.len(), 20);
    assert_eq!(after[19].1.values, model[1..]);
    assert!(after.iter().all(|(id, _)| id == MODEL));
}

/// When the program was held up, the frames go on at the clock, with the model's last face.
#[test]
fn after_more_than_a_second_the_model_goes_on_at_the_clock() {
    let (mut face, line) = (face(), REST.replace(",0", ",1"));
    face.listen(&units(REST), clock(100));
    smile(&mut face, 100);
    play(&mut face, 100..=110);
    face.listen(&units(&line), clock(300));
    let frames = play(&mut face, [300]);
    assert_eq!(frames.len(), 1);
    assert_eq!(frames[0].1.number, 300);
    assert_eq!(frames[0].1.values, camille().units.faps(&units(&line))[1..]);
}

/// An hour: Java's Realizer never forgot a line.
#[test]
fn a_long_time_of_listening_leaves_nothing_behind() {
    const LINES: i32 = 90_000;
    let mut service = Service::new(Topics::default(), &camille(), 0.0).unwrap();
    let mut listening = Listening::new(&UNITS);
    let lines = read("ways/modiff.lines");
    let mut lines = lines.lines().cycle();
    for number in 1000..1000 + LINES {
        let now = clock(number);
        service.listen(&listening.read(lines.next().unwrap()).unwrap(), now);
        assert_eq!(service.poll(now).len(), 1, "frame {number}");
        assert!(service.next_due().unwrap() > now);
    }
    assert!(service.told().is_empty());
    let now = clock(1000 + LINES);
    let nod = common::repo().join("bin/Examples/DemoEN/backchannel/woz_nod_short.xml");
    let nod = fml::parse_with_bml(&std::fs::read_to_string(nod).unwrap());
    service.play_now("nod", &nod.unwrap().heads, &|| now);
    service.poll(now + 0.02);
    let told = service.told();
    assert_eq!(told.len(), 1, "{told:?}");
    let late = told[0].time_ms - (now * 1000.0) as i64;
    assert!((0..=20).contains(&late), "{told:?}, at {now}");
}

/// The recorded session is what the tests above say it is.
#[test]
fn the_chain_is_complete() {
    let (requests, java) = stream_in("ways", "chain");
    let names: Vec<&str> = requests.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(names, ["joy", "07-2"]);
    let lines = chain_lines();
    assert_eq!(lines.len(), 30);
    assert_eq!(java[0].1.number, lines[0].0);
    let first = java.iter().position(|(id, _)| id.is_some()).unwrap();
    let last = java.iter().rposition(|(id, _)| id.is_some()).unwrap();
    let silent = lines.last().unwrap().0;
    assert!((java[first].1.number..java[last].1.number).contains(&silent));
    assert!(
        java.windows(2)
            .all(|two| two[0].1.number + 1 == two[1].1.number)
    );
}
