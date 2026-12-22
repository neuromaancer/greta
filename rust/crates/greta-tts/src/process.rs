//! The speech worker as a child process: the other end of [`crate::worker::run`], driven as `AzureTTS.java` does
//! (contract `azuretts.md`, "Worker lifecycle"), with limits where Java waits for ever.

use std::ffi::{OsStr, OsString};
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use crate::protocol::Event;
use crate::worker::{Synthesis, Synthesizer};

/// How long a worker may take to end once its input is closed.
const POLITE: Duration = Duration::from_secs(2);

/// How to do without a worker.
const HINT: &str =
    "to play recorded sentences instead, set GRETA_TTS_REPLAY to their folder, e.g. tests/tts";

/// A worker to start.
#[derive(Debug, Clone)]
pub struct Program {
    /// A path, or a name to look for on the `PATH`.
    pub path: PathBuf,
    pub args: Vec<OsString>,
    /// Its working directory, where it writes its audio files.
    pub dir: PathBuf,
    /// What it finds in its environment besides this program's.
    pub env: Vec<(OsString, OsString)>,
}

impl Program {
    /// The one that `GRETA_TTS_WORKER` names in `worker` (a relative path starts at `repo`), else Greta's Python
    /// worker; both in its folder, as `AzureTTS.workerProcess`.
    pub fn from_env(worker: Option<&OsStr>, repo: &Path) -> Program {
        let python = [
            "run",
            "--project",
            ".",
            "python",
            "-u",
            "azuretts_server.py",
        ];
        let (path, args) = match worker.filter(|name| !name.is_empty()).map(Path::new) {
            None => ("uv".into(), python.map(OsString::from).to_vec()),
            Some(path) if path.components().count() > 1 => (repo.join(path), Vec::new()),
            Some(name) => (name.into(), Vec::new()),
        };
        Program {
            path,
            args,
            dir: repo.join("bin/Common/Data/AzureTTS"),
            env: vec![("PYTHONIOENCODING".into(), "utf-8".into())],
        }
    }
}

/// How long to wait for a worker before it is ended.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// From its start until it is ready.
    pub ready: Duration,
    /// Between two lines of an answer.
    pub answer: Duration,
}

impl Default for Limits {
    /// The first start of the Python worker may install its packages.
    fn default() -> Limits {
        Limits {
            ready: Duration::from_secs(120),
            answer: Duration::from_secs(30),
        }
    }
}

/// A speech worker. It is started when needed, and again after it has ended.
pub struct Worker {
    program: Program,
    limits: Limits,
    /// Where it writes its sound; not Java's file, since both may run side by side.
    audio: PathBuf,
    child: Arc<Mutex<State>>,
    talk: Option<Talk>,
}

/// What is said to a worker that runs, and what it says: its lines, then `None` when it has ended.
struct Talk {
    requests: Sender<Vec<u8>>,
    lines: Receiver<Option<String>>,
}

#[derive(Default)]
struct State {
    stopped: bool,
    /// The worker that runs, and how to tell that it was ended.
    running: Option<(Child, Sender<Option<String>>)>,
}

enum Failure {
    Ended,
    Other(String),
}

impl Worker {
    pub fn new(program: Program, limits: Limits) -> Worker {
        let audio = format!("output-core-{}.wav", std::process::id());
        Worker {
            audio: program.dir.join(audio),
            program,
            limits,
            child: Arc::default(),
            talk: None,
        }
    }

    /// Ends the worker for good, from any thread.
    pub fn stopper(&self) -> Stopper {
        Stopper {
            child: self.child.clone(),
            audio: self.audio.clone(),
        }
    }

    /// Starts the worker; returns once it is ready.
    pub fn start(&mut self) -> Result<(), String> {
        let name = self.program.path.display().to_string();
        let talk = self
            .child
            .lock()
            .unwrap()
            .start(&self.program)
            .map_err(|why| format!("cannot start the speech worker {name}: {why}; {HINT}"))?;
        let deadline = Instant::now() + self.limits.ready;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            let why = match talk.lines.recv_timeout(left) {
                Ok(Some(line)) if line == "ready" => {
                    self.talk = Some(talk);
                    return Ok(());
                }
                Ok(Some(line)) => {
                    log(&line);
                    continue;
                }
                Ok(None) => match self.end() {
                    Some(status) => format!("ended before it was ready ({status})"),
                    None => "was stopped".into(),
                },
                Err(_) => {
                    self.end();
                    format!("was not ready within {:?}", self.limits.ready)
                }
            };
            return Err(format!("the speech worker {name} {why}; {HINT}"));
        }
    }

    /// Asks for one sentence, of a worker that is started if none runs.
    fn ask(&mut self, ssml: &str, voice: &str) -> Result<Synthesis, Failure> {
        if self.talk.is_none() {
            self.start().map_err(Failure::Other)?;
        }
        let talk = self.talk.as_ref().expect("started");
        let file = self.audio.file_name().unwrap_or_default().display();
        let mut request = format!("synth {voice} {file} {}\n", ssml.len()).into_bytes();
        request.extend_from_slice(ssml.as_bytes());
        // If it cannot be sent, the worker has ended, which its lines tell.
        let _ = talk.requests.send(request);
        let mut events = Vec::new();
        loop {
            let line = match talk.lines.recv_timeout(self.limits.answer) {
                Ok(Some(line)) => line,
                Ok(None) => return Err(Failure::Ended),
                Err(_) => {
                    self.end();
                    let limit = self.limits.answer;
                    let why = format!("the speech worker said nothing for {limit:?}");
                    return Err(Failure::Other(why));
                }
            };
            if line == "done" {
                let wav = fs::read(&self.audio)
                    .map_err(|e| Failure::Other(format!("{}: {e}", self.audio.display())))?;
                let _ = fs::remove_file(&self.audio);
                return Ok(Synthesis { wav, events });
            } else if let Some(why) = line.strip_prefix("error ") {
                return Err(Failure::Other(why.to_string()));
            } else if let Some(event) = Event::parse(&line) {
                events.push(event);
            } else {
                log(&line);
            }
        }
    }

    /// Ends the worker that runs, if it was not stopped; how it had ended if it had by itself.
    fn end(&mut self) -> Option<ExitStatus> {
        self.talk = None;
        self.child.lock().unwrap().end()
    }
}

