# Rust core, stage 1 (intentions, planning, timing, audio) Implementation Plan

> **For agentic workers:** Implement this plan task by task with the `test-driven-development` skill, and use `verification-before-completion` before marking a task done. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A Rust service, `greta-core`, that reads FML from the bus and publishes, on shadow topics, the audio and the
`start`/`end` feedback that Java's Planner and Realizer produce, passing the stage-1 acceptance.

**Architecture:** A library crate `rust/crates/greta-core` of pure modules (FML parse, time references, speech
through `greta-tts`, lexicon and expressivity, signal selection behind an injected `Draw`, planner, realizer timing)
and a binary that wires them to `greta-bus`. Two test levels: fixture tests against Java recordings of the same
request (Java's Planner choices and timing, recorded through the loopback BML config), with the draws replayed so
the Rust core makes Java's choices; then the acceptance measurement on shadow topics.

**Tech Stack:** Rust 2024 workspace in `rust/`; `greta-bus` (STOMP), `greta-tts` (replay); one new XML crate
(`roxmltree` proposed, checked in Task 2); Python via `uv` for recording scripts.

**Spec:** `docs/rust-port/contracts/fml-to-intentions.md`, `behavior-planner.md`, `behavior-realizer-timing.md`
(stage-1 acceptance at its end), `azuretts.md` (SSML sent to the TTS), `activemq-audio-sender.md`,
`activemq-bml-callbacks-sender.md` (message formats); `docs/rust-port/plan.md` ("Rust core").

## Global Constraints

- Branch `rust-port` only; no push; commit as `git -c core.hooksPath=tools/git-hooks commit`; no AI attribution.
- Before each commit: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` (in `rust/`),
  `uv run pytest` (repo root).
- A new dependency: `cargo search <name>` and its docs.rs page first; write the version found; note the check in the
  commit message.
- Keep Java's behaviour, known bugs included, except the two decisions of 2026-12-20: no deictic gaze when the target
  is missing or empty; an FML function without `type` makes the core log an error and drop the request.
- Fixtures are produced by committed scripts, never edited by hand; `tests/golden/`, `tests/tts/`,
  `tests/tolerances.toml` are not touched.
- The core never publishes on a Java destination: audio on `/topic/greta.shadow.audio`, feedback on
  `/topic/greta.shadow.greta.output.feedback.BML`.
- Character data is read from `bin/` exactly as the test config resolves it: `Common/Data/characters/Camille_deterministic.ini`
  (`LEXICON` line 12, `BASELINE` line 31) over `default.ini` (`QUALIFIERS` line 5); paths are relative to `bin/`.
- Only one Greta at a time (port 61613); stop what you start, by its PID.
- Any fact of a contract not marked ✓ is confirmed by a test before code relies on it; a contradiction found on the
  way is written into the contract in the same commit (as the boundary timing was, `e0cf8302`).

## Review Focus

1. **A sentence missing from `tests/tts/`**: Java logs the replay error and realizes the request without audio
   (read in the code in Task 4, not observed: `AzureTTS.java:266-271`, `:327-329`, the speech keeps no audio, its end
   = its start, its `tm` markers no value); the core must not hang or crash: it logs the error, publishes no audio, and still sends `start`
   then `end`. Test in Task 4 (`missing_recording_is_an_error_not_a_panic`) and Task 8 (`request_without_audio_ends`).
2. **A function whose `name-type` and `name-*` are both missing from the lexicon**: no signal for it, the rest of the
   request is planned. Test in Task 6 (`unknown_function_selects_nothing`).
3. **A second FML arriving while the first is realized** (`blend`): the second's absolute start is "now", and the
   last-keyframe time only grows. Test in Task 7 (`blend_keeps_the_latest_end`).
4. **Messages the core does not handle in stage 1** (cancel, FML with `stop`/`renew` ids, unknown root attributes):
   ignored with a log line, never a crash. Test in Task 8 (`cancel_is_ignored_in_stage_1`).
5. **Random draws**: the production `Draw` must match Java's maths (`u <= p`, `(int)(u * n)`, cumulative alternative
   probabilities), or the Rust distribution drifts from Java's while every replayed-draw test still passes. Test in
   Task 5 (`random_draw_follows_java_formulas`).

---

### Task 1: Java trace fixtures

Record, for each test FML, what Java's Planner chose (with times) and what its Realizer timed, for the same request.

**Files:**
- Create: `rust/crates/greta-core/tests/fixtures/record.py`, `README.md`, `meta.json`, `java/<NN>-<pass>.json`
- Create: `rust/crates/greta-core/Cargo.toml`, `src/lib.rs` (empty crate, so the folder is a workspace member)

**Interfaces:**
- Produces: one JSON per request: `{"fml": "03-geste-pointage", "pass": 1, "request_id": "...", "bml": "<bml…>",
  "feedback": ["start","end"], "start_ms": n, "end_ms": n, "audio_start_s": x, "audio_bytes": n,
  "audio_sha256": "...", "end_after_audio_ms": n}` where `end_after_audio_ms = end_ms − round(audio_start_s·1000)`
  (absent without audio).

- [x] **Step 1:** `record.py` (stdlib only, like `measure_timing.py`, reusing its `Stomp` and `play`): subscribes also
  to `/topic/greta.loopback.BML`, plays every `tests/fml/*.xml` `--passes` times against Greta started with
  `bin/Configurations/RustPort/loopback-bml-headless-activemq.xml`, writes the JSON above (BML kept verbatim).
- [x] **Step 2:** Run it, 3 passes, Greta with `GRETA_TTS_REPLAY=tests/tts`; expected: 48 files; every spoken
  request has a BML with one `s1b_0` (two in 12); `10-rire` has an empty `<bml>` (known loss).
- [x] **Step 3:** `README.md`: how to record, and the loopback losses that the fixtures inherit (no torso, no laugh,
  gaze without its lexicon reference; `behavior-planner.md`); `meta.json`: date, commit, OS, Java.
- [x] **Step 4:** Commit (`test: Java trace fixtures for the Rust core, stage 1`).

### Task 2: FML → intentions

**Files:**
- Create: `rust/crates/greta-core/src/fml.rs`, `src/time.rs`; Test: `rust/crates/greta-core/tests/fml.rs`
- Modify: `rust/Cargo.toml` (workspace dependency `roxmltree` after the check), `greta-core/Cargo.toml`

**Interfaces:**
- Produces:
  `pub fn parse(xml: &str) -> Result<Vec<Intention>, FmlError>`;
  `pub struct Intention { pub id: String, pub name: String, pub kind: String, pub start: TimeRef,
  pub end: TimeRef, pub importance: f64, pub target: Option<String>, pub body: Body }` (`name` and `kind` are Java's
  `getName()` and `getType()`: `speech`/`speech`, `boundary`/`LL`, `laugh`/`laugh`, `performative`/`greet`; `kind`
  was `Option<String>` until Task 2 found that Java always has a type);
  `pub enum Body { Speech(Speech), Boundary { kind: BoundaryKind, speech: String }, Laugh { intensity: f64 },
  Emotion { intensity: f64 }, Basic }`; `pub enum BoundaryKind { L, H, LL, LH, HL, HH }` with `of(&str)`
  (`Boundary.typeOf`), `as_str()` and `default_duration()` (0.3 s for `L`, 0.5 s otherwise, `Boundary.java:38`);
  `pub struct Speech { pub id: String, pub language: String, pub parts: Vec<SpeechPart> }`,
  `pub enum SpeechPart { Text(String), Mark(String), Boundary { id: String, duration: f64 } }` (`duration`, the
  SSML break, added in Task 4);
  `pub enum FmlError { Xml(String), Unsupported(String), MissingType(String) }`.
- In `src/time.rs`: `pub enum TimeRef { Value(f64), Sync { target: String, offset: f64 }, Unset }`,
  `pub fn TimeRef::parse(text: &str) -> Result<TimeRef, FmlError>` (`"s1:tm1+0.5"`, `"s1:end"`, `"0.0"`, offsets
  summed; the `before(`/`after(`/`around(`/`at(` forms and parentheses of `SynchPoint.java:207-279` give
  `Unsupported`, unused by the tests).

- [x] **Step 1:** Tests, one per behaviour of the contract's table, on the 16 test files: `test_01_order` (speech,
  boundary, then `p1` performative `greet`, importance 1.0, start `s1:tm1`, end `s1:tm3`); `test_01_speech_parts`
  equals the contract's example list; `test_03_deictic_is_one_intention_with_empty_target`; `test_10_laugh`
  (start 0, end 3, intensity 0.8, importance 0.5); `test_12_two_speeches` (s2 start `s1:end+0.3`);
  `missing_type_is_an_error` (decision of 2026-12-20); `element_without_id_is_skipped`; `parse_offsets` (the
  three forms of `TimeRef::parse`).
- [x] **Step 2:** Run `cargo test -p greta-core --test fml`: fails (no `parse`).
- [x] **Step 3:** `cargo search roxmltree`, docs.rs; add it; implement `parse` (namespace-aware, document order,
  whitespace collapsed with `\s+` → `" "`).
- [x] **Step 4:** Tests pass; commit (`feat(greta-core): FML to intentions`, with the dependency check):
  `901e0270`, 23 tests.

### Task 3: Time references and the temporizer

**Files:** Create `src/time.rs`; Test `tests/time.rs`.

**Interfaces:**
- Consumes: `TimeRef` (Task 2).
- Produces: `pub struct Marker { pub name: String, pub value: Option<f64>, pub refs: Vec<TimeRef> }` with
  `Marker::new(name: &str, time: TimeRef)` (no reference for `Unset`);
  `pub trait Timed { fn id(&self) -> &str; fn markers(&self) -> &[Marker]; fn markers_mut(&mut self) -> &mut
  Vec<Marker>; fn marker_index(&self, name: &str) -> Option<usize> }` (`marker_index` is `getTimeMarker`: by default
  the marker of that name, case ignored; a speech overrides it to compare exactly, signals to add aliases; `start` and
  `end` are the markers of those names);
  `pub trait Scheduler { fn schedule(&mut self, item: &mut dyn Timed) -> Result<(), String>; }` (called, as Java's
  `schedule()`, for an item with a marker that has neither value nor reference: the planner's scheduler speaks
  speech through Task 4; a boundary needs nothing, its Java shift is invisible, `behavior-planner.md`);
  `pub fn temporize(items: &mut [&mut dyn Timed], scheduler: &mut dyn Scheduler) -> Result<(), String>` (`Err` only
  from the scheduler; references that never resolve end the loop with an error log and `Ok`, as Java's ignored
  `false`).
- The resolution order is `Temporizer.java` (the whole file is the spec); after every visit, queued items included,
  start ≤ 0, NaN or ∞ → 0, end ≤ 0, NaN or ∞ → start (`:143-148`), so a forward reference gives start 0 (known bug).

- [x] **Step 1:** Tests (a test `Scheduler` sets fixed values): `references_resolve_in_dependency_order`
  (s2 start `s1:end+0.3` after s1); `boundary_starts_at_its_tm` (start = tm4, end = tm4 + 0.5, as observed);
  `nonpositive_start_becomes_zero`.
- [x] **Step 2–4:** fail, implement, pass; commit (`feat(greta-core): time references and temporizer`):
  `be67c3a5`, 9 tests (the three above, plus the clamp of an unset end, the forward-reference bug, a stalled loop, a
  target without item, marker name case, a scheduler error).

### Task 4: Speech through the TTS

**Files:** Create `src/speech.rs`; Test `tests/speech.rs`.

**Interfaces:**
- Consumes: `greta_tts::worker::{Synthesizer, Replay, Synthesis}`, `greta_tts::ssml::{adapt, python_strip}`,
  `greta_tts::protocol::Event`.
- Produces: `pub fn ssml_of(speech: &Speech) -> String` (exactly the SSML Java's AzureTTS client sends,
  `azuretts.md`); `pub struct Spoken { pub wav: Vec<u8>, pub duration: f64, pub marks: Vec<(String, f64)> }` (marks
  in seconds from the speech's start, `end` always last);
  `pub fn speak(speech: &Speech, voice: &str, tts: &mut dyn Synthesizer) -> Result<Spoken, String>`.
- Duration = `floor(wav.len() / 32)` ms, header included (`Audio.java:193-198`); bookmarks, sorted by time with one
  more at the duration, set marks **by position** over `[start, tm…, end]` after `start`; with too few, the extra one
  fills the next marker, the later ones keep no value and `end` is the latest time (`AzureTTS.java:340-368`,
  `:554-648`; corrected in Task 4: "missing ones = start + duration" was wrong).

- [x] **Step 1:** Tests: `ssml_matches_java_traffic`: for every request of
  `rust/crates/greta-tts/tests/fixtures/requests.bin`, the SSML built from the matching test FML equals the recorded
  body; `durations_match_java`: for the 15 spoken FML, `duration` = Java's `audio_bytes / 32` ms (Task 1 fixtures);
  `marks_by_position`; `missing_recording_is_an_error_not_a_panic`.
- [x] **Step 2–4:** fail, implement, pass; commit (`feat(greta-core): speech through greta-tts`): `bfcb9890`
  (boundary durations in the speech parts, for the `<break>`), `feff656c`; 7 tests (the four above, plus
  `ssml_escapes_like_java` on Greta's own SSML, `missing_bookmarks_take_the_duration_once`,
  `duration_truncates_to_the_millisecond`).

### Task 5: Character data and the draw

**Files:** Create `src/character.rs`, `src/lexicon.rs`, `src/expressivity.rs`, `src/draw.rs` (and the crate-private
`src/xml.rs`); Tests `tests/lexicon.rs`, `tests/draw.rs`. (As built in Task 5; the first draft had a `Choice` enum
and a `BehaviorSet` of core/implication rules, replaced because the shape draw needs the hole and can give no shape,
and because the selector needs the combinations in Java's order.)

**Interfaces:**
- Produces: `pub struct Character { pub lexicon: Lexicon, pub baseline: Expressivity, pub qualifiers: Qualifiers }`,
  `pub fn Character::load(bin: &Path, ini: &Path) -> Result<Character, String>`;
  `Lexicon::get(&self, name: &str, kind: &str) -> Option<&BehaviorSet>` (`name-kind`, then `name-*`, character's file
  then default, `Lexicon.java:218-235`); `BehaviorSet { name, signals: Vec<SignalItem>, combinations: Vec<Vec<usize>> }`
  (indices into `signals`, Java's order, constraints applied); `SignalItem { id, modality, shapes: Vec<Shape> (main
  first), total_probability, min_duration }`, `Shape { name, min, max, probability }`;
  `Expressivity { modalities: Vec<(String, Vec<Parameter>)> }` with `parameter(modality, name) -> Option<&Parameter>`,
  `Parameter { name, value, min, max }` with `value_in(min, max)`;
  `Qualifiers::apply(&self, base: &Expressivity, name: &str, kind: &str, importance: f64) -> Expressivity`.
- `pub trait Draw { fn keep(&mut self, intention: &str, combination: &[usize], set: &BehaviorSet, probability: f64) ->
  bool; fn combination(&mut self, intention: &str, options:
  &[&[usize]], set: &BehaviorSet) -> usize; fn shape(&mut self, signal: &str, item: &SignalItem, max_hole: f64) ->
  Option<usize>; }`; Java's formulas as `keeps(u, p)`, `picks(u, n)`, `shape_at(u, item, max_hole)`;
  `pub struct RandomDraw` (SplitMix64; `from_env()` seeds from `GRETA_CORE_SEED` or the clock, `seed_from`; no new
  dependency); `pub struct ReplayDraw::new(&[(signal id, shape name)])` (for tests: keeps an item of probability 1,
  and one of lower probability only in the recorded combination, the one carrying the told shapes at the told
  positions; takes that combination and the told shapes, an untold item's only shape, an untold intention's only
  combination; panics on a choice it was not
  told. `keep` got its combination in Task 6, for 07's third pass, where Java's draws dropped a combination).

- [x] **Step 1:** Tests: `boundary_ll_alternatives` (`lexicon_Camille.xml:1544-1557` as data); `sadness_rules`
  (core 4, implications 2↔3); `deterministic_baseline_oac_is_one`; `sadness_lowers_gesture_oac_to_0_7`;
  `random_draw_follows_java_formulas` (`u <= p` keeps; `(int)(u·n)`; alternatives by cumulative probability,
  `SignalItem.java:160-183`).
- [x] **Step 2–4:** fail, implement, pass; commit (`feat(greta-core): character data and draws`): `ba8c5a11`;
  14 tests (the five above, plus the lexicon fallbacks, the boundary qualifier, no qualifier, holes too short for a
  shape, SplitMix64 against its reference, same seed same draws, the replay and its panic, the seed source).

### Task 6: Signal selection and the planner

**Files:** Create `src/signals.rs`, `src/select.rs`, `src/planner.rs`; Test `tests/planner.rs`.

**Interfaces:**
- Consumes: Tasks 2–5.
- Produces: `pub enum Modality { Speech, Head, Face, Gaze, Gesture, Torso, Laugh, Shoulder }` with `of_item(&str)`
  (`SignalProvider.create`) and `name()`;
  `pub struct Signal { pub id: String, pub modality: Modality, pub lexeme: String, pub start: Option<f64>,
  pub end: Option<f64>, pub ready: Option<f64>, pub relax: Option<f64>, pub expressive: Expressive,
  pub target: Option<String>, pub audio: Option<Spoken> }` with `start_value()`/`end_value()` (0 without value),
  `Expressive { intensity, spc, tmp, fld, pwr, rep }` (what the selector sets, in place of the whole `Expressivity`
  of the first draft; `target` for the deictic gaze);
  `pub fn plan(fml: Vec<Intention>, character: &Character, voice: &str, tts: &mut dyn Synthesizer, draw: &mut dyn Draw) -> Result<Vec<Signal>, String>`.
- Order and rules: `behavior-planner.md` steps 1–7 (temporize, sort `Planner.java:174-213`, expressivity,
  `MultimodalSignalSelector` only, deictic-gaze rule as decided, timing by value, signal order as sent).

- [x] **Step 1:** Tests: `signals_match_java_bml`: for each Task 1 fixture, with `ReplayDraw` from its BML, the
  signals the BML carries (id, modality, lexeme, start/end/ready/relax to 1 ms) equal Rust's, skipping the
  documented losses; `test_03_has_no_deictic_gaze`; `unknown_function_selects_nothing`; `laugh_is_one_signal_0_to_3`.
- [x] **Step 2–4:** fail, implement, pass; commit (`feat(greta-core): signal selection and planner`): `92a7e785`
  and `4221ea57` (`ReplayDraw` for 07's third pass and 15's gaze), then `129688ed`; 8 tests (the four above on all 48
  fixtures, plus the deictic gaze with a target, a speech without recording, a head waiting for a head, faces never
  waiting).

### Task 7: Realizer timing

**Files:** Create `src/realizer.rs`; Test `tests/realizer.rs`.

**Interfaces:**
- Consumes: `Signal` (Task 6).
- Produces: `pub struct Realizer` with `Realizer::new(now: f64, gestuary: Gestuary)` (`Character` gained
  `gestuary`, Task 7);
  `pub struct Realized { pub absolute_start: f64, pub last_keyframe: f64, pub audio: Vec<(f64, Vec<u8>)> }`
  (each audio: start in seconds on the core clock, WAV bytes; 12 has two);
  `pub fn Realizer::realize(&mut self, signals: &[Signal], now: f64) -> Result<Realized, String>` (blend mode; an
  error for what stage 1 refuses: a gaze with a target, coarticulated or rest gestures);
  `pub fn keyframes(signals, gestuary) -> Result<Vec<Keyframe>, String>` (class, modality, signal, offset, duration),
  and `Spoken.phonemes`. Reference: Greta's own realizer on the 48 recorded BML (`tests/fixtures/realizer/`,
  `RealizerProbe.java`, added in Task 7).
- Extents per modality are those of Java's keyframe generators (`Realizer.java:87-216` and the generators it calls;
  the gesture one depends on TMP). Implement modality by modality, each with its test, in the order the fixtures
  need: speech/audio, face, head, torso, gaze, gesture, laugh.
- Input of the fixture test: the signals Task 6 plans with `ReplayDraw` from the fixture's BML. A fixture whose
  loopback BML lost a signal that changes the end (see Task 1's `README.md`) is listed there with the evidence,
  left out of this test, and covered by Task 9.

- [x] **Step 1:** Tests: `end_after_audio_matches_java`: for each Task 1 fixture with audio, Rust
  `last_keyframe − (absolute_start + speech start)`, in ms, is within **±2 ms** of `end_after_audio_ms`, one test
  case per fixture; `laugh_has_zero_length` (`10-rire`); `blend_keeps_the_latest_end`.
- [x] **Step 2–4:** fail, implement per modality until all pass; commit per modality
  (`feat(greta-core): realizer timing, <modality>`): `77aa8427` (Greta's own realizer on the 48 BML, the per-modality
  reference), `7b22b75b` (shared test helpers), `1e8f0cd8` speech and audio, `081fb1c3` face, `d9413874` head,
  `c65764e0` torso, `e1ccdb9a` gaze without target, `6f6ad673` gesture; 14 tests. Result: all 45 requests with audio
  end within 2 ms of Java's measured end (Rust 0–2 ms earlier: the end callback's polling); every modality's keyframe
  extent equals Greta's realizer's. No fixture had to be left out.

### Task 8: The service

**Files:** Create `src/callbacks.rs`, `src/service.rs`, `src/bin/greta-core.rs`; Modify
`rust/crates/greta-bus/src/messages.rs` (encoders); Tests `rust/crates/greta-bus/tests/fixtures.rs` (round-trip), `greta-core/tests/service.rs`,
`greta-core/tests/live.rs` (`#[ignore]`).

**Interfaces:**
- Produces in `greta-bus`: `pub fn encode_audio(topics: &Topics, audio: &Audio, number: u64) -> Outgoing` (`number`:
  what Java's `IDProvider` appends to the request id in `content-id`) and
  `pub fn encode_feedback(topics: &Topics, feedback: &Feedback) -> Outgoing`, byte-identical to the captured
  `audio.stomp`, `feedback-start.stomp`, `feedback-end.stomp` apart from destination and time;
  `Topics::shadow()` (prefix `greta.shadow.` on everything sent; the request topics `fml` and `cancel` unchanged).
- Produces in `greta-core`: binary `greta-core [--greta <dir>] [--host h] [--port p]`; one request at a time in
  arrival order; clock = seconds since start; publishes audio at realization and `start`/`end` feedback when the
  clock passes `absolute_start` and `last_keyframe` (the zero-length rule of `behavior-realizer-callbacks.md`);
  `Callbacks` with `register`, `poll`, `next_due`; `Service::new(topics, character, voice, tts, draw, now)`, `handle`,
  `poll`, `next_due`; `service::run(bus, service, clock)`; `fml::root`. Planning, TTS included, runs inside the service's
  loop: milliseconds with replayed sentences; a real synthesizer will need its own thread.

- [x] **Step 1:** Tests: `encoders_round_trip_captured_frames`; `request_without_audio_ends`;
  `cancel_is_ignored_in_stage_1`; live `shadow_01_has_java_audio_and_ends` (Greta running: the shadow audio of 01
  has Java's bytes, feedback `start` then `end`).
- [x] **Step 2–4:** fail, implement, pass; commit (`feat(greta-bus): audio and feedback encoders`, then
  `feat(greta-core): service on shadow topics`): `3b157eb1`, `d2c61ae2`.

### Task 9: Acceptance

**Files:** Modify `rust/crates/greta-bus/scripts/measure_timing.py` (`--shadow-out`, `--fml`, audio SHA-256; test
`tests/test_measure_timing.py`); Create `rust/crates/greta-core/scripts/check_stage1.py` (test
`tests/test_check_stage1.py`); data `docs/rust-port/data/{java,rust}-stage1-timing-2026-12-21.tsv`. Both tests also run in
`uv run pytest`.

(Instead of `--topic-prefix`: one run records both cores on the same requests, because the Java file of 2026-12-20 has no
audio hash. It stays the reference of the range.)

- [x] **Step 1:** `check_stage1.py <reference.tsv> <java.tsv> <rust.tsv>`: prints per FML Java's [min, max] of the
  reference and the Rust values, and fails unless every Rust pass is within [min − 40 ms, max + 40 ms], `start − audio
  start` ≤ 40 ms, audio SHA-256 equals Java's for the same request, the duration is the golden's, and `10-rire` is
  `start,end` without audio; a pytest in `tests/` runs it on small made-up TSVs (one passing, the others failing).
- [x] **Step 2:** Run Greta (`minimal-headless-activemq`, replay) and `greta-core` side by side; measure 5 passes; run the
  check against `java-stage1-timing-2026-12-20.tsv`: accepted, 80 requests, 0 problems.
- [x] **Step 3:** Run the reference layer (`GRETA_REQUIRED=1 uv run pytest tests/`) with the core running: Java's
  results unchanged (16 reference, 6 config tests pass), so the core disturbs nothing.
- [x] **Step 4:** Record the result in `plan.md` §10 and commit data and scripts; report to the maintainer before
  stage 2. Added on the way: 60 passes of 07 for its two variants, and `sadness_leaves_its_gesture_out_as_often_as_java`.
