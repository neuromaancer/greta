//! Time references of FML and BML, kept unresolved until the temporizer (`SynchPoint.java`).

use crate::fml::FmlError;

/// One reference of a time marker, as `SynchPoint` holds it.
#[derive(Debug, Clone, PartialEq)]
pub enum TimeRef {
    /// An absolute time in seconds.
    Value(f64),
    /// The time of `target` (`"<id>:<marker>"`, e.g. `"s1:tm4"`) plus `offset` seconds.
    Sync { target: String, offset: f64 },
    /// No reference: the temporizer decides.
    Unset,
}

impl TimeRef {
    /// Reads a synch point the way `SynchPoint.parse` does (`SynchPoint.java:207-279`): the target name is the run
    /// that starts at the first letter (with the digits glued before it) and ends at the last letter (with the digits
    /// glued after it); every number around it is summed into the offset. `"s1:tm4+0.5"` → `s1:tm4` + 0.5, `"0.0"` →
    /// 0. Time constraints (`before(`, `after(`, `around(`, `at(`) and parentheses are not supported in stage 1.
    pub fn parse(text: &str) -> Result<TimeRef, FmlError> {
        if text.contains(['(', ')']) {
            return Err(FmlError::Unsupported(format!(
                "time constraint or parentheses in {text:?}"
            )));
        }
        let chars: Vec<char> = text.chars().collect();
        let len = chars.len();
        let Some(letter) = chars.iter().position(|&c| !is_sign_or_number(c)) else {
            return Ok(TimeRef::Value(sum(text)?));
        };
        let mut first = letter;
        while first > 0 && is_number(chars[first - 1]) {
            first -= 1;
        }
        let mut last = len - 1;
        while last > first && is_sign_or_number(chars[last]) {
            last -= 1;
        }
        last += 1;
        while last < len && is_number(chars[last]) {
            last += 1;
        }
        let target: String = chars[first..last].iter().collect();
        let rest: String = chars[..first]
            .iter()
            .chain(['+', '0', '+'].iter())
            .chain(chars[last..].iter())
            .collect();
        Ok(TimeRef::Sync {
            target,
            offset: sum(&rest)?,
        })
    }
}

fn is_number(c: char) -> bool {
    c.is_ascii_digit() || c == '.'
}

fn is_sign_or_number(c: char) -> bool {
    is_number(c) || matches!(c, ' ' | '+' | '-')
}

/// `SynchPoint.valueOf` without parentheses: spaces removed, each number added with the last sign read before it.
fn sum(formula: &str) -> Result<f64, FmlError> {
    let chars: Vec<char> = formula.chars().filter(|&c| c != ' ').collect();
    let mut result = 0.0;
    let mut sign = 1.0;
    let mut i = 0;
    while i < chars.len() {
        let start = i;
        while i < chars.len() && is_number(chars[i]) {
            i += 1;
        }
        if i > start {
            let number: String = chars[start..i].iter().collect();
            let value: f64 = number.parse().map_err(|_| {
                FmlError::Xml(format!(
                    "{number:?} is not a number in the time reference {formula:?}"
                ))
            })?;
            result += sign * value;
        }
        match chars.get(i) {
            Some('+') => sign = 1.0,
            Some('-') => sign = -1.0,
            _ => {}
        }
        i += 1;
    }
    Ok(result)
}
