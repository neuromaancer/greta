//! FML → intentions (`FMLTranslator.FMLToIntentions`, `Speech.readFromXML`).
//!
//! Contract: `docs/rust-port/contracts/fml-to-intentions.md`. Parsing only: no time is resolved, nothing is random.
//! Stage 1 reads the subset the 16 files of `tests/fml/` use and answers [`FmlError::Unsupported`] for the rest.

use std::fmt;

use roxmltree::{Document, Node};

use crate::time::TimeRef;

/// One intention given to the planner, in document order.
#[derive(Debug, Clone, PartialEq)]
pub struct Intention {
    pub id: String,
    /// Java's `getName()`: `speech`, `boundary`, `laugh`, `emotion`, or the element name of any other function.
    pub name: String,
    /// Java's `getType()`: `speech`, the boundary type (`LL`), `laugh`, or the function's `type` attribute.
    pub kind: String,
    pub start: TimeRef,
    pub end: TimeRef,
    pub importance: f64,
    /// A `deictic`'s `target` attribute (`""` when absent); `None` for every other intention.
    pub target: Option<String>,
    pub body: Body,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Body {
    Speech(Speech),
    /// A boundary of the speech whose id is `speech`.
    Boundary {
        kind: BoundaryKind,
        speech: String,
    },
    Laugh {
        intensity: f64,
    },
    Emotion {
        intensity: f64,
    },
    Basic,
}

/// Boundary types of `Boundary.java`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoundaryKind {
    L,
    H,
    LL,
    LH,
    HL,
    HH,
}

impl BoundaryKind {
    /// `Boundary.typeOf`: case ignored; anything else is `LL`.
    pub fn of(text: &str) -> BoundaryKind {
        use BoundaryKind::*;
        [L, H, LL, LH, HL, HH]
            .into_iter()
            .find(|kind| kind.as_str().eq_ignore_ascii_case(text))
            .unwrap_or(LL)
    }

    pub fn as_str(self) -> &'static str {
        match self {
            BoundaryKind::L => "L",
            BoundaryKind::H => "H",
            BoundaryKind::LL => "LL",
            BoundaryKind::LH => "LH",
            BoundaryKind::HL => "HL",
            BoundaryKind::HH => "HH",
        }
    }

    /// Duration in seconds of a boundary without `end` (`Boundary.java:38`).
    pub fn default_duration(self) -> f64 {
        if self == BoundaryKind::L { 0.3 } else { 0.5 }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Speech {
    pub id: String,
    pub language: String,
    /// Text, time markers and boundaries in speaking order, without Java's implicit `start` and `end` markers.
    pub parts: Vec<SpeechPart>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SpeechPart {
    /// Text, runs of ASCII whitespace collapsed to one space (Java's `\s+`).
    Text(String),
    /// A `<tm id>` time marker.
    Mark(String),
    /// The boundary of this id, placed right after the marker its start names, with the duration in seconds that
    /// the SSML `<break>` gets.
    Boundary { id: String, duration: f64 },
}

#[derive(Debug, Clone, PartialEq)]
pub enum FmlError {
    /// Not well-formed XML, or an attribute that should be a number and is not.
    Xml(String),
    /// Valid FML outside the subset stage 1 supports.
    Unsupported(String),
    /// The id of a function without `type` that Java turns into a `null` intention (not an emotion, laugh or
    /// deictic). Decided 2026-12-20: the request is dropped.
    MissingType(String),
}

impl fmt::Display for FmlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FmlError::Xml(message) => write!(f, "invalid FML: {message}"),
            FmlError::Unsupported(message) => write!(f, "FML not supported yet: {message}"),
            FmlError::MissingType(id) => write!(f, "FML function {id} has no type"),
        }
    }
}

impl std::error::Error for FmlError {}

/// What the FML receiver reads on the root element (`CancelableFMLReceiver.java:97-118`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Root {
    /// The request id, when the root gives one.
    pub id: Option<String>,
    /// The other attributes (`name="value"`), except a `composition` that Java reads as `blend`, the only mode of
    /// stage 1.
    pub ignored: Vec<String>,
}

