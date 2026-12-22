//! A character's data, read as the test configuration resolves it (`CharacterManager`, `IniManager`): the
//! character's ini file over `Common/Data/characters/default.ini`, every path relative to `bin/`.

use std::collections::HashMap;
use std::path::Path;

use crate::body::data::{BodyData, Files};
use crate::expressivity::{Expressivity, Qualifiers};
use crate::gesture::Gestuary;
use crate::lexicon::Lexicon;
use crate::realizer::Libraries;
use crate::spine::SpineLibrary;
use crate::xml::read;

/// What the planner, the realizer and the body performer read for one character.
#[derive(Debug, Clone)]
pub struct Character {
    pub lexicon: Lexicon,
    pub baseline: Expressivity,
    pub qualifiers: Qualifiers,
    pub libraries: Libraries,
    pub body: BodyData,
}

/// The default character (`Greta.ini`, `DEFAULT_CHARACTER`).
const DEFAULT_INI: &str = "Common/Data/characters/default.ini";

impl Character {
    /// Reads `LEXICON`, `BASELINE`, `QUALIFIERS`, `GESTUARY`, `HEADGESTURES`, `TORSOGESTURES` and the files of the body
    /// of `ini` (relative to `bin`, e.g. `Common/Data/characters/Camille_deterministic.ini`), each falling back to
    /// `default.ini`; the default file of each is the one `default.ini` names (`getDefaultValueString`).
    pub fn load(bin: &Path, ini: &Path) -> Result<Character, String> {
        let own = read_ini(&bin.join(ini))?;
        let default = read_ini(&bin.join(DEFAULT_INI))?;
        let paths = |key: &str| -> Result<(std::path::PathBuf, std::path::PathBuf), String> {
            let fallback = default
                .get(key)
                .ok_or_else(|| format!("{DEFAULT_INI} has no {key}"))?;
            let current = own.get(key).unwrap_or(fallback);
            Ok((bin.join(current), bin.join(fallback)))
        };
        let (lexicon, default_lexicon) = paths("LEXICON")?;
        let (baseline, default_baseline) = paths("BASELINE")?;
        let (qualifiers, default_qualifiers) = paths("QUALIFIERS")?;
        let (gestuary, default_gestuary) = paths("GESTUARY")?;
        let (heads, default_heads) = paths("HEADGESTURES")?;
        let (torsos, default_torsos) = paths("TORSOGESTURES")?;
        let (hand_shapes, default_hand_shapes) = paths("HANDSHAPE_REPOSITORY")?;
        let body = BodyData::load(&Files {
            skeleton: paths("IK_SKELETON")?.0,
            hand_shapes,
            default_hand_shapes,
            head: paths("HEAD_INTERVALS")?.0,
            torso: paths("TORSO_INTERVALS")?.0,
        })?;
        Ok(Character {
            lexicon: Lexicon::load(&lexicon, &default_lexicon)?,
            baseline: Expressivity::load_baseline(&baseline, &default_baseline)?,
            qualifiers: Qualifiers::load(&qualifiers, &default_qualifiers)?,
            libraries: Libraries {
                gestuary: Gestuary::load(&gestuary, &default_gestuary)?,
                heads: SpineLibrary::heads(&heads, &default_heads)?,
                torsos: SpineLibrary::torsos(&torsos, &default_torsos)?,
                head_turns: body.head,
            },
            body,
        })
    }
}

/// `IniManager.load`: trimmed lines; those starting with `//`, `#` or `;` are comments; `KEY = value` with the key
/// upper-cased and both trimmed; a later key replaces an earlier one.
fn read_ini(path: &Path) -> Result<HashMap<String, String>, String> {
    let mut values = HashMap::new();
    for line in read(path)?.lines() {
        let line = line.trim();
        if line.starts_with("//") || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            let key = key.trim().to_uppercase();
            if !key.is_empty() {
                values.insert(key, value.trim().to_string());
            }
        }
    }
    Ok(values)
}
