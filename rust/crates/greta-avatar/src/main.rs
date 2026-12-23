//! The agent's picture without Java: makes the characters' files for the window in Godot (`BUILD.md`).

use std::process::ExitCode;

use greta_avatar::characters::{checkout, convert};
use greta_avatar::options::{Options, Task, USAGE};

fn main() -> ExitCode {
    let options = match Options::read(std::env::args().skip(1)) {
        Ok(options) => options,
        Err(why) => {
            eprintln!("greta-avatar: {why}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    match run(options) {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("greta-avatar: {why}");
            ExitCode::FAILURE
        }
    }
}

fn run(options: Options) -> Result<(), String> {
    let repo = checkout(&options.greta)?;
    match options.task {
        Task::Convert { characters } => {
            for name in characters {
                println!("greta-avatar: made {}", convert(&repo, name)?.display());
            }
        }
    }
    Ok(())
}