/// Reads the root element of an FML document.
pub fn root(xml: &str) -> Result<Root, FmlError> {
    let document = Document::parse(xml).map_err(|e| FmlError::Xml(e.to_string()))?;
    let root = document.root_element();
    let ignored = root
        .attributes()
        .filter(|a| match a.name() {
            "id" => false,
            // `CompositionType.interpret`: exact names, anything else is `blend`.
            "composition" => matches!(a.value(), "replace" | "append"),
            _ => true,
        })
        .map(|a| format!("{}={:?}", a.name(), a.value()))
        .collect();
    Ok(Root {
        id: root.attribute("id").map(str::to_string),
        ignored,
    })
}

/// Reads an FML document into its intentions: for each `<speech>` of `<bml>`, the speech then its boundaries; then
/// each function of `<fml>`. The root's name is not checked.
pub fn parse(xml: &str) -> Result<Vec<Intention>, FmlError> {
    let document = Document::parse(xml).map_err(|e| FmlError::Xml(e.to_string()))?;
    let mut intentions = Vec::new();
    for child in elements(document.root_element()) {
        if named(child, "bml") {
            for speech in elements(child).filter(|node| named(*node, "speech")) {
                read_speech(speech, &mut intentions)?;
            }
        } else if named(child, "fml") {
            for function in elements(child) {
                if let Some(intention) = read_function(function)? {
                    intentions.push(intention);
                }
            }
        }
    }
    Ok(intentions)
}

pub(crate) fn elements<'a, 'input>(
    node: Node<'a, 'input>,
) -> impl Iterator<Item = Node<'a, 'input>> {
    node.children().filter(Node::is_element)
}

/// `XMLTree.isNamed`: local name, case ignored.
pub(crate) fn named(node: Node, name: &str) -> bool {
    same_ignoring_case(node.tag_name().name(), name)
}

/// Java's `equalsIgnoreCase`.
pub(crate) fn same_ignoring_case(a: &str, b: &str) -> bool {
    a.chars()
        .flat_map(char::to_lowercase)
        .eq(b.chars().flat_map(char::to_lowercase))
}

/// An attribute that is present and not empty (Java tests `getAttribute(name).isEmpty()`).
fn non_empty<'a>(node: Node<'a, '_>, name: &str) -> Option<&'a str> {
    node.attribute(name).filter(|value| !value.is_empty())
}

/// `XMLTree.getAttributeNumber` (`Double.parseDouble`, which ignores surrounding whitespace).
fn number(node: Node, name: &str) -> Result<Option<f64>, FmlError> {
    node.attribute(name)
        .map(|text| {
            text.trim().parse().map_err(|_| {
                FmlError::Xml(format!(
                    "attribute {name} of <{}> is not a number: {text:?}",
                    node.tag_name().name()
                ))
            })
        })
        .transpose()
}

fn time(node: Node, name: &str) -> Result<TimeRef, FmlError> {
    node.attribute(name)
        .map_or(Ok(TimeRef::Unset), TimeRef::parse)
}

