# The headless path without Java (step 8) Implementation Plan

> **For agentic workers:** Implement this plan task by task with the `test-driven-development` skill, and use `verification-before-completion` before marking a task done. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `greta-core`, started alone, answers clients on the real topics, with real speech, and no Java runs.

**Architecture:** `greta-bus` gets a small STOMP broker on a thread of its own; `greta-core` starts it and connects to
it like any client. Planning and speech move out of the loop that sends the frames, onto a second thread, so that a
cancel acts at once. The voice comes from the recordings or from the Python worker that Java uses today.

**Tech Stack:** Rust 2024 workspace in `rust/`, no new crate. `greta-bus` takes `bytes` and `tokio-util` from the
workspace as normal dependencies, `greta-tts` takes `libc` on Unix, and the workspace's `tokio` gets the features `sync`
and `io-util`.

**Spec:** `docs/rust-port/contracts/stomp-broker.md` (rules K1 to K10, B1 to B8) and `headless-core-switch.md`, reviewed
2026-12-22. For pitch accents `fml-to-intentions.md`, for the worker `azuretts-worker.md` and `azuretts.md`.

## Global Constraints

- Branch `rust-port` only. Commit as `git -c core.hooksPath=tools/git-hooks commit`, Conventional Commits, no AI
  attribution. **Push `rust-port` at the end of each task**; let a CI run that matters finish first, since a push
  cancels it.
