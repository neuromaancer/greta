//! The options of the program.

use std::path::PathBuf;

use greta_bus::broker::Listen;

/// Camille, as `Configurations/Minimal/deterministic.ini` sets her.
const CHARACTER: &str = "Common/Data/characters/Camille_deterministic.ini";

pub const USAGE: &str = "\
usage: greta-core [--greta <checkout>] [--character <file>] [--port 61613] [--listen <address>]
       greta-core --shadow [--host localhost] [--port 61613] [--greta <checkout>] [--character <file>]

  --greta      a Greta checkout, or a folder in one (default: the current folder)
  --character  the character's file, relative to bin/ (default: Camille, as in the tests)
  --port       the port that clients connect to, or Greta's with --shadow; 0 for any free one
  --listen     an address of this machine for clients on others too, 0.0.0.0 for all of them (default: this machine
               only). There is no password: whoever reaches the port can make the agent speak.
  --shadow     beside a Java Greta: hears what is sent to it, answers on the greta.shadow. topics";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Options {
    /// A Greta checkout, or a folder in one.
    pub greta: PathBuf,
    /// The character's file, relative to `bin/` as Java's.
    pub character: PathBuf,
    pub port: u16,
    pub place: Place,
}

/// Where the core finds its clients.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Place {
    /// On a broker of its own, instead of Java's Greta.
    Alone { listen: Listen },
    /// On the broker of a Greta that runs, where it publishes beside it.
    Shadow { host: String },
}

impl Options {
    /// The options in `args`, without the program's name.
    pub fn read(mut args: impl Iterator<Item = String>) -> Result<Options, String> {
        let mut options = Options {
            greta: ".".into(),
            character: CHARACTER.into(),
            port: 61613,
            place: Place::Alone {
                listen: Listen::ThisMachine,
            },
        };
        let (mut shadow, mut host, mut listen) = (false, None, None);
        while let Some(arg) = args.next() {
            let mut value = || args.next().ok_or(format!("{arg} needs a value"));
            let bad = |text: &str| format!("bad {arg} {text:?}");
            match arg.as_str() {
                "--greta" => options.greta = value()?.into(),
                "--character" => options.character = value()?.into(),
                "--port" => {
                    let text = value()?;
                    options.port = text.parse().map_err(|_| bad(&text))?;
                }
                "--listen" => {
                    let text = value()?;
                    listen = Some(Listen::Address(text.parse().map_err(|_| bad(&text))?));
                }
                "--shadow" => shadow = true,
                "--host" => host = Some(value()?),
                _ => return Err(format!("unknown argument {arg:?}")),
            }
        }
        options.place = match (shadow, host, listen) {
            (false, None, listen) => Place::Alone {
                listen: listen.unwrap_or(Listen::ThisMachine),
            },
            (true, host, None) => Place::Shadow {
                host: host.unwrap_or("localhost".into()),
            },
            (false, Some(_), _) => return Err("--host goes with --shadow".into()),
            (true, _, Some(_)) => return Err("--listen does not go with --shadow".into()),
        };
        Ok(options)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(args: &[&str]) -> Result<Options, String> {
        Options::read(args.iter().map(|arg| arg.to_string()))
    }

    #[test]
    fn alone_on_this_machine_by_default() {
        let expected = Options {
            greta: ".".into(),
            character: "Common/Data/characters/Camille_deterministic.ini".into(),
            port: 61613,
            place: Place::Alone {
                listen: Listen::ThisMachine,
            },
        };
        assert_eq!(read(&[]), Ok(expected));
    }

    #[test]
    fn reads_its_options() {
        let args = "--greta /g --character c.ini --port 0 --listen 0.0.0.0";
        let args: Vec<&str> = args.split(' ').collect();
        let expected = Options {
            greta: "/g".into(),
            character: "c.ini".into(),
            port: 0,
            place: Place::Alone {
                listen: Listen::Address([0, 0, 0, 0].into()),
            },
        };
        assert_eq!(read(&args), Ok(expected));
        let place = |args: &[&str]| read(args).unwrap().place;
        let shadow = |host: &str| Place::Shadow { host: host.into() };
        assert_eq!(place(&["--shadow"]), shadow("localhost"));
        assert_eq!(place(&["--shadow", "--host", "h"]), shadow("h"));
        assert_eq!(place(&["--host", "h", "--shadow"]), shadow("h"));
    }

    #[test]
    fn says_what_is_wrong() {
        for (args, why) in [
            (&["--port", "x"][..], "\"x\""),
            (&["--port", "65536"], "\"65536\""),
            (&["--port"], "--port needs a value"),
            (&["--listen", "here"], "\"here\""),
            (&["--other"], "--other"),
            (&["x"], "\"x\""),
            (&["--host", "h"], "--host goes with --shadow"),
            (
                &["--shadow", "--listen", "::"],
                "--listen does not go with --shadow",
            ),
        ] {
            let error = read(args).unwrap_err();
            assert!(error.contains(why), "{args:?}: {error}");
        }
    }
}