/// `FMLTranslator.java:93-187`.
fn read_function(function: Node) -> Result<Option<Intention>, FmlError> {
    let element = function.tag_name().name();
    let Some(id) = function.attribute("id") else {
        eprintln!("greta-core: FML function {element} has no id, it is ignored");
        return Ok(None);
    };
    for name in ["certainty", "world", "ideationalunit"] {
        if named(function, name) {
            return Err(FmlError::Unsupported(format!(
                "function <{element}> ({id})"
            )));
        }
    }
    if function.has_attribute("character") {
        return Err(FmlError::Unsupported(format!(
            "character attribute of {id}"
        )));
    }
    let start = time(function, "start")?;
    let end = time(function, "end")?;
    let importance = number(function, "importance")?.unwrap_or(0.5);
    let kind = function.attribute("type");
    let mut intention = Intention {
        id: id.to_string(),
        name: element.to_string(),
        kind: kind.unwrap_or("").to_string(),
        start,
        end,
        importance,
        target: None,
        body: Body::Basic,
    };
    if named(function, "emotion") {
        let regulation = function.attribute("regulation").unwrap_or("");
        if same_ignoring_case(regulation, "fake") || same_ignoring_case(regulation, "inhibited") {
            return Err(FmlError::Unsupported(format!(
                "regulation {regulation:?} of {id}"
            )));
        }
        intention.name = "emotion".to_string();
        intention.body = Body::Emotion {
            intensity: number(function, "intensity")?.unwrap_or(1.0),
        };
    } else if named(function, "laugh") {
        intention.name = "laugh".to_string();
        intention.kind = "laugh".to_string();
        intention.importance = 0.5;
        intention.body = Body::Laugh {
            intensity: number(function, "intensity")?.unwrap_or(0.5),
        };
    } else if element == "deictic" {
        intention.target = Some(function.attribute("target").unwrap_or("").to_string());
    } else if kind.is_none() {
        return Err(FmlError::MissingType(id.to_string()));
    }
    Ok(Some(intention))
}

/// `Speech.readFromXML` (`Speech.java:528-749`) and `FMLTranslator.java:75-91`: pushes the speech, then its
/// boundaries in document order.
fn read_speech(node: Node, intentions: &mut Vec<Intention>) -> Result<(), FmlError> {
    let id = node.attribute("id").unwrap_or("").to_string();
    if id.is_empty() {
        eprintln!("greta-core: a speech has an empty identifier");
    }
    if non_empty(node, "ref").is_some() {
        return Err(FmlError::Unsupported(format!("audio ref of speech {id}")));
    }
    let language = non_empty(node, "language").unwrap_or("english").to_string();
    let start = non_empty(node, "start").map_or(Ok(TimeRef::Value(0.0)), TimeRef::parse)?;
    let end = non_empty(node, "end").map_or(Ok(TimeRef::Unset), TimeRef::parse)?;

    let mut parts = Vec::new();
    let mut boundaries = Vec::new();
    for child in node.children() {
        if child.is_text() {
            add_text(&mut parts, child.text().unwrap_or(""));
        } else if !child.is_element() {
            return Err(FmlError::Unsupported(format!(
                "comment or processing instruction in speech {id}"
            )));
        } else if named(child, "boundary") {
            if let Some(boundary) = read_boundary(child, &id)? {
                boundaries.push(boundary);
            }
        } else if named(child, "tm") {
            let Some(mark) = non_empty(child, "id") else {
                eprintln!("greta-core: a time marker of speech {id} has no id, it is ignored");
                continue;
            };
            if non_empty(child, "time").is_some() {
                return Err(FmlError::Unsupported(format!(
                    "time of marker {mark} in speech {id}"
                )));
            }
            parts.push(SpeechPart::Mark(mark.to_string()));
        } else if !named(child, "description") {
            return Err(FmlError::Unsupported(format!(
                "<{}> in speech {id}",
                child.tag_name().name()
            )));
        }
    }
    for boundary in &boundaries {
        let after = mark_index(&parts, &id, &boundary.start).ok_or_else(|| {
            FmlError::Unsupported(format!(
                "boundary {} does not start at a marker of speech {id}",
                boundary.id
            ))
        })?;
        let Body::Boundary { kind, .. } = boundary.body else {
            unreachable!("read_boundary makes boundaries")
        };
        let duration = boundary_duration(&boundary.id, kind, &boundary.start, &boundary.end);
        let part = SpeechPart::Boundary {
            id: boundary.id.clone(),
            duration,
        };
        parts.insert(after + 1, part);
    }

    intentions.push(Intention {
        id: id.clone(),
        name: "speech".to_string(),
        kind: "speech".to_string(),
        start,
        end,
        importance: 0.5,
        target: None,
        body: Body::Speech(Speech {
            id,
            language,
            parts,
        }),
    });
    intentions.extend(boundaries);
    Ok(())
}