- Before each commit: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` (in `rust/`),
  `uv run pytest` (repo root).
- A commit never mixes moving code with changing behaviour.
- No Java code, configuration or script changes. `clients/python`, `tests/golden/`, `tests/tts/`, `tests/fml/`,
  `tests/tolerances.toml`, `tests/reference.py`, `tests/test_reference.py` and `tests.yml` are not touched. Never set
  `GRETA_TTS_RECORD`.
- Every test runs on Windows, Linux and macOS, unless it says Unix. Tests take port 0 (any free one), never 61613.
- No test waits for a fixed time where it can wait for an event.
- Only one Greta at a time (port 61613); stop only what you started, by its PID.
- Log lines begin with `greta-core: `, those of the broker with `broker: `. No line and no header holds the machine's
  name.
- A contradiction with a contract is written into the contract in the same commit.

## Decisions the contracts leave open

1. **A busy port is found by connecting to it**, on `127.0.0.1` and `::1`, before anything is loaded, and by the bind at
   the end. The bind is not enough: on macOS a second program can bind `127.0.0.1:61613` while ActiveMQ listens on all
   addresses (tried on 2026-12-22, with the socket option that tokio sets on Unix), and clients would be split between
   both. Binding early without listening is no way out: a client then waits instead of being refused (same trial).
2. **`--listen <address>` replaces this machine**, it does not add to it; the core connects to the address it listens
   on, or to `127.0.0.1` when that is a wildcard. Without IPv6, `127.0.0.1` alone will do. `--port 0` takes a free port.
3. **A client is cut off** when more than 64 MiB already wait for it before a new message; so one message of 64 MiB
   always passes (K9 and B3).
4. **After an `ERROR` or the last `RECEIPT`** the broker stops sending, reads on for up to a second and then closes.
   Closing at once would make the system throw away what the client has not read yet.
5. **Headers not passed on**: `destination`, `subscription`, `message-id` (the broker's own), `receipt`. Also refused,
   for the reason of B7: a `transaction` on a `SEND` and a `selector` on a `SUBSCRIBE`.
6. **An FML with `content-length` is played.** Java drops it without a word (C2); the core never told the two apart, and
   there is no reason to start.
7. **A cancel** tells `dead` for the requests that wait, in the order they were sent, then `dead` and `stopped` as in
   stage 4, then plays its rest pose, also when nothing was playing. The sentence being made is finished and thrown
   away.
8. **The first start of the Python worker** may install its packages: it gets 120 s to be ready, an answer 30 s
   (contract). A worker that was ended starts again with the next request.
9. **The core's worker writes `output-core-<pid>.wav`**, not Java's `output0.wav`: both may run side by side. The core
   deletes the file once read.
10. **Stopping does not wait for a sentence**: the program ends the worker even while it speaks. Known limit on Windows:
    only `uv` is ended there, not the Python it started, which ends by itself when its input closes.
11. **The made-up voice of acceptance 3 is a folder of recordings**, in the format of `tests/tts/`, which both cores
    replay, instead of a worker. Then a sentence whose SSML is not Java's is not found, and shows. Of identical copies
    one is played: the 281 documents are 185 different ones.

## Review Focus

1. **A core started while another Greta runs**, or right after one was stopped: the first must be refused, on macOS too
   (decision 1), the second must get the port. Tests in Task 3 (`a_taken_port_is_refused`,
   `a_restart_gets_the_port_at_once`).
2. **No key, no `uv`, no network** on the first start: one clear line and exit code 1, not a core that never speaks.
   Test in Task 6 (`a_worker_that_ends_before_ready_is_an_error`) and Task 7 (`without_a_voice_it_does_not_start`).
3. **A user who interrupts while the next sentence is being made**, then speaks again: silence at once, the abandoned
   sentence never comes, the new one does. Test in Task 5 (`a_cancel_acts_while_a_sentence_is_made`).
4. **Frames cut anywhere by the network**, or several in one packet. Test in Task 2 (`frames_come_in_any_pieces`).
5. **A viewer that hangs** while the agent speaks: the others see nothing of it. Tests in Task 3
   (`a_stalled_reader_holds_up_nobody`, `a_stalled_reader_is_cut_off`).

## File Structure

| File (`rust/crates/`) | Responsibility |
|---|---|
| `greta-core/src/{fml,speech,planner}.rs`, `greta-core/tests/fixtures/ssml/` | pitch accents, as Java's own classes read them |
| `greta-bus/src/broker/frame.rs` (new) | STOMP frames from and to bytes |
| `greta-bus/src/broker/hub.rs` (new) | what the broker answers, and to whom; no sockets |
| `greta-bus/src/broker/mod.rs` (new) | `Broker`: port, thread, connections, limits |
| `greta-bus/src/ports.rs` (moved from `greta-launcher`) | is a port taken |
| `greta-bus/examples/broker.rs` (new) | the broker alone, for the probe |
| `greta-bus/scripts/probe_broker.py` | compares two brokers |
| `greta-core/src/prepare.rs` (new) | `Preparer`: intentions to signals, voice included; its thread |
| `greta-core/src/{service,callbacks}.rs` | queue, cancel, refusals |
| `greta-tts/src/process.rs` (new) | `Worker`: a speech worker as a child process |
| `greta-core/src/options.rs` (new), `src/bin/greta-core.rs` | the program |
| `greta-core/tests/program.rs` (new) | the program from outside |
| `.github/workflows/rust.yml`, `BUILD.md` | reference tests without Java; how to start it |
| `greta-core/examples/made_up_voice.rs` (new), `scripts/capture_stage*.py`, `tests/live*.rs` | acceptance |

---

### Task 1: Pitch accents

**Files:** Modify `greta-core/src/fml.rs`, `src/speech.rs`, `src/planner.rs`,
`tests/fixtures/ssml/{SsmlProbe.java,record.sh}`, `tests/fixtures/README.md`,
`docs/rust-port/contracts/fml-to-intentions.md`; create
`tests/fixtures/ssml/{IntentionProbe.java,accents.xml,accents.ssml,accents.tsv}`; tests `tests/{fml,speech,planner}.rs`.

**Interfaces:**
- Produces: `enum Level { None, Reduced, Moderate, Strong }` with `Level::of(text: &str) -> Level` and
  `as_ssml(self) -> &'static str`; `SpeechPart::Accent { level: Level, until: String }`, `until` being the marker that
  ends the emphasis. No `Body` of its own: its start and end always have references, so nothing schedules it.
