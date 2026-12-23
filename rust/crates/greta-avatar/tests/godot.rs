//! The window, in a Godot of its own without a screen. Only when asked for, with the program in `GRETA_GODOT`:
//!     GRETA_GODOT=<godot 4.8> cargo test -p greta-avatar --test godot -- --ignored

mod common;

use std::io::Write;
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use common::bones::{apart, figure, recorded};
use common::{checkout, repo};
use greta_avatar::characters::{NAMES, convert};
use greta_avatar::figure::{Figure, Place};
use greta_avatar::wire::{Half, Message};
use greta_core::math::{Quat, Vec3};
use serde_json::Value;

const FRAME: f64 = 0.04;
const LONG: Duration = Duration::from_secs(60);

fn godot(project: &Path) -> Command {
    let program = std::env::var_os("GRETA_GODOT").expect("GRETA_GODOT names no Godot");
    let mut godot = Command::new(program);
    godot.arg("--headless").arg("--path").arg(project);
    godot
}

/// The client's files, copied into a checkout of the test's own, so that Godot writes nothing into the real one.
fn project(checkout: &Path) -> PathBuf {
    let (from, to) = (
        repo().join("renderer/godot"),
        checkout.join("renderer/godot"),
    );
    for folder in ["", "scripts", "shaders", "tests"] {
        std::fs::create_dir_all(to.join(folder)).unwrap();
        for file in std::fs::read_dir(from.join(folder)).unwrap() {
            let file = file.unwrap();
            if file.path().is_file() {
                std::fs::copy(file.path(), to.join(folder).join(file.file_name())).unwrap();
            }
        }
    }
    to
}

/// The window, connected to the test. It ends with this.
struct Window {
    godot: Child,
    stream: TcpStream,
    log: PathBuf,
    said: PathBuf,
}

impl Window {
    fn open(checkout: &Path) -> Window {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port().to_string();
        let (log, said) = (checkout.join("log.jsonl"), checkout.join("said.txt"));
        let output = std::fs::File::create(&said).unwrap();
        let mut godot = godot(&project(checkout))
            .args(["--", "--port", &port, "--log"])
            .arg(&log)
            .stdin(Stdio::null())
            .stderr(output.try_clone().unwrap())
            .stdout(output)
            .spawn()
            .unwrap();
        listener.set_nonblocking(true).unwrap();
        let begun = Instant::now();
        let stream = loop {
            match listener.accept() {
                Ok((stream, _)) => break stream,
                Err(_) if begun.elapsed() < LONG => std::thread::sleep(Duration::from_millis(20)),
                Err(e) => {
                    let _ = godot.kill();
                    panic!(
                        "no window: {e}\n{}",
                        std::fs::read_to_string(&said).unwrap()
                    );
                }
            }
        };
        stream.set_nonblocking(false).unwrap();
        stream.set_nodelay(true).unwrap();
        Window {
            godot,
            stream,
            log,
            said,
        }
    }

    fn tell(&mut self, message: &Message) {
        self.stream.write_all(&message.encode()).unwrap();
    }

    /// Ends it. What it has written into its log, unless it has found a fault.
    fn close(mut self) -> Vec<Value> {
        self.end();
        let said = std::fs::read_to_string(&self.said).unwrap();
        for line in said.lines() {
            // Godot says who it is, and nothing else.
            assert!(
                line.is_empty() || line.starts_with("Godot Engine v4.8"),
                "{said}"
            );
        }
        let log = std::fs::read_to_string(&self.log).unwrap();
        let whole = &log[..log.rfind('\n').map_or(0, |end| end + 1)];
        let lines = whole.lines();
        lines
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    fn end(&mut self) {
        let _ = self.godot.kill();
        let _ = self.godot.wait();
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        self.end();
    }
}

fn hello(character: &str, glb: &Path, figure: &Figure) -> Message {
    Message::Hello {
        character: character.into(),
        glb: glb.to_str().unwrap().replace('\\', "/"),
        bones: figure
            .bones()
            .iter()
            .map(|bone| bone.name.clone())
            .collect(),
    }
}

fn poses(figure: &Figure, frame: i32, body: &[Option<i32>], face: &[Option<i32>]) -> [Message; 2] {
    [
        (Half::Body, figure.body(body)),
        (Half::Face, figure.face(face)),
    ]
    .map(|(half, bones)| Message::Pose { half, frame, bones })
}

/// What the skeleton holds in a line of the log.
fn held(line: &Value) -> Vec<Place> {
    let bones = line["bones"].as_array().unwrap().iter();
    let bone = |bone: &Value| {
        let n: Vec<f64> = bone
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n.as_f64().unwrap())
            .collect();
        let vector = |at: usize| Vec3 {
            x: n[at],
            y: n[at + 1],
            z: n[at + 2],
        };
        Place {
            turn: Quat {
                x: n[0],
                y: n[1],
                z: n[2],
                w: n[3],
            },
            place: vector(4),
            size: vector(7),
        }
    };
    bones.map(bone).collect()
}

/// `way` of the way from one to the other, on the shortest arc.
fn between(a: Place, b: Place, way: f64) -> Place {
    let (p, q) = (a.turn, b.turn);
    let cosine = p.x * q.x + p.y * q.y + p.z * q.z + p.w * q.w;
    let angle = cosine.abs().min(1.0).acos();
    let (from, to) = if angle < 1e-6 {
        (1.0 - way, way)
    } else {
        let share = |part: f64| (part * angle).sin() / angle.sin();
        (share(1.0 - way), share(way))
    };
    let to = to * cosine.signum();
    Place {
        turn: Quat {
            x: from * p.x + to * q.x,
            y: from * p.y + to * q.y,
            z: from * p.z + to * q.z,
            w: from * p.w + to * q.w,
        },
        place: a.place + (b.place - a.place) * way,
        size: a.size + (b.size - a.size) * way,
    }
}

