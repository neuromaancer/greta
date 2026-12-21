//! Gesture timing: the gestuary's poses (`Gestuary.java`), the movement times of `FittsLaw.java` and the scheduling
//! of `GestureSignal.schedule`. Stage 1 needs when a gesture starts and ends; the poses' values come with the frames.

use std::collections::HashMap;
use std::path::Path;

use roxmltree::{Document, Node};

use crate::fml::{elements, named, same_ignoring_case};
use crate::signals::Signal;
use crate::xml::{number, read};

/// A hand position (`UniformPosition`; a `SymbolicPosition` is one whose values come from its symbols).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Position {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    /// Fixed coordinates are not scaled by the spatial extent.
    pub fixed: [bool; 3],
}

impl Position {
    /// `UniformPosition.applySpacial`.
    fn apply_spatial(&mut self, spc: f64) {
        if !self.fixed[0] {
            self.x *= (spc * if spc > 0.0 { 1.3 } else { 0.7 }) + 1.0;
        }
        if !self.fixed[1] {
            self.y *= (spc * if spc > 0.0 { 0.6 } else { 0.25 }) + 1.0;
        }
        if !self.fixed[2] {
            self.z *= (spc * 0.25) + 1.0;
        }
    }
}

/// One hand of a pose: what `FittsLaw` reads.
#[derive(Debug, Clone, PartialEq)]
pub struct Hand {
    pub shape: Option<String>,
    pub position: Option<Position>,
    /// The wrist orientation as a quaternion `(x, y, z, w)`.
    pub wrist: Option<[f64; 4]>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Pose {
    pub left: Option<Hand>,
    pub right: Option<Hand>,
}

/// One gesture of the gestuary.
#[derive(Debug, Clone, PartialEq)]
pub struct Gesture {
    pub id: String,
    pub category: String,
    pub phases: Vec<Pose>,
}

/// The character's gestuary over the default one, by `category=id` (`Gestuary`, a `ParameterSet`).
#[derive(Debug, Clone, Default)]
pub struct Gestuary {
    current: Option<HashMap<String, Gesture>>,
    default: HashMap<String, Gesture>,
}

impl Gestuary {
    /// Reads `current` (the character's `GESTUARY`) over `default` (`default.ini`'s); the same path is read once.
    pub fn load(current: &Path, default: &Path) -> Result<Gestuary, String> {
        let same = same_ignoring_case(&current.to_string_lossy(), &default.to_string_lossy());
        Ok(Gestuary {
            current: if same {
                None
            } else {
                Some(read_gestuary(current)?)
            },
            default: read_gestuary(default)?,
        })
    }