- Java: `Speech.java:399-475`, `:606-640`, `:894-937`, `PitchAccent.java`, `FMLTranslator.java:85-89`. To keep:
  - intentions come after the speech's boundaries: name `pitchaccent`, type `Lstar`, `LstarplusH`, `LplusHstar`,
    `HstarplusL`, `HplusLstar` or `Hstar` (also written `L*`, `L*+H`, …; anything else is `Hstar`), importance 1 by
    default; without `end`, 0.6 s after the start for `Lstar`, 1 s for the others;
  - in the SSML the emphasis begins right after the start marker, but after a boundary there, and ends before the end
    marker; if the end does not begin with `<speech id>:`, it lasts to the end of the speech, the `end` marker outside;
    if it names no marker, the `end` marker is inside too. A second accent closes the first;
  - `weak` and `reduced` give `level=" reduced"`, with the space (known bug, kept).
- Changed on the way: what starts at no marker goes to the end of the speech, as in Java, boundaries too, and
  `certainty` is read, since two documents of `bin/Examples` need them (contract). Accents do have sets in the lexicon.

- [x] **Step 1:** Write `accents.xml`, one speech per case: `strong` from marker to marker; `medium` over a marker in
  between; `weak`; `none`; no level; no `end`; an `end` that names no marker; an empty emphasis; an accent and a
  boundary at one marker; two that overlap; types `Lstar`, `L*+H`, `foo`; one without `id`, one without `start`.
  `SsmlProbe` writes every speech of the file, one after the other. `IntentionProbe` writes one line per intention of
  `FMLTranslator.FMLToIntentions`: id, name, type, importance, first reference of start and of end. Record; expected:
  `git diff` shows `special.ssml` unchanged.
- [x] **Step 2:** Tests, which fail with "not supported yet": `accents_reach_the_voice_as_in_java` (`ssml_of` of every
  speech, joined, equals `accents.ssml`); `accents_are_intentions_as_in_java` (`parse` gives the rows of `accents.tsv`);
  `an_accent_that_java_cannot_place_is_refused`; in `tests/planner.rs` `an_accent_moves_the_head_and_the_face` (01 with
  an accent on tm1 to tm2, 200 draws: the heads and the face of the lexicon; the voice is asked for the accented SSML
  and answers with the recording of 01).
- [x] **Step 3:** Implement.
- [x] **Step 4:** Give the core the 45 documents of `bin/Examples` that it refused (contract, table): test
  `the_examples_are_read` parses every file of `bin/Examples` and `tests/fml` without a `<!DOCTYPE`, 281 of them, and
  expects no error.
- [x] **Step 5:** Describe pitch accents in `fml-to-intentions.md`, known bug included; correct its list of what is
  refused. Commit `feat(greta-core): pitch accents`, push.

### Task 2: What the broker answers, without sockets

**Files:** Create `greta-bus/src/broker/{mod.rs,frame.rs,hub.rs}`; modify `src/lib.rs`, `Cargo.toml`, `rust/Cargo.toml`;
tests in the two modules.

**Interfaces:**
```rust
// frame.rs
pub enum Version { V1_1, V1_2 }
pub struct Frame { pub command: String, pub headers: Vec<(String, String)>, pub body: Bytes }
impl Frame { pub fn header(&self, name: &str) -> Option<&str> }              // the first of that name
pub struct Frames { pub version: Option<Version> }                           // none before CONNECT
impl tokio_util::codec::Decoder for Frames { type Item = Frame; type Error = FrameError; /* … */ }
pub enum FrameError { Io(std::io::Error), Refused(String) }                  // the text of the ERROR
pub fn head(command: &str, headers: &[(String, String)], version: Version) -> Vec<u8>  // up to the empty line
// hub.rs
pub type ClientId = u64;
pub enum Reply { Frame(Frame), Last(Frame), Close }                          // Last: then the connection ends
pub struct Hub;                                                              // every client and subscription
impl Hub {
    pub fn join(&mut self) -> ClientId;
    pub fn receive(&mut self, client: ClientId, frame: Frame) -> Vec<(ClientId, Reply)>;
    pub fn version(&self, client: ClientId) -> Option<Version>;              // for `Frames` and `head`
    pub fn leave(&mut self, client: ClientId);
}
pub fn error(message: &str, receipt: Option<&str>) -> Frame;                 // for what `Frames` refuses
```
- Limits: 64 KiB for command and headers, 64 MiB for a body, with or without `content-length`. A body without it is
  searched for its NUL once, not again with every packet.
