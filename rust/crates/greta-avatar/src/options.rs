//! The options of the program.

use std::path::PathBuf;

use crate::characters::{NAMES, find};

pub const USAGE: &str = "\
usage: greta-avatar convert <character>... | --all [--greta <checkout>]

  convert      makes the characters' files for the window, in renderer/characters/, from those of the Ogre player.
               They are for this computer only: do not pass them on.
  --all        all nine of them
  --greta      a Greta checkout, or a folder in one (default: the current folder)";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Options {
    /// A Greta checkout, or a folder in one.
    pub greta: PathBuf,
    pub task: Task,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Task {
    Convert { characters: Vec<&'static str> },
}

impl Options {
    /// The options in `args`, without the program's name.
    pub fn read(args: impl Iterator<Item = String>) -> Result<Options, String> {
        let mut args = args.peekable();
        let mut greta = PathBuf::from(".");
        if args.next_if_eq("convert").is_none() {
            return Err("what should it do?".into());
        }
        let mut characters = Vec::new();
        while let Some(arg) = args.next() {
            let mut value = || args.next().ok_or(format!("{arg} needs a value"));
            match arg.as_str() {
                "--greta" => greta = value()?.into(),
                "--all" => characters.extend(NAMES),
                option if option.starts_with('-') => {
                    return Err(format!("unknown argument {option:?}"));
                }
                name => characters.push(find(name)?),
            }
        }
        if characters.is_empty() {
            return Err("convert needs the name of a character, or --all".into());
        }
        let mut seen = Vec::new();
        characters.retain(|name| {
            let new = !seen.contains(name);
            seen.push(*name);
            new
        });
        Ok(Options {
            greta,
            task: Task::Convert { characters },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(args: &[&str]) -> Result<Options, String> {
        Options::read(args.iter().map(|arg| arg.to_string()))
    }

    #[test]
    fn reads_what_to_convert() {
        let convert = |greta: &str, characters: &[&'static str]| {
            Ok(Options {
                greta: greta.into(),
                task: Task::Convert {
                    characters: characters.to_vec(),
                },
            })
        };
        let two = ["convert", "Lena", "--greta", "/g", "tom", "lena"];
        assert_eq!(read(&two), convert("/g", &["lena", "tom"]));
        assert_eq!(read(&["convert", "--all"]), convert(".", &NAMES));
        assert_eq!(read(&["convert", "tom", "--all"]).unwrap().task, {
            let mut characters = vec!["tom"];
            characters.extend(NAMES.into_iter().filter(|name| *name != "tom"));
            Task::Convert { characters }
        });
    }

    #[test]
    fn says_what_is_wrong() {
        for (args, why) in [
            (&["convert"][..], "--all"),
            (&["convert", "greta"], "\"greta\""),
            (&["convert", "--greta"], "--greta needs a value"),
            (&["convert", "--port", "1"], "\"--port\""),
        ] {
            let error = read(args).unwrap_err();
            assert!(error.contains(why), "{args:?}: {error}");
        }
    }
}
