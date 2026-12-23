//! Where she looks when she begins to think of an answer: people look away at most starts of what they say, and an agent
//! that does is interrupted less and told more (Andrist, Mutlu, Gleicher 2013, "Conversational Gaze Aversion for
//! Virtual Agents", 24 people). Java's Greta keeps her eyes on the user.

use crate::draw::RandomDraw;
use crate::face::Direction;

/// The draws for it have this name, so that those of the planner stay the same.
pub const DRAWS: &str = "aside";

/// How often people look away then, and how often upwards and downwards when they do; else to a side.
const AWAY: f64 = 0.731;
const UP: f64 = 0.213;
const DOWN: f64 = 0.295;

/// Where she looks this time; `None` at the user.
pub fn drawn(draw: &mut RandomDraw) -> Option<Direction> {
    let [away, place] = [draw.next_uniform(), draw.next_uniform()];
    let left = (1.0 + UP + DOWN) / 2.0;
    let direction = match place {
        up if up < UP => Direction::Up,
        down if down < UP + DOWN => Direction::Down,
        side if side < left => Direction::Left,
        _ => Direction::Right,
    };
    (away < AWAY).then_some(direction)
}