/// `Speech.addSpeechElement` for a string: joined with `" "` to a text right before it, then whitespace collapsed.
fn add_text(parts: &mut Vec<SpeechPart>, text: &str) {
    if let Some(SpeechPart::Text(previous)) = parts.last_mut() {
        *previous = collapse_whitespace(&format!("{previous} {text}"));
    } else {
        parts.push(SpeechPart::Text(collapse_whitespace(text)));
    }
}

/// Java's `replaceAll("\\s+", " ")`: `\s` is `[ \t\n\x0B\f\r]`, not Unicode whitespace.
fn collapse_whitespace(text: &str) -> String {
    let mut collapsed = String::with_capacity(text.len());
    let mut in_space = false;
    for c in text.chars() {
        if matches!(c, ' ' | '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r') {
            if !in_space {
                collapsed.push(' ');
            }
            in_space = true;
        } else {
            collapsed.push(c);
            in_space = false;
        }
    }
    collapsed
}

/// `Boundary.getDuration()` (`Boundary.java:102-126`) as it is when the TTS reads the speech, before the boundary is
/// timed: the end's offset when it names `<id>:start`, the difference of the offsets when start and end name the same
/// marker, else (or when negative) the type's default.
fn boundary_duration(id: &str, kind: BoundaryKind, start: &TimeRef, end: &TimeRef) -> f64 {
    let duration = match (start, end) {
        (_, TimeRef::Sync { target, offset })
            if same_ignoring_case(target, &format!("{id}:start")) =>
        {
            *offset
        }
        (
            TimeRef::Sync {
                target: from,
                offset: before,
            },
            TimeRef::Sync { target, offset },
        ) if same_ignoring_case(target, from) => offset - before,
        _ => -1.0,
    };
    if duration < 0.0 {
        kind.default_duration()
    } else {
        duration
    }
}

/// `Speech.indexOfTimeMarkerCorrespondingToStartOf`: the marker named by a start `"<speech>:<marker>"`, case ignored.
/// Java appends a boundary whose start names no marker of this speech, and throws when the name has no `:`; stage 1
/// refuses both (`None`).
fn mark_index(parts: &[SpeechPart], speech: &str, start: &TimeRef) -> Option<usize> {
    let TimeRef::Sync { target, .. } = start else {
        return None;
    };
    let (source, marker) = target.split_once(':')?;
    if !same_ignoring_case(source, speech) {
        return None;
    }
    parts
        .iter()
        .position(|part| matches!(part, SpeechPart::Mark(name) if same_ignoring_case(name, marker)))
}

/// `Speech.java:613-648`: a boundary without `id` or `start` is skipped with an error log.
fn read_boundary(node: Node, speech: &str) -> Result<Option<Intention>, FmlError> {
    let Some(id) = non_empty(node, "id") else {
        eprintln!("greta-core: a boundary of speech {speech} has no id, it is ignored");
        return Ok(None);
    };
    let Some(start) = non_empty(node, "start") else {
        eprintln!("greta-core: boundary {id} has no start, it is ignored");
        return Ok(None);
    };
    let kind = BoundaryKind::of(node.attribute("type").unwrap_or(""));
    let end = match non_empty(node, "end") {
        Some(end) => TimeRef::parse(end)?,
        None if node.has_attribute("duration") => {
            return Err(FmlError::Unsupported(format!("duration of boundary {id}")));
        }
        None => TimeRef::Sync {
            target: format!("{id}:start"),
            offset: kind.default_duration(),
        },
    };
    Ok(Some(Intention {
        id: id.to_string(),
        name: "boundary".to_string(),
        kind: kind.as_str().to_string(),
        start: TimeRef::parse(start)?,
        end,
        importance: 0.5,
        target: None,
        body: Body::Boundary {
            kind,
            speech: speech.to_string(),
        },
    }))
}