- `CONNECT`, `STOMP` and `CONNECTED` are not escaped. `\r` is an escape in 1.2 only; a carriage return in a value goes
  to a 1.1 client as it is. A line may end with CR LF. Line breaks between frames are skipped.
- An `ERROR` has `message` (B5) and the `receipt-id` of the frame it answers.

- [x] **Step 1:** Tests of `frame.rs`: `frames_come_in_any_pieces` (three frames, one with a NUL in its body, cut at
  every byte); `escapes_by_version` (`a\cb\\c\nd` to and from 1.1 and 1.2); `spaces_and_empty_values_are_kept`;
  `carriage_returns_before_line_breaks_go`; `a_header_line_without_a_colon_is_refused`,
  `an_undefined_escape_is_refused`, `a_wrong_content_length_is_refused` (not a number; too short); `too_much_is_refused`
  (64 KiB + 1 of headers, 64 MiB + 1 of body, announced or not); `a_body_of_64_mib_passes`.
- [x] **Step 2:** Implement `frame.rs`.
- [x] **Step 3:** Tests of `hub.rs`, named after the rules: `k1_versions` (`1.1`, `1.2`, `1.0,1.1,1.2` → 1.2; none,
  `1.0` and `1.3` refused; `STOMP`; no `host`; any login), `k2_connected`, `k3_everybody_subscribed_gets_it` (two ids on
  one topic: twice; the sender too; another case of the name: nothing), `k4_headers` (order kept, first of a repeated
  one, decision 5), `k5_content_length_as_sent`, `k6_one_order`, `k7_receipts` (`SEND`, `SUBSCRIBE`, `UNSUBSCRIBE`,
  `DISCONNECT`), `k8_nothing_is_kept`, `b4_every_error_ends_the_connection`, `b6_no_heart_beats` (asked `1000,1000`:
  answers `0,0`), `b7_what_is_refused` (each item of the contract's row and of decision 5, with the message naming it),
  `a_first_frame_must_connect`, `leaving_ends_the_subscriptions`.
- [x] **Step 4:** Implement `hub.rs`. The session is a number, no name of the machine.
- [x] **Step 5:** Commit `feat(greta-bus): the rules of a STOMP broker`, push.

### Task 3: The broker on its port

**Files:** Move `greta-launcher/src/ports.rs`'s `busy_ports` to `greta-bus/src/ports.rs`; modify
`greta-bus/src/broker/mod.rs`, `scripts/probe_broker.py`; create `greta-bus/examples/broker.rs`,
`greta-bus/tests/broker.rs`, `docs/rust-port/data/broker-rust-<date>.tsv`.

**Interfaces:**
```rust
pub enum Listen { ThisMachine, Address(std::net::IpAddr) }
impl Broker {
    /// Errors: the port is taken, or cannot be opened. Returns once clients can connect.
    pub fn start(listen: Listen, port: u16) -> Result<Broker, String>;
    pub fn port(&self) -> u16;
    /// Where a client on this machine connects, e.g. `127.0.0.1:61613`.
    pub fn address(&self) -> String;
}
impl Drop for Broker { /* closes every connection and ends the thread */ }
```
- One thread with a current-thread runtime; per connection one task that reads and one that writes from a queue without
  bound, whose waiting bytes are counted (decision 3). `TCP_NODELAY`; small frames leave in one packet.

- [x] **Step 1:** Move `busy_ports` with its tests, nothing else. Commit
  `refactor(greta-bus): the port check moves here`.
- [x] **Step 2:** Tests in `tests/broker.rs`: `bus_clients_talk_through_it` (an `Outgoing` of every kind of
  `messages.rs` arrives equal; audio with its length); `the_python_client_is_answered` (its bytes from the contract, by
  a raw socket); `a_taken_port_is_refused` (a listener on `[::]`, then one on `127.0.0.1`; the message names the port);
  `a_restart_gets_the_port_at_once` (with a client still connected); `localhost_works_on_both_families`;
  `it_listens_on_this_machine_only` (every address it opened is a loopback one, but with `Address(0.0.0.0)`);
  `the_error_arrives_before_the_end` (the client sends 1 MiB more after its mistake and still reads the `ERROR`);
  `a_client_that_breaks_off_disturbs_nobody`; `a_stalled_reader_holds_up_nobody` (40 MB: the other reader gets all, in
  order, and so does the stalled one when it reads again); `a_stalled_reader_is_cut_off` (100 messages of 1 MiB, more
  than 64 even with what the system buffers: the other reader, which reads every 10, gets all, the stalled one's
  connection ends);
  `dropping_it_ends_the_connections`.
- [x] **Step 3:** Implement. Commit `feat(greta-bus): a STOMP broker`.
- [x] **Step 4:** `probe_broker.py --against <table>`: leaves out of both tables what B5 and B8 allow (`server`;
  `expires:0`, `priority:4` and `timestamp`; the text of an `ERROR`), the lines with `~`, and the `greta` lines unless
  `--greta` is given, and prints the lines that still differ. Test it with `tests/test_probe_broker.py`: equal tables,
  one changed answer, one missing line.
- [x] **Step 5:** Run the probe on `cargo run --release -p greta-bus --example broker`. Save the table, write each line
  that differs into the contract with its rule. A line without a rule is a bug: fix it, test first.
- [x] **Step 6:** Commit `test(greta-bus): the Rust broker answers the probe`, push.

### Task 4: A request that cannot be played gets `dead`

**Files:** Modify `greta-core/src/{callbacks,service,planner}.rs`; tests `tests/{callbacks,service,planner}.rs`.

**Interfaces:**
- Produces: `Callbacks::refuse(&self, request: &str, now: f64) -> Option<Feedback>`, `dead` unless the id is one Java
  never reports. `planner::plan` returns an error when the voice fails (today it goes on without the sentence).

- [x] **Step 1:** Change the tests that say otherwise:
  `a_request_that_cannot_be_played_is_dropped_and_the_next_one_plays` and `a_refused_phoneme_drops_the_whole_request`
  expect one `dead` with the request's id, and nothing else; `a_speech_without_audio_leaves_the_face_as_it_is` becomes
  `a_speech_without_audio_is_dead` (`dead`, no `start`, the face stays); the planner's test of a worker error expects
  the error. New: `a_refused_request_without_id_is_named_as_in_java` (`FMLReceiver`); `a_refused_replace_stops_nothing`
  also expects the `dead`.
- [x] **Step 2:** Run them, expected: they fail; implement; run all tests.
- [x] **Step 3:** Say so in `behavior-realizer-callbacks.md`. Commit
  `feat(greta-core): a request that cannot be played gets dead`, push.

### Task 5: Planning beside the frames

**Files:** Create `greta-core/src/prepare.rs`; modify `src/{service,lib}.rs`, `src/bin/greta-core.rs`,
`scripts/check_stage4.py`, `tests/test_check_stage4.py` (repo root); tests `tests/service.rs`, `tests/prepare.rs` (new).

**Interfaces:**
```rust
// prepare.rs
pub struct Preparer;                                      // character, voice, synthesizer, draws
impl Preparer {
    pub fn new(character: Arc<Character>, voice: &str, tts: Box<dyn Synthesizer + Send>,
               draw: Box<dyn Draw + Send>) -> Preparer;
    /// The plan, then the lips' check of the phonemes.
    pub fn prepare(&mut self, intentions: Vec<Intention>) -> Result<Vec<Signal>, String>;
}
// service.rs
impl Service {
    pub fn new(topics: Topics, character: &Character, now: f64) -> Result<Service, String>;
    pub fn handle(&mut self, message: &BusMessage, clock: &dyn Fn() -> f64) -> Vec<Outgoing>;
    /// The next request to prepare; none while one is being prepared.
    pub fn next_job(&mut self) -> Option<Vec<Intention>>;
    pub fn prepared(&mut self, signals: Result<Vec<Signal>, String>, clock: &dyn Fn() -> f64) -> Vec<Outgoing>;
}
/// Until something fails, or the future is dropped (Task 7: that is how the program stops it).
pub async fn run(bus: &mut BusClient, service: &mut Service, preparer: Preparer,
                 clock: &dyn Fn() -> f64) -> Result<Infallible, String>;
```
- `run` keeps the `Preparer` on a thread of its own, and does not wait for it when it is dropped. If that thread ends
  by itself, `run` returns an error: a core that cannot plan must not look alive.
- A request starts when it is prepared, as in Java. A cancel is known if its id waits, is being prepared, or was played.

- [x] **Step 1:** Move `plan`, the phonemes' check, voice and draws into `Preparer`; `Service` still calls it inside
  `handle`. No test changes but the way `Bench` builds the two. Commit `refactor(greta-core): the preparer`.
- [x] **Step 2:** Split `handle` as above. `Bench::receive` prepares what is queued right away, so the other tests of
  `tests/service.rs` stay as they are. New tests: `requests_are_prepared_one_at_a_time_in_order`;
  `a_cancel_acts_while_a_sentence_is_made` (A plays, B is being prepared, C waits; cancel A: `dead` for B and C,
  `stopped` for A, the rest pose starts, all in the answer to the cancel; B's signals come later and give nothing; D,
  sent after, plays); `a_waiting_request_can_be_cancelled` by its own id; `a_cancel_over_nothing_but_waiting_requests`
  (`dead`, then the rest pose); `a_replace_waits_its_turn` (what plays goes on until it is prepared).
- [x] **Step 3:** `tests/prepare.rs`, with the real `Broker`, `run`, and a voice that is held up until the test lets it
  go, so that nothing depends on the speed of the machine: `frames_go_on_while_a_sentence_is_made` (04 plays, 02 is
  sent: no body or face frame of 04 is missing); `a_cancel_is_answered_while_a_sentence_is_made`;
  `a_stop_does_not_wait_for_a_sentence`; `a_planner_that_dies_ends_it` (a voice that panics: `run` returns an error).
  How late the frames and the answer are is measured in Task 9.
- [x] **Step 4:** `check_stage4.py`, rule 3: no audio is expected of a request told `dead` before it was prepared; a
  test in `tests/test_check_stage4.py`.
- [x] **Step 5:** Write decision 7 into `cancel-and-composition.md`. Commit
  `feat(greta-core): planning no longer holds up the frames`, push.

### Task 6: The speech worker as a child process

**Files:** Create `greta-tts/src/process.rs`; modify `greta-tts/src/{lib.rs,protocol.rs}`, `Cargo.toml`; test
`greta-tts/tests/process.rs`.

**Interfaces:**
```rust
pub struct Program { pub path: PathBuf, pub args: Vec<OsString>, pub dir: PathBuf, pub env: Vec<(OsString, OsString)> }
impl Program {
    /// The one `GRETA_TTS_WORKER` names, else `uv run --project . python -u azuretts_server.py`; both in
    /// `bin/Common/Data/AzureTTS/` of `repo` with `PYTHONIOENCODING=utf-8`, as `AzureTTS.workerProcess`.
    pub fn from_env(worker: Option<&OsStr>, repo: &Path) -> Program;
}
pub struct Limits { pub ready: Duration, pub answer: Duration }              // default: 120 s, 30 s
impl Worker {
    pub fn new(program: Program, limits: Limits) -> Worker;     // starts nothing, so that a stopper is there before
    pub fn stopper(&self) -> Stopper;
    pub fn start(&mut self) -> Result<(), String>;              // returns once it is `ready`
}
/// Ends the worker for good, from any thread, also while it speaks: that sentence fails.
#[derive(Clone)] pub struct Stopper;
impl Stopper { pub fn stop(&self); }
impl Synthesizer for Worker { /* … */ }
impl Drop for Worker { /* closes its input, waits 2 s, then ends it */ }
```
- Lines that are no answer go to the log as `greta-core: worker: <line>`; its error output goes to the core's.
- On Unix the worker leads a process group, and ending it ends the group: `uv` starts Python as its own child. So Ctrl+C
  in a terminal reaches the core only.
- Found by repeating the tests under load on macOS: a program that the worker is just starting can miss the signal to
  the group. The group gets a second one once the worker itself is gone.
- It died: started again once, and the sentence sent again. It is silent for longer than `answer`: ended, the sentence
  fails, the next one starts it again.

- [x] **Step 1:** Tests with `env!("CARGO_BIN_EXE_greta-tts-worker")` and `GRETA_TTS_REPLAY`, on every system:
  `it_speaks_as_the_replay_does` (the 16 sentences of `tests/tts`: equal `Synthesis`);
  `an_unknown_sentence_is_its_error`; `the_audio_file_is_gone_afterwards`; `the_program_comes_from_the_environment`;
  `a_worker_that_ends_before_ready_is_an_error` (the message says how to play recordings instead).
- [x] **Step 2:** Tests on Unix with `sh -c` workers and short limits: `a_dead_worker_is_started_again_once` (dies at
  its first request only: answered; at every one: an error); `a_silent_worker_is_ended` (all of its
  group is gone); `never_ready_is_an_error`; `stopping_ends_a_busy_worker` (the sentence fails, the PID is gone, nothing
  starts again).
- [x] **Step 3:** Implement. Commit `feat(greta-tts): the speech worker as a child process`, push.

### Task 7: The program

**Files:** Create `greta-core/src/options.rs`, `greta-core/tests/program.rs`; modify `src/bin/greta-core.rs`,
`src/lib.rs`, `tests/live.rs`, `BUILD.md`; the usage in `scripts/capture_stage{2,3,4}.py`.

**Interfaces:**
```rust
pub struct Options { pub greta: PathBuf, pub character: PathBuf, pub port: u16, pub place: Place }
pub enum Place { Alone { listen: Listen }, Shadow { host: String } }
impl Options { pub fn read(args: impl Iterator<Item = String>) -> Result<Options, String>; }
```
- `greta-core [--greta <checkout>] [--character <file>] [--port 61613]`, then `[--listen <address>]`, or
  `--shadow [--host localhost]`. `--host` without `--shadow` and `--listen` with it are errors. `<file>` is relative to
  `bin/`, as Java's.
- Order when alone: options, port free, character, voice, broker, subscriptions, then the line
  `greta-core ready on <address>: <where the speech comes from>`.
- Exit code 0 after Ctrl+C or SIGTERM, 1 for any error, 2 for bad options. However it ends, it stops the worker first.

- [x] **Step 1:** Tests of `Options::read`: the defaults, each option, the two wrong combinations.
- [x] **Step 2:** `tests/program.rs` starts the program with `--port 0` and reads the port from the `ready` line:
  `it_plays_on_the_real_topics` (01: the recording's audio, body and face frames, `start`, `end`, by `BusClient`);
  `a_second_one_is_refused` (exit code 1, the message names the port, the first still answers);
  `without_a_voice_it_does_not_start` (`GRETA_TTS_WORKER` names a program that does not exist: exit code 1);
  `it_speaks_through_a_worker` (`GRETA_TTS_WORKER` = `greta-tts-worker`, found next to the program; skipped with a
  message when it is not built); on Unix `sigterm_ends_it_with_0` (its worker's PID is gone, too).
- [x] **Step 3:** Implement. `tests/live.rs` and the three usages start the core with `--shadow`.
- [x] **Step 4:** `BUILD.md`: a section "Greta without Java": build, start with recordings, start with Azure, options,
  how to go back to Java. Commit `feat(greta-core): the headless core runs without Java`, push.

### Task 8: The reference tests without Java

**Files:** Modify `.github/workflows/rust.yml`, `BUILD.md`.

- [ ] **Step 1:** On this machine, with no Java running (`lsof -nP -iTCP:61613 -sTCP:LISTEN` shows nothing):
  `GRETA_TTS_REPLAY=tests/tts rust/target/release/greta-core`, then `uv run python tests/wait_greta.py` and
  `GRETA_REQUIRED=1 uv run pytest tests/test_reference.py`. Expected: 16 passed. A failure is a fault of the core
  (`systematic-debugging`), never of the references (`golden-rules`).
- [ ] **Step 2:** Job `reference` in `rust.yml`, matrix `windows-latest`, `ubuntu-latest`, `macos-latest`, 20 minutes at
  most: checkout, toolchain, `astral-sh/setup-uv@v7` as in `tests.yml`, `cargo build --release --locked -p greta-core`,
  the core in the background as `tests.yml` starts Greta (with `Start-Process` on Windows),
  `wait_greta.py --timeout 60`, the 16 tests; on failure `tests/output/` and the core's log are kept. The existing job
  is not changed.
- [ ] **Step 3:** Commit `ci: the reference tests run without Java`, push, and wait for the run. Expected: 16 passed on
  each system. A runner too slow for the frames is reported to the maintainer, the tolerances stay.

### Task 9: Acceptance next to Java

**Files:** Create `greta-core/examples/made_up_voice.rs`; modify `scripts/capture_stage{2,3}.py` (`--folder <dir>`: the
FML of a folder instead of `tests/fml`), `tests/common/mod.rs` (`fml` and `tts` read the folder that `GRETA_CORPUS`
names), `tests/live_{draws,faces}.rs`, the two contracts, `docs/rust-port/{plan.md,data/README.md}`; create
`docs/rust-port/data/step8-<date>.tsv`.

**Interfaces:**
- `cargo run --release -p greta-core --example made_up_voice -- <folder>` writes `fml/<NNN>.xml` (the different
  documents of `bin/Examples` and `tests/fml`, 185 without those that have a `<!DOCTYPE>`), `names.tsv` (number, every
  path) and `tts/<key>.{wav,events}`: silence, 40 ms per character, bookmarks where they stand, a viseme per word.

- [ ] **Step 1: the FML of the repository.** Greta and `greta-core --shadow`, both just started (`live_faces` needs it),
  with `GRETA_TTS_REPLAY=<folder>/tts`, one pass of `capture_stage3.py --folder <folder>/fml`, in the background: it
  plays in real time. Then: the same feedback types; the same audio bytes; `end − start` at most 40 ms apart, or equal
  for some draw of the planner; for some draw, Java's body frames (`live_draws`) and face frames (`live_faces`). Each
  document that fails: find the cause. A fault of the core is fixed, test first; the rest is listed for the maintainer
  with its cause.
- [ ] **Step 2: stages 1 to 4 again**, `--shadow`: `capture_stage3.py` and `capture_stage4.py` with their checks.
- [ ] **Step 3: the broker's delay.** The probe on Greta's ActiveMQ and on the Rust broker, one after the other, 3 times
  each. Expected: median and 99th percentile of the Rust broker not above ActiveMQ's. Then once with `--greta` on
  `greta-core` alone: an FML with `content-length` gives `start end` (decision 6); the two `greta` lines join the
  committed table.
- [ ] **Step 4: Java still works.** `ant -f build-all.xml`, `tests/test_configs.py`, and with Greta running
  `GRETA_REQUIRED=1 uv run pytest tests/`. Expected: all pass.
- [ ] **Step 5: speech through the Python worker**, without Java: `GRETA_TTS_WORKER` names a two-line script that runs
  `uv run --project . python -u azuretts_server.py`, with `GRETA_TTS_REPLAY=tests/tts` for the worker. Expected: 16
  reference tests pass. Without any variable and without a key: the core ends with exit code 1 and says why.
- [ ] **Step 6:** Write the results into both contracts, `plan.md` (step 8 done, what is unverified) and the data's
  README. Commit `test(greta-core): acceptance of step 8`, push.

## Done when

The six points of "Acceptance" in `headless-core-switch.md` hold, each with its command and result in the contract. What
stays open then: Azure itself (no key here), step 9, and the retirement of the Java, which is the maintainer's decision.