    /// `Gestuary.getSignal(reference)`: `category=id`, case ignored, the character's file first.
    pub fn get(&self, reference: &str) -> Option<&Gesture> {
        let key = reference.to_uppercase();
        self.current
            .as_ref()
            .and_then(|g| g.get(&key))
            .or_else(|| self.default.get(&key))
    }
}

/// `Gestuary.load`: gestures by `category=id` upper-cased, a later one replacing an earlier one.
fn read_gestuary(path: &Path) -> Result<HashMap<String, Gesture>, String> {
    let text = read(path)?;
    let document = Document::parse(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut gestures = HashMap::new();
    for node in elements(document.root_element()).filter(|n| named(*n, "gesture")) {
        let gesture = read_gesture(node).map_err(|e| format!("{}: {e}", path.display()))?;
        gestures.insert(
            format!("{}={}", gesture.category, gesture.id).to_uppercase(),
            gesture,
        );
    }
    Ok(gestures)
}

fn read_gesture(node: Node) -> Result<Gesture, String> {
    let id = node.attribute("id").unwrap_or("").to_string();
    let mut phases = Vec::new();
    for phase in elements(node).filter(|n| named(*n, "phase")) {
        let mut pose = Pose::default();
        for hand in elements(phase).filter(|n| named(*n, "hand")) {
            let side = hand.attribute("side").unwrap_or("").to_uppercase();
            let read = read_hand(hand).map_err(|e| format!("gesture {id}: {e}"))?;
            match side.as_str() {
                "LEFT" => pose.left = Some(read),
                "RIGHT" => pose.right = Some(read),
                other => return Err(format!("gesture {id}: hand side {other:?}")),
            }
        }
        phases.push(pose);
    }
    Ok(Gesture {
        id,
        category: node.attribute("category").unwrap_or("").to_string(),
        phases,
    })
}

/// Java's `Boolean.parseBoolean`.
fn boolean(node: Node, name: &str) -> bool {
    node.attribute(name)
        .is_some_and(|v| v.eq_ignore_ascii_case("true"))
}

fn read_hand(node: Node) -> Result<Hand, String> {
    let mut hand = Hand {
        shape: None,
        position: None,
        wrist: None,
    };
    for element in elements(node) {
        let name = element.tag_name().name();
        if same_ignoring_case(name, "trajectory") || same_ignoring_case(name, "touchPosition") {
            return Err(format!(
                "<{name}> is not supported in stage 1 (none in the test gestuaries)"
            ));
        }
        let symbolic = same_ignoring_case(name, "symbolicPosition");
        if symbolic || same_ignoring_case(name, "uniformPosition") {
            // `new UniformPosition()` / `new SymbolicPosition()`: (0.5, 0.5, 0.5) until set.
            let mut position = Position {
                x: 0.5,
                y: 0.5,
                z: 0.5,
                fixed: [false; 3],
            };
            for (axis, child_name) in ["horizontalLocation", "verticalLocation", "frontalLocation"]
                .iter()
                .enumerate()
            {
                for child in elements(element).filter(|c| named(*c, child_name)) {
                    let value = if symbolic {
                        symbol(axis, child.attribute("value").unwrap_or(""))
                    } else {
                        Some(
                            number(child, "value")?
                                .ok_or_else(|| format!("{child_name} without value"))?,
                        )
                    };
                    if let Some(value) = value {
                        match axis {
                            0 => position.x = value,
                            1 => position.y = value,
                            _ => position.z = value,
                        }
                    }
                    position.fixed[axis] = boolean(child, "fixed");
                }
            }
            hand.position = Some(position);
        } else if same_ignoring_case(name, "handShape") {
            hand.shape = Some(element.attribute("value").unwrap_or("").to_string());
        } else if same_ignoring_case(name, "wristOrientation") {
            // `getWristOrientationValue`: each component through a float.
            let mut q = [0.0; 4];
            for (i, axis) in ["x", "y", "z", "w"].iter().enumerate() {
                let value = number(element, axis)?
                    .ok_or_else(|| format!("wristOrientation without {axis}"))?;
                q[i] = f64::from(value as f32);
            }
            hand.wrist = Some(q);
        }
    }
    Ok(hand)
}

/// `SymbolicPosition`'s tables; an unknown symbol leaves the default.
fn symbol(axis: usize, value: &str) -> Option<f64> {
    let table: &[(&str, f64)] = match axis {
        0 => &[
            ("XEP", 0.8),
            ("XP", 0.5),
            ("XC", 0.25),
            ("XCC", 0.0),
            ("XOppC", -0.25),
        ],
        1 => &[
            ("YUpperEP", 1.2),
            ("YUpperP", 0.9),
            ("YUpperC", 0.6),
            ("YCC", 0.25),
            ("YLowerC", 0.0),
            ("YLowerP", -0.3),
            ("YLowerEP", -0.5),
        ],
        _ => &[("ZNear", 0.4), ("ZMiddle", 0.65), ("ZFar", 0.95)],
    };
    table
        .iter()
        .find(|(name, _)| *name == value)
        .map(|(_, v)| *v)
}

/// `GestureSignal.defaultRestPose`'s hand: at `(0.25, −0.5, 0)`, fixed, shape `relax`, identity orientation.
fn rest_hand() -> Hand {
    Hand {
        shape: Some("relax".to_string()),
        position: Some(Position {
            x: 0.25,
            y: -0.5,
            z: 0.0,
            fixed: [true; 3],
        }),
        wrist: Some([0.0, 0.0, 0.0, 1.0]),
    }
}

/// Java's `Math.max`: NaN when either is.
fn java_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else {
        a.max(b)
    }
}

/// `Quaternion.multiplication(a, b)`, components `(x, y, z, w)`.
fn multiply(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    [
        a[3] * b[0] + b[3] * a[0] + a[1] * b[2] - a[2] * b[1],
        a[3] * b[1] + b[3] * a[1] + a[2] * b[0] - a[0] * b[2],
        a[3] * b[2] + b[3] * a[2] + a[0] * b[1] - a[1] * b[0],
        a[3] * b[3] - b[0] * a[0] - a[1] * b[1] - a[2] * b[2],
    ]
}

/// `FittsLaw.getMovementTime`: from `a` to `b`, the largest of the finger, wrist and wrist-orientation distances (at
/// least 0.1), through Fitts' law with a slope from TMP and PWR.
fn movement_time(a: Option<&Hand>, b: Option<&Hand>, tmp: f64, pwr: f64) -> f64 {
    let mut distance = 0.1;
    if let (Some(a), Some(b)) = (a, b) {
        let finger = if a.shape.is_some() && a.shape == b.shape {
            0.0
        } else {
            0.2
        };
        let wrist = match (a.position, b.position) {
            (Some(p), Some(q)) => {
                let (dx, dy, dz) = (q.x - p.x, q.y - p.y, q.z - p.z);
                (dx * dx + dy * dy + dz * dz).sqrt()
            }
            _ => 0.1,
        };
        let orientation = match (a.wrist, b.wrist) {
            (Some(p), Some(q)) => {
                let r = multiply([-p[0], -p[1], -p[2], p[3]], q);
                let norm = (r[0] * r[0] + r[1] * r[1] + r[2] * r[2] + r[3] * r[3]).sqrt();
                let angle = 2.0 * (r[3] / norm).acos();
                let angle = if angle <= std::f64::consts::PI {
                    angle
                } else {
                    2.0 * std::f64::consts::PI - angle
                };
                angle * (std::f64::consts::PI / 4.0)
            }
            _ => 0.0,
        };
        distance = java_max(java_max(java_max(finger, wrist), orientation), 0.1);
    }
    let slope = (0.2 + (1.6 * (1.0 - tmp))) * (1.0 - 0.3 * pwr) * 0.3;
    0.09 + slope * ((distance / 1.0).ln_1p() / 2f64.ln())
}

/// `Functions.changeInterval`.
fn change_interval(x: f64, a: f64, b: f64, c: f64, d: f64) -> f64 {
    if a == b {
        c
    } else {
        (x - a) / (b - a) * (d - c) + c
    }
}

/// The TMP of a preparation or a retraction: half the signal's, in `[0, 1]` terms.
fn half_tmp(tmp: f64) -> f64 {
    change_interval(
        change_interval(tmp, 0.0, 1.0, -1.0, 1.0) * 0.5,
        -1.0,
        1.0,
        0.0,
        1.0,
    )
}

/// `GestureSignal.propagateHand`.
fn propagate_hand(prev: &Hand, next: &mut Hand) {
    if next.shape.is_none() {
        next.shape = prev.shape.clone();
    }
    if next.position.is_none() && prev.position.is_some() {
        next.position = prev.position;
    }
    if next.wrist.is_none() && prev.wrist.is_some() {
        next.wrist = prev.wrist;
    }
}

/// `GestureSignal.propagatePose`.
fn propagate_pose(prev: &Pose, next: &mut Pose) {
    for (from, to) in [(&prev.left, &mut next.left), (&prev.right, &mut next.right)] {
        if let Some(from) = from {
            match to {
                None => *to = Some(from.clone()),
                Some(to) => propagate_hand(from, to),
            }
        }
    }
}

/// When a gesture starts and ends after the realizer's temporizer, and whether it has a gestuary entry (only then
/// does `GestureKeyframeGenerator` give it keyframes). `GestureSignal.schedule` for the case the planner makes, ready
/// and relax given (`:571-668`): poses propagated and scaled by SPC; stroke, preparation and retraction durations by
/// `FittsLaw` from the poses to the default rest pose, which is still the gesture's own when the temporizer
/// schedules it; the stroke shortened to fit between ready and relax, the rest a hold; start = ready − preparation,
/// end = start + the phases; a start ≤ 0 becomes 0, the end staying (`Temporizer.java:143-148`).
pub fn span(signal: &Signal, gestuary: &Gestuary) -> Result<(f64, f64, bool), String> {
    let (Some(ready), Some(relax), None, None) =
        (signal.ready, signal.relax, signal.start, signal.end)
    else {
        return Err(format!(
            "realizer: gesture {} is not timed by ready and relax, not ported in stage 1",
            signal.id
        ));
    };
    let gesture = gestuary.get(&signal.lexeme);
    if gesture.is_some_and(|g| same_ignoring_case(&g.category, "rest")) {
        return Err(format!(
            "realizer: rest gesture {} changes the rest pose, not ported in stage 1",
            signal.id
        ));
    }
    let mut phases: Vec<Pose> = gesture.map(|g| g.phases.clone()).unwrap_or_default();
    for i in 1..phases.len() {
        let (before, after) = phases.split_at_mut(i);
        propagate_pose(&before[i - 1], &mut after[0]);
    }
    let e = &signal.expressive;
    for pose in &mut phases {
        for hand in [&mut pose.left, &mut pose.right].into_iter().flatten() {
            if let Some(position) = &mut hand.position {
                position.apply_spatial(e.spc);
            }
        }
    }
    let rest = rest_hand();
    fn side(pose: &Pose, left: bool) -> Option<&Hand> {
        if left {
            pose.left.as_ref()
        } else {
            pose.right.as_ref()
        }
    }

    // `getStrokeDuration`: between consecutive phases, the slower hand.
    let mut stroke_needed = 0.0;
    for i in 0..phases.len().saturating_sub(1) {
        stroke_needed += java_max(
            movement_time(
                side(&phases[i], false),
                side(&phases[i + 1], false),
                e.tmp,
                e.pwr,
            ),
            movement_time(
                side(&phases[i], true),
                side(&phases[i + 1], true),
                e.tmp,
                e.pwr,
            ),
        );
    }
    // `getPreparationDuration`: from the first phase using each hand, from the rest pose.
    let preparation = |left: bool| {
        phases
            .iter()
            .find_map(|p| side(p, left))
            .map_or(0.0, |hand| {
                movement_time(Some(hand), Some(&rest), half_tmp(e.tmp), e.pwr * 0.6)
            })
    };
    let (lpd, rpd) = (preparation(true), preparation(false));
    let prep = if lpd < rpd { rpd } else { lpd };
    // `getRetractionDuration`: from the last phase but the first using each hand, else from the rest pose, to it.
    let retraction = |left: bool| {
        let from = (1..phases.len())
            .rev()
            .find_map(|i| side(&phases[i], left))
            .unwrap_or(&rest);
        movement_time(Some(from), Some(&rest), half_tmp(e.tmp), e.pwr * 0.6)
    };
    let (lrd, rrd) = (retraction(true), retraction(false));
    let retr = if lrd < rrd { rrd } else { lrd };

    let hold1_to_hold2 = relax - ready;
    let strk = if hold1_to_hold2 < stroke_needed {
        hold1_to_hold2
    } else {
        stroke_needed
    };
    let hold1 = (hold1_to_hold2 - strk) * 0.0;
    let hold2 = hold1_to_hold2 - strk - hold1;
    let start = ready + -prep;
    let end = start + ((((prep + hold1) + strk) + hold2) + retr);
    let start = if start.is_finite() && start > 0.0 {
        start
    } else {
        0.0
    };
    let end = if end.is_finite() && end > 0.0 {
        end
    } else {
        start
    };
    Ok((start, end, gesture.is_some()))
}