impl Synthesizer for Worker {
    /// A worker that ends meanwhile is started again once, and asked again; one that says nothing for too long is
    /// ended, and the sentence fails.
    fn synthesize(&mut self, ssml: &str, voice: &str) -> Result<Synthesis, String> {
        // A header is split at its spaces.
        if voice.is_empty() || voice.contains(char::is_whitespace) {
            return Err(format!("{voice:?} is no name for a voice"));
        }
        let mut again = true;
        loop {
            match self.ask(ssml, voice) {
                Ok(spoken) => return Ok(spoken),
                Err(Failure::Other(why)) => return Err(why),
                Err(Failure::Ended) => {
                    let status = self.end().ok_or("the speech worker was stopped")?;
                    if !std::mem::take(&mut again) {
                        return Err(format!("the speech worker ended twice ({status})"));
                    }
                    log(&format!("ended ({status})"));
                }
            }
        }
    }
}

impl Drop for Worker {
    /// Closes the worker's input, on which it ends, and gives it a moment to.
    fn drop(&mut self) {
        if let Some(Talk { requests, lines }) = self.talk.take() {
            drop(requests);
            let deadline = Instant::now() + POLITE;
            let left = || deadline.saturating_duration_since(Instant::now());
            while let Ok(Some(line)) = lines.recv_timeout(left()) {
                log(&line);
            }
        }
        self.end();
        // Left by a sentence that was cut short.
        let _ = fs::remove_file(&self.audio);
    }
}

/// Ends a [`Worker`] for good, also while it gets ready or speaks: that sentence fails, and so do those after it.
#[derive(Clone)]
pub struct Stopper {
    child: Arc<Mutex<State>>,
    audio: PathBuf,
}

impl Stopper {
    pub fn stop(&self) {
        let mut state = self.child.lock().unwrap();
        state.stopped = true;
        state.end();
        // Left by a sentence that was cut short; the worker's owner may not get to it any more.
        let _ = fs::remove_file(&self.audio);
    }
}

impl State {
    fn start(&mut self, program: &Program) -> Result<Talk, String> {
        if self.stopped {
            return Err("it was stopped".into());
        }
        let mut command = Command::new(&program.path);
        command
            .args(&program.args)
            .current_dir(&program.dir)
            .envs(program.env.iter().map(|(name, value)| (name, value)))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped());
        // A group of its own, to end it with the programs that it starts: `uv` starts Python. A Ctrl+C in the terminal
        // then reaches this program only, which ends the worker.
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut command, 0);
        let mut child = command.spawn().map_err(|e| e.to_string())?;

        let mut input = child.stdin.take().expect("piped");
        let (requests, inbox) = channel::<Vec<u8>>();
        // Writes beside the reading: a worker that does not read holds up the pipe.
        thread::spawn(move || {
            for request in inbox {
                if input.write_all(&request).is_err() {
                    break;
                }
            }
        });
        let mut output = BufReader::new(child.stdout.take().expect("piped"));
        let (tell, lines) = channel();
        let told = tell.clone();
        thread::spawn(move || {
            let mut line = Vec::new();
            while output.read_until(b'\n', &mut line).is_ok_and(|n| n > 0) {
                let text = String::from_utf8_lossy(&line);
                let text = text.trim_end_matches(['\r', '\n']).to_string();
                if tell.send(Some(text)).is_err() {
                    return;
                }
                line.clear();
            }
            let _ = tell.send(None);
        });
        self.running = Some((child, told));
        Ok(Talk { requests, lines })
    }

    /// Ends the worker that runs; how it ended.
    fn end(&mut self) -> Option<ExitStatus> {
        let (mut child, tell) = self.running.take()?;
        kill(&mut child);
        // On Windows, what `uv` has started may still hold the worker's output open.
        let _ = tell.send(None);
        child.wait().ok()
    }
}

/// Ends the child and all that it has started: its group. A program that is being started right then can miss the
/// signal (seen on macOS), so the group gets another one once the child cannot start any more. The child is not
/// waited for until then, which keeps its number from being given to another group.
#[cfg(unix)]
fn kill(child: &mut Child) {
    let Ok(group) = libc::pid_t::try_from(child.id()) else {
        return;
    };
    // SAFETY: the calls send signals, and write to `info`, which any bytes are fine for.
    unsafe {
        libc::killpg(group, libc::SIGKILL);
        let mut info: libc::siginfo_t = std::mem::zeroed();
        let has_ended = libc::WEXITED | libc::WNOWAIT;
        while libc::waitid(libc::P_PID, child.id(), &mut info, has_ended) == -1
            && std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted
        {}
        libc::killpg(group, libc::SIGKILL);
    }
}

#[cfg(not(unix))]
fn kill(child: &mut Child) {
    let _ = child.kill();
}

fn log(line: &str) {
    eprintln!("greta-core: worker: {line}");
}