/// Every fourth frame of 05, in real time. In every picture that Godot makes, every bone is where it should be: at the
/// last pose, or on the way to the next one in the last 40 ms before it.
fn the_bones_it_is_told(character: &str) {
    let folder = format!("{character} dans Gréta été");
    let checkout = checkout(&folder, &character_files(character));
    let glb = convert(&checkout, character).unwrap();
    let figure = figure(character);
    let start: Vec<Place> = figure.start().to_vec();
    let kept = recorded(character).1;
    let kept: Vec<_> = kept
        .iter()
        .filter(|f| f.name.starts_with("kept-"))
        .collect();
    assert_eq!(kept.len(), 23);

    let mut window = Window::open(&checkout);
    window.tell(&hello(character, &glb, &figure));
    for message in poses(&figure, -1, &[], &[]) {
        window.tell(&message);
    }
    // What the whole figure is at each frame.
    let mut frames = Vec::new();
    let begun = Instant::now();
    for (i, recorded) in kept.iter().enumerate() {
        let frame = 4 * i as i32;
        let due = Duration::from_secs_f64(f64::from(frame) * FRAME);
        std::thread::sleep(due.saturating_sub(begun.elapsed()));
        let mut whole = start.clone();
        for message in poses(&figure, frame, &recorded.body, &recorded.face) {
            window.tell(&message);
            let Message::Pose { bones, .. } = message else {
                unreachable!()
            };
            for (bone, place) in bones {
                whole[usize::from(bone)] = place;
            }
        }
        frames.push((f64::from(frame), whole));
    }
    std::thread::sleep(Duration::from_millis(500));
    let log = window.close();

    let (mut still, mut moving, mut most) = (0, 0, 0.0f64);
    for line in &log {
        let frame = line["time"].as_f64().unwrap() / FRAME;
        let last = frames.iter().rposition(|(number, _)| *number <= frame);
        let next = frames.get(last.map_or(0, |at| at + 1));
        let last = last.map_or(&start, |at| &frames[at].1);
        let way = next.map_or(0.0, |(number, _)| (frame - (number - 1.0)).max(0.0));
        if way > 0.0 {
            moving += 1;
        } else {
            still += 1;
        }
        let found = held(line);
        assert_eq!(found.len(), start.len());
        for (bone, found) in found.into_iter().enumerate() {
            let expected = match next {
                Some((_, next)) if way > 0.0 => between(last[bone], next[bone], way),
                _ => last[bone],
            };
            let apart = apart(found, expected);
            let name = &figure.bones()[bone].name;
            assert!(apart <= 1e-5, "{name} at {frame}: {apart:e} apart");
            most = most.max(apart);
        }
    }
    println!("{character}: {still} pictures at a pose, {moving} between two, {most:e} apart");
    // Without a screen it may make thousands, or few on a slow computer.
    assert!(still > 20 && moving > 5, "{still} and {moving} pictures");
}

fn character_files(name: &str) -> Vec<String> {
    let mut files = vec!["autodesk.material".to_string()];
    let own = ["body.mesh", "body.skeleton", "color.jpg", "hair_color.jpg"];
    let own = own.map(|file| format!("{name}/{file}"));
    let media = repo().join("bin/Player/Data/media");
    files.extend(own.into_iter().filter(|file| media.join(file).is_file()));
    files
}

#[test]
#[ignore = "needs Godot"]
fn godot_holds_the_bones_it_is_told_camille() {
    the_bones_it_is_told("camille");
}

#[test]
#[ignore = "needs Godot"]
fn godot_holds_the_bones_it_is_told_lena() {
    the_bones_it_is_told("lena");
}

/// All nine load, one after the other in one window, and stand as in Ogre's file.
#[test]
#[ignore = "needs Godot"]
fn every_character_loads() {
    let files: Vec<String> = NAMES
        .iter()
        .flat_map(|name| character_files(name))
        .collect();
    let checkout = checkout("all nine", &files);
    let mut window = Window::open(&checkout);
    for name in NAMES {
        let glb = convert(&checkout, name).unwrap();
        window.tell(&hello(name, &glb, &figure(name)));
        for message in poses(&figure(name), 0, &[], &[]) {
            window.tell(&message);
        }
        // Until a picture shows her: the last line of the log has her bones.
        let start = figure(name).start().to_vec();
        let begun = Instant::now();
        loop {
            let log = std::fs::read_to_string(&window.log).unwrap_or_default();
            let last = log
                .lines()
                .rev()
                .find_map(|line| serde_json::from_str(line).ok());
            let near = |line: &Value| {
                let held = held(line);
                let mut pairs = held.iter().zip(&start);
                held.len() == start.len() && pairs.all(|(a, b)| apart(*a, *b) <= 1e-5)
            };
            if last.as_ref().is_some_and(near) {
                break;
            }
            let said = std::fs::read_to_string(&window.said).unwrap();
            assert!(begun.elapsed() < LONG, "{name} does not come: {said}");
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    window.close();
}

/// The client's own tests (`renderer/godot/tests/run.gd`).
#[test]
#[ignore = "needs Godot"]
fn the_clients_own_tests() {
    let project = project(&checkout("client tests", &[] as &[&str]));
    let mut godot = godot(&project);
    let output = godot.args(["--script", "tests/run.gd"]).output().unwrap();
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
    let said = text(&output.stdout) + &text(&output.stderr);
    println!("{said}");
    assert!(output.status.success() && said.contains(" 0 faults"));
    assert!(!said.contains("ERROR"));
}
