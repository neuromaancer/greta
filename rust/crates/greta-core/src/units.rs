//! Units: what may be said, made before it is certain that it will be, after the incremental units of Schlangen and
//! Skantze (A General, Abstract Model of Incremental Dialogue Processing, EACL 2009). Java has nothing like it.
//!
//! A unit is proposed, and made. Once it is to be said, made or not, it stands in the line, and leaves it when its turn
//! comes. Until then it can be revoked, and nobody has noticed it. What a unit holds when it is made, and who makes it,
//! does not matter here.

use std::collections::VecDeque;

use crate::mode::Mode;

struct Unit<T> {
    id: String,
    mode: Mode,
    /// `None` until it is made.
    made: Option<T>,
    /// How many had entered the line before it.
    before: u64,
}

/// The units that are not said yet.
pub struct Units<T> {
    /// Those of which nobody has said that they are to be said.
    proposed: Vec<Unit<T>>,
    /// The others, in their order.
    line: VecDeque<Unit<T>>,
    /// How many have entered the line until now.
    entered: u64,
}

/// A unit whose turn has come.
#[derive(Debug, PartialEq)]
pub struct Turn<T> {
    pub id: String,
    pub mode: Mode,
    pub made: T,
    /// Those that stood before it in the line, which a `replace` takes the place of too.
    pub revoked: Vec<String>,
}

impl<T> Default for Units<T> {
    fn default() -> Units<T> {
        Units {
            proposed: Vec::new(),
            line: VecDeque::new(),
            entered: 0,
        }
    }
}

impl<T> Units<T> {
    pub fn has(&self, id: &str) -> bool {
        let mut all = self.proposed.iter().chain(&self.line);
        all.any(|unit| unit.id == id)
    }

    /// A unit that is to be made. Its id is free ([`Units::has`]).
    pub fn propose(&mut self, id: &str, mode: Mode) {
        self.proposed.push(Unit {
            id: id.to_string(),
            mode,
            made: None,
            before: 0,
        });
    }

    /// What has become of a unit; nothing if it was revoked meanwhile.
    pub fn made(&mut self, id: &str, made: T) {
        let mut all = self.proposed.iter_mut().chain(&mut self.line);
        if let Some(unit) = all.find(|unit| unit.id == id) {
            unit.made = Some(made);
        }
    }

    /// Puts a unit at the end of the line. False if none of this id is waiting for that.
    pub fn play(&mut self, id: &str) -> bool {
        let at = self.proposed.iter().position(|unit| unit.id == id);
        if let Some(at) = at {
            let mut unit = self.proposed.remove(at);
            unit.before = self.entered;
            self.entered += 1;
            self.line.push_back(unit);
        }
        at.is_some()
    }

    /// How many have entered the line until now, for [`Units::revoke_line`].
    pub fn entered(&self) -> u64 {
        self.entered
    }

    /// Takes a unit away. False if there is none of this id, or no longer.
    pub fn revoke(&mut self, id: &str) -> bool {
        let there = self.has(id);
        self.proposed.retain(|unit| unit.id != id);
        self.line.retain(|unit| unit.id != id);
        there
    }

    /// Takes away those of the first `entered` ones that are still in the line, and tells which.
    pub fn revoke_line(&mut self, entered: u64) -> Vec<String> {
        let behind = self.line.partition_point(|unit| unit.before < entered);
        self.line.drain(..behind).map(|unit| unit.id).collect()
    }

    /// Takes all away, and tells which: those in the line first.
    pub fn revoke_all(&mut self) -> Vec<String> {
        let all = self.line.drain(..).chain(self.proposed.drain(..));
        all.map(|unit| unit.id).collect()
    }

    /// The next unit to say; `over`: whether what is being said comes to its end. A `replace` does not wait for that, nor
    /// for those before it; a `blend` waits for nobody, and nobody for it. The others go in their order: one that is not
    /// made yet holds up those behind it.
    pub fn turn(&mut self, over: bool) -> Option<Turn<T>> {
        let made = |wanted: fn(Mode) -> bool| {
            let mut line = self.line.iter();
            line.position(|unit| unit.made.is_some() && wanted(unit.mode))
        };
        let mut revoked = Vec::new();
        let at = if let Some(at) = made(|mode| matches!(mode, Mode::Replace(_))) {
            revoked.extend(self.line.drain(..at).map(|unit| unit.id));
            0
        } else {
            made(|mode| mode == Mode::Blend).or_else(|| self.next_appended().filter(|_| over))?
        };
        let Unit { id, mode, made, .. } = self.line.remove(at)?;
        Some(Turn {
            id,
            mode,
            made: made?,
            revoked,
        })
    }

    /// Whether the next unit waits for nothing but the end of what is being said.
    pub fn waits_for_the_end(&self) -> bool {
        self.next_appended().is_some()
    }

