# The MODIFF_VQ configuration without Java (step 9) Implementation Plan

> **For agentic workers:** Implement this plan task by task with the `test-driven-development` skill, and use `verification-before-completion` before marking a task done. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `greta-core` holds the whole conversation of the MODIFF_VQ configuration: it listens, answers, nods and shows
a listening face, with the same Python programs and no Java.

**Architecture:** Each way in is a module of `greta-core/src/ways/`: what it decides is plain code without sockets, and
one small layer holds the ports and the Python programs. They tell the core's loop what happened; the loop hands it to
the `Service`, which plays it like a client's request, or to the `Face`, which blends it in. Without an option nothing
of this runs, and the core is the one of step 8.

**Tech Stack:** Rust 2024 workspace in `rust/`. One new crate, `zeromq` 0.7.0 (MIT; without default features, with
`tokio-runtime` and `tcp-transport`), for `greta-core`.

**Spec:** `docs/rust-port/contracts/modiff-vq-config.md` first, then `fml-with-bml.md`, `modiff-vq.md`,
`face-blender.md`, `openface-reader.md`, `turn-management-model.md`, `deepgram.md`, `mi-counselor.md`,
`idle-movements.md`, reviewed 2026-12-23.

## Global Constraints

- Branch `rust-port` only. Commit as `git -c core.hooksPath=tools/git-hooks commit`, Conventional Commits, no AI
  attribution. **Push `rust-port` at the end of each task**; let a CI run that matters finish first, since a push
  cancels it.
- Before each commit: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` (in `rust/`),
  `uv run pytest` (repo root).
- A commit never mixes moving code with changing behaviour.
- No Java code, configuration or script changes, and none of the Python programs. `clients/python`, `tests/golden/`,
  `tests/tts/`, `tests/fml/`, `tests/tolerances.toml`, `tests/reference.py`, `tests/test_reference.py` and `tests.yml`
  are not touched. Never set `GRETA_TTS_RECORD`.
- **Without the new options nothing changes**: the 16 reference tests in `rust.yml` stay green after every task.
- Fixtures come from Greta's own classes by `tests/fixtures/ways/record.py`, never by hand. Values within ±1 unit.
- Tests run on Windows, Linux and macOS, unless they say Unix. They take port 0, never Greta's. No test needs a key, a
  microphone, a camera or the network. No test waits for a fixed time where it can wait for an event.
- What the user says is never written to a file, and to the output only when it is sent to the counsellor.
- Only one Greta at a time (port 61613); stop only what you started, by its PID.
- A contradiction with a contract is written into the contract in the same commit.

## Decisions the contracts leave open

1. **Options.** A way in is asked for by its name, with `=` for another place than Java's:

   | Way in | Goes with it (first value: the default) |
   |---|---|
   | `--modiff-vq[=5561]` | `--units 1,2,4`: only these action units; without it all 17 |
   | `--openface[=localhost:5000]` | `--pass-on localhost:5963`, as often as there are models |
   | `--turn-manager[=5961,5960]` | |
   | `--counsellor[=4000]` | `--theme Drinking\|Smoking\|Sport`, `--user-type Resistant\|Hesitant\|Open`, `--condition Baseline\|RL`, `--system-prompt <text>` |
   | `--deepgram[=4040]`, only with `--counsellor` | `--listen-automatically` |
   | `--microsaccades` | |

   `--language EN\|FR` is for the three that talk; without it, `FR` if the character's `CEREPROC_LANG` begins with `fr`,
   else `EN`. An option without the way in that it goes with is an error, and so is any of them with `--shadow`: Java
   would hold the same ports. There is no option for Java's `Local` model: the script answers it with `"error` and
   ends (`mi-counselor.md`), so the core always sends `Online`.
2. **`GRETA_COUNSELLOR` and `GRETA_DEEPGRAM` name a Python**, not a whole command as the contract proposed: that of the
   script's own environment (a path, relative to the checkout, or a name on the `PATH`). The core runs
   `<python> -u <script> <port>` in the script's folder, with `PYTHONIOENCODING=utf-8`. So nobody has to write a start
   script for a conda environment. Asked for without the variable: exit code 1, and the message says what to set.
3. **Ids** are Java's words with `-` for `_` and a number: `fml-mistral-midSentence-3`, `fml-endSentence-4`,
   `woz-nod-short-5`. Clients cut an id at its first `_`; Java's would all read `fml`.