    /// The place of the unit that follows what is being said, if it is made.
    fn next_appended(&self) -> Option<usize> {
        let mut line = self.line.iter();
        let next = line.position(|unit| unit.mode != Mode::Blend)?;
        let unit = &self.line[next];
        (unit.mode == Mode::Append && unit.made.is_some()).then_some(next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mode::Reaction;

    const REPLACE: Mode = Mode::Replace(Reaction::None);

    /// Units in the line, in this order; those with a `!` are not made yet. Each holds its own name.
    fn line(units: &[(&'static str, Mode)]) -> Units<&'static str> {
        let mut line = Units::default();
        for (name, mode) in units {
            let id = name.trim_end_matches('!');
            line.propose(id, *mode);
            assert!(line.play(id));
            if !name.ends_with('!') {
                line.made(id, id);
            }
        }
        line
    }

    /// The ids of those whose turn it is, each with those that it revokes.
    fn turns(units: &mut Units<&'static str>, over: bool) -> Vec<(String, Vec<String>)> {
        let turns = std::iter::from_fn(|| units.turn(over));
        turns.map(|turn| (turn.id, turn.revoked)).collect()
    }

    fn alone(ids: &[&str]) -> Vec<(String, Vec<String>)> {
        ids.iter().map(|id| (id.to_string(), Vec::new())).collect()
    }

    #[test]
    fn they_go_in_the_order_in_which_they_were_played() {
        let mut units = Units::default();
        for id in ["a", "b", "c"] {
            units.propose(id, Mode::Append);
        }
        // Made in another order, and `b` never played.
        for id in ["c", "b", "a"] {
            units.made(id, id);
        }
        assert!(units.play("c") && units.play("a"));
        assert!(!units.play("a"), "it stands there already");
        assert_eq!(turns(&mut units, false), []);
        assert!(units.waits_for_the_end());
        assert_eq!(turns(&mut units, true), alone(&["c", "a"]));
        assert!(units.has("b") && !units.has("a") && !units.waits_for_the_end());
    }

    #[test]
    fn one_that_is_not_made_holds_up_the_others() {
        let mut units = line(&[("a!", Mode::Append), ("b", Mode::Append)]);
        assert_eq!(turns(&mut units, true), []);
        assert!(!units.waits_for_the_end());
        units.made("a", "a");
        assert_eq!(turns(&mut units, true), alone(&["a", "b"]));
    }

    #[test]
    fn it_no_longer_does_when_it_is_revoked() {
        let mut units = line(&[("a!", Mode::Append), ("b", Mode::Append)]);
        assert!(units.revoke("a"));
        assert!(!units.revoke("a"));
        units.made("a", "a");
        assert_eq!(turns(&mut units, true), alone(&["b"]));
    }

    #[test]
    fn a_blend_waits_for_nobody() {
        let mut units = line(&[("a!", Mode::Append), ("nod", Mode::Blend)]);
        assert_eq!(turns(&mut units, false), alone(&["nod"]));
        let mut units = line(&[("nod!", Mode::Blend), ("a", Mode::Append)]);
        assert_eq!(turns(&mut units, true), alone(&["a"]));
    }

    #[test]
    fn a_replace_takes_the_place_of_those_before_it() {
        let units = [
            ("a", Mode::Append),
            ("b!", Mode::Append),
            ("r", REPLACE),
            ("c", Mode::Append),
        ];
        let mut units = line(&units);
        units.propose("other", Mode::Append);
        let first = ("r".to_string(), vec!["a".to_string(), "b".to_string()]);
        assert_eq!(turns(&mut units, false), [first]);
        assert_eq!(turns(&mut units, true), alone(&["c"]));
        assert!(units.has("other"));
    }

    /// Until it is made, what is before it goes on, and what is behind it waits.
    #[test]
    fn a_replace_that_is_not_made_yet_stops_nothing() {
        let mut units = line(&[("a", Mode::Append), ("r!", REPLACE), ("c", Mode::Append)]);
        assert_eq!(turns(&mut units, true), alone(&["a"]));
        units.made("r", "r");
        assert_eq!(turns(&mut units, true), alone(&["r", "c"]));
    }

    /// What comes into the line later is not meant by who wanted the others away.
    #[test]
    fn the_line_can_be_revoked_as_it_was_before() {
        let mut units = line(&[("a", Mode::Append), ("b", Mode::Append)]);
        assert_eq!(turns(&mut units, true).len(), 2);
        for id in ["c", "d", "e"] {
            units.propose(id, Mode::Append);
        }
        units.play("d");
        let before = units.entered();
        units.play("c");
        assert_eq!(units.revoke_line(before), ["d"]);
        assert_eq!(units.revoke_line(before), [""; 0]);
        assert!(units.has("c") && units.has("e"));
    }

    #[test]
    fn all_can_be_revoked_or_the_line_alone() {
        let units = || {
            let mut units = line(&[("a", Mode::Append), ("b!", Mode::Append)]);
            units.propose("c", Mode::Append);
            units
        };
        let mut some = units();
        assert_eq!(some.revoke_line(some.entered()), ["a", "b"]);
        assert!(some.has("c"));
        let mut all = units();
        assert_eq!(all.revoke_all(), ["a", "b", "c"]);
        assert!(!all.has("c"));
    }
}