4. **What needs no voice does not wait.** Nods and the silence of a `turnShift` play at once, also while a sentence is
   being made; in Java each has a thread. A "oui" and the sentences wait for their turn among the clients' requests.
5. **She speaks** while the clock is between start and end of a sound that was given out and not stopped.
6. **`dead` ends an answer as `stopped` does.** Java's DeepGram does not know `dead`, so that automatic mode never
   listens again when the user interrupts the last sentence. New, found with this plan (`deepgram.md`, bug 5).
7. **Numbers passed on from OpenFace are the same numbers, not the same text**: Java 8 and Rust write some of them with
   other last digits. Both models read them with `float()`.
8. **A model that reads too slowly** loses the oldest lines: 64 wait for it, two seconds of camera.
9. **Microsaccades go to the face directly**: no request, no feedback, nothing that a later sentence waits for.
10. **`GRETA_CORE_SEED`** repeats the draws of the turn manager and the microsaccades too, each from a source of its
    own, so that the planner's draws stay those of step 8.
11. **`greta.input.conversation`** takes a text: `start`, `stop`, `send <text>`, `listen` or `stop listening`. Anything
    else, or a command to a way in that is off, gives a line on the output.
12. **Both scripts start with the core.** One that ends is started again when it is needed next: the counsellor by the
    next request, DeepGram.py by the next time to listen, but 5 s after its last start at the earliest. A request waits
    until the script has connected.
13. **The ports of the turn manager** take only peers of this machine: a loopback address, or the address that the
    connection itself came in on. The other ports listen on `127.0.0.1` alone.

## Review Focus

1. **The programs start in any order, end and come back**, the core first or last. Tests in Task 4
   (`a_client_can_come_back`), Task 5 (`a_model_that_comes_late_gets_the_next_line`) and Task 7
   (`a_script_that_ends_is_started_again`).
2. **The user interrupts while sentences are still being made**: silence at once, and afterwards she listens again.
   Tests in Task 6 (`a_turn_shift_does_not_wait_for_a_sentence`) and Task 8 (`she_listens_again_after_an_interruption`).
3. **What people and models really write**: `&`, `<`, `œ`, quotes, a line break in a text to send, `STOP` inside a
   sentence. Tests in Task 7 (`any_text_is_spoken`, `only_a_line_of_its_own_ends_an_answer`).
4. **Broken lines from a model**: too few fields, words, `nan`, a line without end. Tests in Task 3
   (`a_broken_line_is_skipped`) and Task 4 (`a_line_without_end_ends_the_connection`).
5. **An hour of listening**: 90,000 faces without a request must leave nothing behind and hold nothing up. Test in Task
   3 (`a_long_time_of_listening_leaves_nothing_behind`).

## File Structure

| File (`rust/crates/`) | Responsibility |
|---|---|
| `greta-core/src/{fml,service,realizer}.rs` | `<head>` in the BML; requests of the core's own |
| `greta-core/src/face/{mod,blender}.rs` | the listening face under that of the requests |
| `greta-core/src/face/keys.rs` | the eyes of a microsaccade |
| `greta-core/src/ways/mod.rs` (new) | `Ways`: what was asked for, what happens there, what the core does with it |
| `greta-core/src/ways/net.rs` (new) | `Port`: one client after the other, line by line |
| `greta-core/src/ways/{modiff,openface,turns,counsellor,deepgram,saccades}.rs` (new) | one way in each |
| `greta-tts/src/child.rs` (from `process.rs`), `greta-core/src/ways/script.rs` (new) | a program that talks in lines |
| `greta-core/src/{options,character}.rs`, `src/bin/greta-core.rs` | the program |
| `greta-bus/src/messages.rs` | the topic for the conversation |
| `greta-core/tests/fixtures/ways/` (new), `tests/ways_*.rs` (new) | what Java does; the tests |
| `greta-core/examples/fake_script.rs` (new) | stands for DeepGram.py and the counsellor in the tests |
| `docs/rust-port/step-9-by-hand.md` (new) | what only the maintainer can try, step by step |

---

### Task 1: LENA next to Java

The character of this configuration was never compared (`modiff-vq-config.md`, "The character"). First, because every
later task looks at her.

**Files:** Modify `greta-core/tests/common/mod.rs` (`camille()` becomes `character()`: the file that `GRETA_CHARACTER`
names, else Camille's), `tests/live_{draws,faces}.rs`; create `docs/rust-port/data/step9-lena-<date>.tsv`.

- [x] **Step 1:** Greta with a copy of `minimal-headless-activemq.xml` and `deterministic.ini` that names
  `Common/Data/characters/Lena.ini`, neither committed; beside it `greta-core --shadow` with the same `--character`; one
  pass of `capture_stage3.py` over `tests/fml` with `GRETA_TTS_REPLAY=tests/tts`.
- [x] **Step 2:** The rules of step 8, Task 9: the same feedback types and audio bytes; `end − start` at most 40 ms
  apart or equal for some draw; Java's body and face frames for some draw (`live_draws`, `live_faces`).
- [x] **Step 3:** Each document that fails: find the cause. A fault of the core is fixed, test first; the rest is listed
  for the maintainer.
- [x] **Step 4:** Write the result into `modiff-vq-config.md`. Commit `test(greta-core): LENA next to Java`, push.

### Task 2: Requests of the core's own

**Files:** Modify `greta-core/src/{fml,service,realizer}.rs`; create `tests/fixtures/ways/{WaysProbe.java,record.py,
README.md}` and its output; tests `tests/{fml,service}.rs`, `tests/ways_requests.rs`.

**Interfaces:**
```rust
// fml.rs: what the turn manager's documents hold
pub struct Document { pub intentions: Vec<Intention>, pub heads: Vec<Signal> }
pub fn parse_with_bml(xml: &str) -> Result<Document, FmlError>;
// service.rs: `name` becomes the id `<name>-<number>`
impl Service {
    /// Waits for its turn like a client's request.
    pub fn submit(&mut self, name: &str, mode: Mode, intentions: Vec<Intention>);
    /// Plays signals that need no voice, over what plays.
    pub fn play_now(&mut self, name: &str, signals: &[Signal], clock: &dyn Fn() -> f64) -> Vec<Outgoing>;
    /// A `turnShift`: `replace` with `HALT` and an empty speech.
    pub fn silence(&mut self, name: &str, clock: &dyn Fn() -> f64) -> Vec<Outgoing>;
    pub fn speaks(&self, now: f64) -> bool;
    /// The feedback published since the last call.
    pub fn told(&mut self) -> Vec<Feedback>;                // `refuse` and a cancel's `dead` included
}
```
- `<head>` needs `id`, `lexeme`, and `start` and `end` in seconds. Another attribute, a reference to a marker, another
  element beside `<speech>`, or a `<head>` beside a `<speech>` is `Unsupported`. `parse` stays: a client's `<head>` does
  nothing, as in Java.
- A cancel of a client stops these requests too, waiting or not.

- [x] **Step 1:** `WaysProbe`, from the program behind the measurements of `fml-with-bml.md`: Greta's Planner, Realizer
  and body performer, fed as `TurnManagementModel.load` does. Sessions: `nods` (the three files, 3 s apart);
  `turnshift` (a sentence of 2 s, the document of `T:490-500` with `replace`, `HALT` after 1 s, another sentence with
  `append` after 1.5 s). Record keyframes, body frames, and when each request starts.
- [x] **Step 2:** Tests: `the_nods_are_javas` (heads, then body frames of `nods`); `a_turn_shift_is_javas` (body frames
  and the start of the appended sentence of `turnshift`); `what_the_bml_must_not_hold_is_refused`;
  `a_nod_does_not_wait_for_a_sentence` (a sentence is being prepared: `play_now` answers with frames due);
  `own_requests_wait_in_order` (client, own, client); `a_cancel_stops_them_too`; `she_speaks_while_a_sound_plays`
  (before it, in it, between two, after a `silence`); `told_holds_what_was_published`.
- [x] **Step 3:** Implement. Commit `feat(greta-core): nods and silence of the core's own`, push.

### Task 3: The listening face

**Files:** Create `greta-core/src/ways/{mod,modiff}.rs`, `src/face/blender.rs`, `tests/ways_face.rs`; modify
`src/face/mod.rs`; more sessions in `tests/fixtures/ways/`.

**Interfaces:**
```rust
// ways/modiff.rs
pub const UNITS: [usize; 17] = [1, 2, 4, 5, 6, 7, 9, 10, 12, 14, 15, 17, 20, 23, 25, 26, 45];
pub struct Listening { /* the smoothed value of each unit, for as long as the core runs */ }
impl Listening {
    pub fn new(chosen: &[usize]) -> Listening;
    /// The units after one line of the model; an error, and nothing changed, if it has fewer than 18 fields.
    pub fn read(&mut self, line: &str) -> Result<ActionUnits, String>;
}
// face/blender.rs: FaceBlender.blend, face 1 and face 2
pub(super) fn blend(listening: &Fap, asked: &Fap) -> Fap;
// face/mod.rs
impl Face { pub fn listen(&mut self, units: &ActionUnits, now: f64); }
// service.rs
impl Service { pub fn listen(&mut self, units: &ActionUnits, now: f64); }
```
- The first `listen` begins the frames, as a first request does; they are sent with the id `From-AU-Parser`. From then
  on the face of a request ends 5 frames after its last frame, and that of the model is held for ever.
- `v = 0.05 · received + 0.95 · v`; a field that is no plain decimal number leaves its unit out of that frame.

- [x] **Step 1:** Sessions: `modiff` (60 lines, among them an exponent and an empty field, through the module's window
  and its Simple AU Performer → face frames); `blend` (200 pairs of faces with values on both sides, on one, on none →
  blended faces); `chain` (30 lines of a model over a smile and a sentence of a request, through Face Blender and Lip
  Blender → frames with their numbers).
- [x] **Step 2:** Tests: `lines_give_javas_faces`; `faces_blend_as_in_java`; `the_chain_is_javas` (each frame of Java is
  the port's of the same number, or of one before or after: two clocks there, one here); `a_broken_line_is_skipped`
  (too few fields, words, `nan`, empty); `units_left_out_do_not_move`; `the_face_goes_on_after_the_model` (the last face
  after 10 s); without a model, `tests/face.rs` as it is (the fixtures of stage 3, unchanged);
  `a_long_time_of_listening_leaves_nothing_behind` (90,000 lines on a clock that the test moves: no feedback, nothing
  waiting in `Face`, and a request then starts at once).
- [x] **Step 3:** Implement. Commit `feat(greta-core): a listening face under that of the requests`, push.

### Task 4: The first way in: MODIFF_VQ

**Files:** Create `greta-core/src/ways/net.rs`, `tests/ways_net.rs`; modify `src/ways/mod.rs`, `src/{options,service,
character}.rs`, `src/bin/greta-core.rs`, `tests/program.rs`, `BUILD.md`.

**Interfaces:**
```rust
// ways/net.rs
pub enum Reach { Localhost, Machine }                      // decision 13
pub enum Said { Came, Line(String), Left }
pub struct Port;                                           // closed when dropped
impl Port {
    /// Takes one client after the other, sends each one `hello`, and tells what they say. Errors: the port is taken.
    pub async fn open(port: u16, reach: Reach, hello: Option<&'static str>,
                      tell: impl Fn(Said) + Send + 'static) -> Result<Port, String>;
    pub fn port(&self) -> u16;
    /// Sends a line to the client of the moment; whether there is one.
    pub fn send(&self, line: &[u8]) -> bool;
}
// options.rs
pub struct Asked { pub modiff_vq: Option<ModiffVq>, /* one field per way in, added by its task */ }
// ways/mod.rs
pub struct Ways;
impl Ways {
    pub async fn open(asked: &Asked, character: &Character, repo: &Path) -> Result<Ways, String>;
    /// Never, when nothing was asked for.
    pub async fn next(&mut self) -> Event;
    pub fn handle(&mut self, event: Event, service: &mut Service, clock: &dyn Fn() -> f64) -> Vec<Outgoing>;
}
// service.rs: `run` gets `ways: &mut Ways`; what it waits for grows by `ways.next()`
```
- A line ends with LF or CR LF, is read as UTF-8 with replacement, and has at most 64 KiB; a longer one ends the
  connection. Sending never waits: what a client does not take at once ends its connection.
- MODIFF_VQ gets no hello: the model never reads Java's `null`.
- For each way in the program prints `greta-core: MODIFF_VQ: port 5561 is open`, then when its peer comes and leaves.
  The `ready` line stays last, and as it is.

- [x] **Step 1:** Tests of `net.rs`: `lines_arrive_whole` (cut anywhere, several in one packet, CR LF, a last one
  without an end is dropped); `a_second_client_waits`; `a_client_can_come_back`; `a_taken_port_is_an_error` (names the
  port); `a_line_without_end_ends_the_connection`; `other_machines_are_refused` (the rule of decision 13, on address
  pairs); `dropping_it_frees_the_port`.
- [x] **Step 2:** Tests of the options: decision 1 for `--modiff-vq` and `--units` (alone, `=0`, a unit that the model
  does not have, without its way in, with `--shadow`).
- [x] **Step 3:** `tests/program.rs`: `a_model_moves_the_face` (`--modiff-vq=0`; lines of the fixture → face frames
  on the topic without any request, then 01 is played: sound, `start`, `end`); `nothing_is_open_without_options` (no
  such line on the output).
- [x] **Step 4:** Implement; `BUILD.md`, "Greta without Java": the option, and how to start the model beside it. Commit
  `feat(greta-core): MODIFF_VQ without Java`, push.

### Task 5: OpenFace

**Files:** Create `greta-core/src/ways/openface.rs`, `tests/ways_openface.rs`; modify `Cargo.toml`s, `Cargo.lock`,
`src/{options,ways/mod}.rs`, `BUILD.md`; session `openface` in `tests/fixtures/ways/`.

**Interfaces:**
```rust
pub struct Columns;                                        // of the last header
impl Columns {
    /// The line to pass on, for a `DATA:` message. Errors: no header yet, or not a message of OpenFace.
    pub fn read(&mut self, message: &str) -> Result<Option<String>, String>;
}
pub struct Relay;                                          // ends when dropped
impl Relay { pub fn start(from: &str, to: &[String]) -> Relay; }
```
- `zeromq` was tried on 2026-12-23 against a Java publisher (JeroMQ 0.5.1): `connect` waits until the publisher is
  there, and a publisher that is started again is found again without help. `Relay` connects in a task of its own.
- A target is tried every 2 s until it is there, and again when it has left; lines wait for it as decision 8 says, and
  only while it is connected. One line on the output when it comes or leaves, one for the first message that cannot be
  read, not one per message.

- [x] **Step 1:** Look at the crate's repository for its last release and open faults of `SUB`; put it into the
  workspace with the date of the check. Note how many crates it adds, and that the build works on all three systems.
- [x] **Step 2:** Session `openface`: Java's reader and relay with a header and 50 frames (columns in another order, one
  frame without success, values such as 0.0002 and 12345678.9) → lines.
- [x] **Step 3:** Tests: `frames_give_javas_lines` (28 numbers each, equal as numbers);
  `data_before_a_header_is_told_once`; `a_new_header_counts`; with a `PubSocket` of the crate:
  `every_model_gets_every_line` (two targets); `a_model_that_comes_late_gets_the_next_line`;
  `a_model_that_leaves_can_come_back`; `a_slow_model_holds_up_nobody`; `a_publisher_that_comes_late_is_found`.
- [x] **Step 4:** Implement. Once by hand, a publisher made with libzmq, which OpenFace uses (`uv run --with pyzmq`).
  Commit `feat(greta-core): OpenFace is passed on to any number of models`, push.

### Task 6: The turn manager

**Files:** Create `greta-core/src/ways/turns.rs`, `tests/ways_turns.rs`; modify `src/{options,character,draw}.rs`,
`src/ways/mod.rs`, `tests/program.rs`, `BUILD.md`.

**Interfaces:**
```rust
pub enum Turn { Nothing, Nod { name: String, heads: Vec<Signal> }, Say { name: String, intentions: Vec<Intention> },
                Silence, Unknown }
pub struct Turns;
impl Turns {
    /// Reads the 15 documents under `bin`; an error names the one that cannot be read.
    pub fn load(bin: &Path, language: Language, draw: RandomDraw) -> Result<Turns, String>;
    pub fn word(&mut self, word: &str) -> Turn;
}
/// The first whose share, added to those before it, reaches `u`; `weights` need not add up to 1.
pub fn weighted(u: f64, weights: &[f64]) -> usize;
// character.rs
pub enum Language { En, Fr }                               // `Character::language`, from `CEREPROC_LANG`
// draw.rs: decision 10; `way` changes the seed, so that no two draw alike
impl RandomDraw { pub fn apart(&self, way: &str) -> RandomDraw; }   // from the seed that the output names
```
- 5960 is opened before 5961, takes a client and says nothing. On 5961 the hello is `ok`, a line that contains
  `Generator started` gets no answer, every other line that is not empty gets `ok` **before** its word is played.
  When the core ends, `kill`.
- `turnShift`: `Service::silence("TurnManagementModel-HALT")` if `Service::speaks`, else a line on the output. The files
  are sorted by name.

- [x] **Step 1:** Tests: `every_document_is_read` (3 nods, 6 and 6 to say); `words_are_drawn_by_their_weights` (the
  table of the contract for `Fr`: at the edges of each share; alike for `En`); `unknown_words_play_nothing`; with a fake
  model over sockets: `every_word_is_answered_ok` (the exchange of the contract, word for word); `a_nod_moves_the_head`
  (`shortNod` → body frames of the fixture); `a_word_is_said_over_the_rest` (`continuerBC` → sound, mode `blend`);
  `a_turn_shift_stops_her` (01 plays: `stopped`; when she is silent: nothing);
  `a_turn_shift_does_not_wait_for_a_sentence` (the voice is held up: the silence is there, the sentence comes later);
  `it_says_kill_at_the_end`.
- [x] **Step 2:** Implement. Commit `feat(greta-core): nods, "oui" and turn shifts without Java`, push.

### Task 7: The counsellor

**Files:** Move the child process of `greta-tts/src/process.rs` to `greta-tts/src/child.rs`; create
`greta-core/src/ways/{script,counsellor}.rs`, `examples/fake_script.rs`, `tests/ways_counsellor.rs`; modify
`src/{options,ways/mod}.rs`, `greta-bus/src/messages.rs`, `tests/program.rs`, `BUILD.md`.

**Interfaces:**
```rust
// greta-tts/src/child.rs: moved, and public
pub struct Talk { pub requests: Sender<Vec<u8>>, pub lines: Receiver<Option<String>> }  // `None`: it has ended
pub struct Running;                                        // ends it, and what it started, when dropped
pub fn spawn(program: &Program) -> Result<(Running, Talk), String>;
// ways/script.rs: for both scripts, with the port (it was split over the ways in when the plan was written)
/// The Python that `variable` names, with `script` under `bin/Common/Data` and its port (decision 2).
pub fn program(variable: &str, value: Option<&OsStr>, script: &str, port: u16, repo: &Path) -> Result<Program, String>;
pub enum Did { Port(Said), Output(Option<String>) }        // what `tell` gets; `None`: its output has ended
pub enum Heard { Nothing, Came, Line(String), Ended }      // what that means; `Ended`: what it was asked is lost
pub struct Script;                                         // decision 12; ends the program when dropped
impl Script {
    /// Opens the port and starts the program, at the time 0.
    pub async fn open(name: &'static str, port: u16, program: impl FnOnce(u16) -> Result<Program, String>,
                      tell: impl Fn(Did) + Send + Sync + 'static) -> Result<Script, String>;
    /// Waits until it has connected, and starts it if it does not run. False: it cannot be started.
    pub fn send(&mut self, line: Vec<u8>, now: f64) -> bool;
    pub fn handle(&mut self, did: Did, now: f64) -> Heard;
    pub fn next_due(&self) -> Option<f64>;                 // the next start, 5 s after the last one
    pub fn poll(&mut self, now: f64) -> bool;
}
// ways/counsellor.rs
pub struct Settings { pub condition: String, pub user_type: String, pub theme: String, pub system_prompt: String }
pub enum Answer { Sentence { first: bool, text: String }, End, Log(String), Nothing }
impl Counsellor {
    pub fn new(language: Language, settings: Settings) -> Counsellor;
    /// The line for the script, or why there is none: an answer is being written, or the text is empty.
    pub fn ask(&mut self, text: &str) -> Result<Vec<u8>, &'static str>;
    pub fn start(&mut self) -> Result<Vec<u8>, &'static str>;
    pub fn stop(&mut self) -> Vec<u8>;
    pub fn read(&mut self, line: &str) -> Answer;
    pub fn ended(&mut self);
}
// fml.rs
/// The intentions of a sentence, with no XML on the way.
pub fn sentence(text: &str) -> Vec<Intention>;
// greta-bus: `Topics::conversation`, and
BusMessage::Conversation { text: String }
// ways/mod.rs: `run` hands the text of the topic to `command`, and wakes up for what is due in the service or here
impl Ways {
    pub fn command(&mut self, text: &str, clock: &dyn Fn() -> f64);
    pub fn next_due(&self) -> Option<f64>;
    pub fn poll(&mut self, now: f64);
}
```
- A first sentence is submitted with `replace`, the others and `bin/fml_endSentence.xml` with `append`, in the order of
  the lines. The words are cut at each space as Java's `split(" ")` does.
- A request is one line in ISO-8859-1, `?` for what it does not have; a line break in the text becomes a space.
- `start` and `send` while an answer is being written give a line on the output; `stop` always goes.
- `fake_script` looks at the name of the script among its arguments and plays that part: it connects, writes what it
  gets to its error output, and answers with the lines of the file that `FAKE_SCRIPT` names.

- [x] **Step 1:** Move the child process, nothing else; the tests of `greta-tts` stay as they are. Commit
  `refactor(greta-tts): the child process on its own`.
- [x] **Step 2:** Tests without a script: `the_request_is_javas` (the line of the contract; `cœur` → `c?ur`; a line
  break); `a_sentence_is_as_its_document` (`sentence` equals `parse` of what `TextToFML` builds: two spaces, a space at
  the end, one word); `any_text_is_spoken` (`&`, `<b>`, quotes, `é`, `œ`: in the SSML, escaped as step 8 does);
  `only_a_line_of_its_own_ends_an_answer` (`STOP` and `STOP ` do, `il a dit STOP.` is said);
  `diagnostics_are_not_spoken` (the prefixes of the contract); `a_second_question_is_dropped` (as Java);
  `the_answer_ends_with_the_script`.
- [x] **Step 3:** Tests of the script with `fake_script`: `accents_survive` (UTF-8 on every system);
  `a_script_that_ends_is_started_again` (by the next request, not before 5 s after its last start; the test gives the
  clock); `a_request_waits_for_the_script`; `it_ends_with_the_core` (Unix: the PID is gone);
  `without_its_variable_the_core_does_not_start`.
- [x] **Step 4:** `tests/program.rs`: `an_answer_is_spoken_in_order` (`start` on the topic; three sentences, the second
  the longest; the sounds in order without overlap; `start` and `end` for `fml-endSentence-<n>` alone).
- [x] **Step 5:** Implement. `BUILD.md`: the options, the variable, and how to send `start` from Python. Commit
  `feat(greta-core): the counsellor's answers without Java`, push.

### Task 8: Listening to the user

**Files:** Create `greta-core/src/ways/deepgram.rs`, `tests/ways_deepgram.rs`; modify `src/{options,ways/mod}.rs`,
`examples/fake_script.rs`, `tests/program.rs`, `BUILD.md`.

**Interfaces:**
```rust
pub enum Do { Nothing, Listen, Stop, Send(String), Log(String) }   // Send: to the counsellor, then stop listening
pub struct Ear;
impl Ear {
    pub fn new(automatic: bool) -> Ear;
    /// The script is there, or has left.
    pub fn connected(&mut self, there: bool) -> Do;
    /// A line of its output.
    pub fn heard(&mut self, line: &str, now: f64) -> Do;
    /// She is asked for an answer: she does not listen until its end.
    pub fn answers(&mut self) -> Do;
    pub fn told(&mut self, feedback: &Feedback) -> Do;
    /// `listen`, `stop listening`.
    pub fn asked(&mut self, listen: bool) -> Do;
    pub fn next_due(&self) -> Option<f64>;   // the next try after a failure
    pub fn poll(&mut self, now: f64) -> Do;
}
// ways/mod.rs: `run` hands over `Service::told` after each step
impl Ways {
    pub fn told(&mut self, told: &[Feedback], service: &mut Service, now: f64);
}
```
- `Listen` sends the language, `Stop` sends `STOP`. What the script sends on the socket is read and dropped.
- Feedback counts for the ids of the counsellor only, by their beginning: `fml-mistral`, `fml-endSentence`.
- With `--listen-automatically` it listens as soon as the script is there, like Java's box. The output says so, since
  the user's voice then goes to the service.
- `Could not open socket` and `Failed to connect to Deepgram` mean that it does not listen: a line on the output, and in
  automatic mode the next try after 5 s. An `Interim Results` line is never shown.

- [x] **Step 1:** Tests: `each_line_does_what_java_does` (the table of the contract, listening or not, automatic or
  not); `the_filter_is_javas` (empty; twice in one turn; the same but for accents, capitals and marks within 3 s, and
  after); `a_pause_does_not_end_the_listening` (bug 1); `she_listens_again_after_an_answer`;
  `she_listens_again_after_an_interruption` (`stopped`, and `dead`); `other_requests_change_nothing` (a client's, a
  nod); `a_failure_is_told_and_tried_again`.
- [x] **Step 2:** `tests/program.rs`: `a_conversation_goes_round` (both fakes, automatic: `Speech Final: …` → the
  counsellor gets that text → its answer is spoken → `STOP` before it and the language after it, twice in a row).
- [x] **Step 3:** Implement. Commit `feat(greta-core): DeepGram without Java`, push.

### Task 9: Microsaccades

**Files:** Create `greta-core/src/ways/saccades.rs`; modify `src/face/{mod,keys}.rs`,
`src/{options,service,ways/mod}.rs`; session `saccades` in `tests/fixtures/ways/`; tests in `tests/ways_face.rs`.

**Interfaces:**
```rust
/// The eyes of one movement: `GazeKeyframeGenerator` for a gaze shift without target.
pub(crate) fn glance(direction: Direction, degrees: f64) -> Vec<(f64, ActionUnits)>;
pub struct Saccades;                                       // decision 9
impl Saccades {
    pub fn new(draw: RandomDraw, now: f64) -> Saccades;
    pub fn next_due(&self) -> f64;
    /// The direction and the angle of the movement that is due.
    pub fn due(&mut self, now: f64) -> Option<(Direction, f64)>;
}
// service.rs
impl Service { pub fn glance(&mut self, direction: Direction, degrees: f64, now: f64); }
```

- [x] **Step 1:** Session: Java's keyframes for the 8 directions and 4 angles.
- [x] **Step 2:** Tests: `glances_are_javas`; `angles_go_up_and_down` (1, 2, 3, 4, 4, 3, 2, 1, 1, 2, …);
  `pauses_are_300_to_499_ms`; `nothing_waits_for_them` (20 s of movements, then a request with `append` starts at once:
  Java 5 s late); `they_mix_with_a_gaze_and_a_listening_face` (only the eyes change).
- [x] **Step 3:** Implement. Commit `feat(greta-core): microsaccades that hold up nothing`, push.

### Task 10: Acceptance

**Files:** Create `docs/rust-port/step-9-by-hand.md`; modify the contracts, `docs/rust-port/{plan.md,data/README.md}`,
`BUILD.md`.

- [x] **Step 1: nothing changed without options.** The 16 reference tests on `greta-core` here and in CI on all three
  systems; `check_stage3.py` and `check_stage4.py` beside Java; Java itself: `tests/test_configs.py` and its reference
  tests.
- [x] **Step 2: everything at once**, a minute, with LENA, the fakes, lines of a model at 25 a second and all options.
  Expected: no frame of body or face missing or doubled, every word answered, sentences in order, no line of an error;
  memory at the end not above that after 10 s by more than 10 %.
- [ ] **Step 3: the real MODIFF_VQ model.** Its files are in the repository; PyTorch and its audio model are not on this
  machine, and are large. **Ask the maintainer before downloading.** Then: OpenFace lines from the fixture go in, faces
  come out; how many a second. Without the download it joins the list of step 4.
  *Not done: it is on that list until the maintainer says yes to the download.*
- [x] **Step 4: the list for the maintainer**, `step-9-by-hand.md`: DeepGram.py, the counsellor, Sam VAP, OpenFace and
  the model, one after the other, then together: the command, what must be seen, and which contract to look at if not.
  With a minute of OpenFace to record for the fixtures, and a warning: the counsellor writes each conversation into its
  folder `logs/`, which git does not ignore, in a public repository.
- [x] **Step 5:** Results into the contracts and `plan.md`: step 9 done but for what step 4 lists, by name as
  **unverified**. Commit `test(greta-core): acceptance of step 9`, push.

## Done when

Steps 1 and 2 of Task 10 hold, each with its command and result in `modiff-vq-config.md`, and the maintainer has the
list. What stays open then: that list; the voice of LENA (step 4) and her picture (step 5); the retirement of the Java,
which is the maintainer's decision.
