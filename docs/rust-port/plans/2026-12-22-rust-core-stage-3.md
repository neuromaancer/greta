# Rust core, stage 3 (face and lips: FAP frames) Implementation Plan

> **For agentic workers:** Implement this plan task by task with the `test-driven-development` skill, and use `verification-before-completion` before marking a task done. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `greta-core` publishes on `/topic/greta.shadow.semaine.data.synthesis.lowlevel.video.FAP` the face frames
that Java's Realizer, Face Keyframe Performer, Lip Model and Lip Blender produce for the same request: same channels,
values within ±1 unit, one frame every 40 ms.

**Architecture:** The realizer gives its face and eyes keyframes their action units, and each speech its phonemes. A new
module `face/` has two sources, a timeline of action units and the lip frames of each speech, and joins them frame by
frame on the core's clock; `Service` sends each frame when it is due, and goes on between requests. Everything is
checked against files recorded from Greta's own compiled classes, with no Greta running; the live comparison on the bus
comes last.

**Tech Stack:** Rust 2024 workspace in `rust/`, no new dependency. A Java 8 probe and Python scripts for recording and
checking.

**Spec:** `docs/rust-port/contracts/behavior-realizer-face.md`, `face-keyframe-performer.md`, `lip-model.md`,
`lip-blender.md` (reviewed 2026-12-22, with the decisions), `activemq-fap-sender.md` (wire format). The contracts cite
the Java lines; read those lines before porting a part.

## Global Constraints

- Branch `rust-port` only. Commit as `git -c core.hooksPath=tools/git-hooks commit`, Conventional Commits, no AI
  attribution. **Push `rust-port` at the end of each task** (maintainer, 2026-12-22); let a CI run that matters finish
  first, since a push cancels it.
- Before each commit: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` (in `rust/`),
  `uv run pytest` (repo root).
- A commit never mixes moving code with changing behaviour.
- Exactness: frame numbers and channels equal, FAP values within ±1 unit, action units equal, keyframe times within
  1e-9. As in stage 2, a session with more than 1 % of its values 1 off is refused too.
- Java's known bugs are reproduced (all four contracts, "Known bugs"), the eyes' two included. **Exceptions, decided
  2026-12-22**: no skipped frame numbers; a fixed lead of the face of **4** frames; frames between two requests keep the
  previous request's id instead of an `AU Interpolation` one.
- Not ported: blinking, the face of the MPEG4 Animatable, the Frame Recorder, the SEMAINE command messages, the dump on
  standard output. Gazes with a target stay refused. `replace`, `append`, cancel: stage 4.
- Arithmetic as Java does it: `f32` where Java has `float` (the lips' times, targets and factors), the same order of
  operations, `as i32` for `(int)` (NaN gives 0 in both).
- `tests/golden/`, `tests/tts/`, `tests/fml/`, `tests/tolerances.toml` and `tests/reference.py` are not touched.
- Fixtures come from committed scripts, never edited by hand. JDK 8 (`JAVA_HOME`), `uv` for Python.
- Only one Greta at a time (port 61613); stop only what you started, by its PID.
- A contradiction with a contract is written into the contract in the same commit.

## Review Focus

1. **Expressions the 16 FML never show.** They use 10 of the 127 face and gaze names of `lexicon_Camille.xml`, two of
   which move nothing, and the reference check does not see the face in 12 of 15 FML. Any other FML must make Java's
   face, and a name without an entry (52 of them) must leave the face still, not stop the request. Test in Tasks 4 and
   5: session `names`.
2. **Sounds in an order never met.** The test sentences have 156 of the 256 ordered pairs of phonemes; another sentence
   has others, and may have two visemes at the same time or fewer than three. Test in Task 6: session `phonemes`.
3. **A request that arrives while another speaks or shows a face**: the lips change over from the third frame on, the
   old face is let go, and an action unit cleared before keeps its old value inside. Test in Task 4 (`timeline.tsv`,
   `a_cleared_unit_keeps_its_value`) and Task 7 (session `stream`).
4. **The core wakes late, or the computer slept.** Up to a second: every frame leaves, in order. More: the stream starts
   again at the clock instead of sending a flood of old frames. Test in Task 7 (`late_frames_leave_in_order`,
   `after_more_than_a_second_the_stream_starts_again_at_the_clock`).
5. **A face without speech, and a speech without audio** (the TTS failed). The first is sent whole, its mouth not
   halved; the second has no time marks, so the planner drops its other signals: the face stays as it was, the request
   ends and the next one plays. Test in Task 7 (session `stream`, `without_lips_the_face_is_sent_as_it_is`) and Task 8
   (`a_speech_without_audio_leaves_the_face_as_it_is`).

## File Structure

| File (`rust/crates/greta-core/`) | Responsibility |
|---|---|
| `tests/fixtures/face/FaceProbe.java`, `record.py`, `README.md` | record what Java computes |
| `tests/common/face.rs` (new) | read the fixtures |
| `src/speech.rs` | adds the phonemes of a sentence |
| `src/face/mod.rs` (new) | `Face`: the blend, the clock, what is held |
| `src/face/units.rs` (new) | `ActionUnits`, the face library, action units → FAP |
| `src/face/timeline.rs` (new) | `Timeline`: the port of `AUAPFrameInterpolator` |
| `src/face/keys.rs` (new) | faces and gazes → keyframes of action units |
| `src/face/lips.rs` (new) | `LipModel`: targets, times, values, frames |
| `src/face/coarticulation.rs` (new) | the mix of a phoneme's targets with its neighbours' |
| `src/realizer.rs`, `src/character.rs` | the keyframes' content; the new files of the character |
| `src/service.rs`, `src/bin/greta-core.rs`, `greta-bus/src/messages.rs` | sending the frames |
| `scripts/capture_stage3.py`, `scripts/check_stage3.py`, `tests/live_faces.rs` (new) | live acceptance |

---

### Task 1: Face and lip fixtures

**Files:**
- Create: `tests/fixtures/face/{FaceProbe.java,record.py,README.md}`, `tests/fixtures/face/<session>.{keys,fap}` and,
  for the sessions whose BML is not in `../java/`, `<session>.bml`; `tests/fixtures/face/{data,timeline}.tsv`;
  `tests/common/face.rs` (reader); test `tests/face_fixtures.rs`

**Interfaces:**
- Produces, per session, text files of blocks that begin with `request <name> <clock> <start>` (seconds, as in
  `../body/`); no request makes Java throw, and the probe stops if one does:
  - `.keys`: `set <signal> <reference|tmp|start> <value>` for what the BML cannot carry and the probe sets on the signal
    (the name of a gaze, the TMP of a face, the start of 12's second speech, which is `s1:end+0.3` in the BML);
    `phonemes <offset> <type>:<seconds> …` per speech, as the Realizer gives them, before the Lip Model pads them; `au
    <offset> <unit><r|l>=<value> …` per AU keyframe, in Java's order, nothing after the offset if it is empty. Numbers
    as `Double.toString`;
  - `.fap`: `face`, then Java's face frames (Simple AU Performer); `lips`, then its lip frames, one part per speech. In
    each, a line `channels <c1> <c2> …` when the set of channels changes, and `<number> <v1> <v2> …` per frame, Java's
    absolute number;
  - `stream.fap` is one block: `out <request>` when the id changes (`-` for an `AU Interpolation` one), then the frames.
- Sessions, requests in file order:

| Session | Content | Start |
|---|---|---|
| `pass1`, `pass2`, `pass3` | the 45 recorded requests with audio; 07 and 15 get back the gazes that the loopback loses (`gaze=look_down`, `gaze=look_left`) | 13 ms into a frame |
| `whole` | pass 2 again (known bug 1 of the performer) | on a whole frame |
| `names` | the 127 face and gaze names of the lexicon, one per request, `faceexp=neutral` as a face and as a gaze; length, intensity and TMP go through fixed lists that reach both rows of the contract's table of times, attack = decay, and intensities of 0 and above 1 | 13 ms |
| `faces` | hand-made: two faces that overlap; one inside another; two on the same frames; one that lasts no time; a face with a gaze, with and without an entry; two gazes | 13 ms |
| `phonemes` | no BML: one walk through all 256 ordered pairs of the 16 types, cut in 8, and 8 seeded random ones; lengths from a fixed list with 0 and 0.4 s in it; then `d a`, a single vowel, a list without a pause at either end, one that ends in two pauses | 13 ms |
| `tension` | `phonemes` with the lip tension of `default.ini` (upper 50, lower 70) | 13 ms |
| `stream` | one timeline for all, the Lip Blender's own `tick()` called once per frame number until 2 s after the last request: 07; 08, 1 s later; 15 and 16, each once the one before is over; 10-rire; a hand-made `joy` without speech; 12, and 03 during its second sentence | 13 ms |

- `data.tsv`: `expression <name> <unit><r|l>=<intensity> …` for each entry of the face library;
  `unit <n><r|l> <value> <fap>=<value> …` for each AU 1–64 and side, at 1000, 333 and 2500.
- `timeline.tsv`: 40 seeded scripts on Java's `AUAPFrameInterpolator`: `script <n>`, then `blend <request>
  <frame>:<units> …` and `read <frame> <clock> <request or -> <units>` in the order they were made; the reads go up by
  one frame, and blends come between them, at, before and after existing keys.
- Reader: `pub fn session(name: &str) -> Vec<Request>`, `pub fn stream() -> (Vec<Request>, Vec<(Option<String>,
  ParamFrame)>)` (its requests, without frames of their own, and what the blender gave out), `pub type Units =
  Vec<(usize, char, i32)>` (AU, `r` or `l`, value); `pub struct Request { pub name: String, pub clock: f64, pub start:
  f64, pub signals: Vec<Signal>, pub phonemes: Vec<(f64, Vec<(String, f64)>)>, pub keys: Vec<(f64, Units)>, pub face:
  Vec<ParamFrame>, pub lips: Vec<Vec<ParamFrame>> }`. `signals` come from `common::body`'s `signals`, made public, with
  the `set` lines applied.

- [x] **Step 1:** Commit the probe from its scratch version with the formats and sessions above, and `record.py`
  modelled on `tests/fixtures/body/record.py`. Two threads must be stopped before anything is computed, because they
  read the same keys and clear units in them: the performer's (`stopInterpolate`) and the blender's (`Blender.end`),
  both by reflection. In `stream`, after each step of the clock, wait until the Lip Model's thread has read the clock
  once more and let go of its lock, read the timeline 4 frames ahead as the performer's thread does, then `tick()`; the
  first request comes before the tick of its frame, the others after it. Phoneme types come from Java's own
  `AzureTTSConstants.visemeId2IPAPhoneme` and `ClientPhoneme`, not from a copy of the table.
- [x] **Step 2:** Run `JAVA_HOME=<JDK 8> uv run python tests/fixtures/face/record.py` twice; expected: identical files.
  Expected too, and written in the README: 45 + 15 requests of the recorded BML; 128 in `names`, 44 of them with empty
  keyframes only: the 41 faces without an entry, and the two empty entries (`neutral`, as a face and as a gaze, and
  `embarrassment_signal_9`).
- [x] **Step 3:** `record.py --check-golden`: the rule of `lip-blender.md`, "Evidence", on the recorded frames;
  expected: 1,630 golden frames, 9 not explained (frames 0 to 2 of 01, 04, 08, 09, 11, 15), and FAP 23/24 of 16.
- [x] **Step 4:** The reader, with the tests `face_fixtures_are_complete` (every request of `../java/` with audio is in
  its pass; every frame has as many values as channels) and `keys_end_where_the_timing_says` (stage 1's realizer gives
  Java's last AU keyframe, which may end the request, for every request of `names` and `faces`; found when recording: a
  gaze alone whose name has an entry ends on a frame in Java, up to 40 ms before stage 1's, for 7 of the 128; the test
  names them, Task 5 makes it exact).
- [x] **Step 5:** Commit `test(greta-core): face and lip fixtures recorded from Java`, push.

### Task 2: Phonemes of a sentence

**Files:** Modify `src/speech.rs`, `src/realizer.rs`; tests `tests/speech.rs`, `tests/realizer.rs`.

**Interfaces:**
- Produces: `pub enum Sound` with one variant per constant of Java's `Phoneme.PhonemeType` (35), `Copy`;
  `Sound::name(self) -> &'static str` (Java's spelling), `Sound::named(name: &str) -> Option<Sound>`,
  `Sound::of_viseme(id: u32) -> Option<Sound>` (the contract's table: 12 is `a`);
  `pub struct Phoneme { pub sound: Sound, pub duration: f64 }`; `Spoken.phonemes: Vec<Phoneme>` instead of their sum;
  `pub fn lasting(phonemes: &[Phoneme]) -> f64` (the sum, in order); `Part::Phonemes(Vec<Phoneme>)` on the
  `PhonemSequence` keyframe.

- [x] **Step 1:** Tests: `every_viseme_has_its_phoneme` (ids 0 to 21; 22 is `None`);
  `the_test_sentences_have_javas_phonemes` (every speech of `pass1`: `speak` with the replayed TTS gives the types and
  durations of `.keys`, equal); `an_unknown_viseme_is_an_error` (the message names it; it goes the way of a failed
  synthesis); `a_speech_gives_its_phonemes` (the keyframe has them and `lasting` is its duration). They fail: no type.
- [x] **Step 2:** Implement; the two existing tests on durations (`phonemes_last_from_viseme_to_viseme`,
  `fewer_than_three_phonemes_get_pauses`) now read the list, with the same numbers.
- [x] **Step 3:** Tests pass; commit `feat(greta-core): phonemes of a sentence`, push.

### Task 3: Action units and their libraries

**Files:** Create `src/face/{mod,units}.rs`; modify `src/character.rs`, `src/realizer.rs` (`Libraries`), `src/lib.rs`;
test `tests/face_units.rs`.

**Interfaces:**
- Produces: `pub enum Side { Right, Left }`; `pub struct ActionUnits` (`Clone`, `Default`, `PartialEq`): for each AU 1
  to 64 and side, a value **and** a mark, since a cleared unit keeps its value (`face-keyframe-performer.md`,
  "Reading"); `put(&mut self, unit: usize, side: Side, intensity: f64)` (`(int)(intensity · 1000)`), `get(&self, unit:
  usize, side: Side) -> Option<i32>`, `is_empty(&self) -> bool`; `pub struct Action { pub unit: usize, pub side:
  Option<Side>, pub intensity: f64 }` (no side: both); `FaceLibrary::load(current: &Path, default: &Path) ->
  Result<FaceLibrary, String>`, `FaceLibrary::get(&self, name: &str) -> Option<&[Action]>` (`faceexp=joy`, upper and
  lower case alike); `AuLibrary::load(current, default)`, `AuLibrary::faps(&self, units: &ActionUnits) -> Fap`; `pub
  type Fap = [Option<i32>; 70]`; new fields `Libraries::faces: FaceLibrary`, `Character::units: AuLibrary`.

- [x] **Step 1:** Tests: `expressions_are_javas` and `units_move_javas_faps` (every line of `data.tsv`, equal);
  `both_signs_are_added` (two AUs that push the same FAP up and down give lowest + greatest);
  `a_unit_of_no_library_moves_nothing` (AU9); `camilles_units_come_first` (an AU that both libraries have is the one of
  `aulibrary_autodesk.xml`); `missing_file_is_an_error` (the path is in the message). They fail: no module.
- [x] **Step 2:** Implement; `Character::load` reads `FACELIBRARY` and `AULIBRARY` like its other keys.
- [x] **Step 3:** Tests pass; commit `feat(greta-core): action units and face library`, push.

### Task 4: The timeline of action units

**Files:** Create `src/face/timeline.rs`; test `tests/face_timeline.rs`.

**Interfaces:**
- Consumes: `ActionUnits`, `AuLibrary::faps`.
- Produces: `pub struct Timeline` (`Default`);
  `Timeline::blend(&mut self, keys: Vec<(i32, ActionUnits)>, request: Option<&str>)`;
  `Timeline::read(&mut self, frame: i32, now: f64) -> Option<(Option<String>, ActionUnits)>` (`None` after the last key;
  the request is `None` between the keys of two requests; reading clears units, so each frame is read once);
  `Timeline::keys(&self) -> impl Iterator<Item = (i32, &ActionUnits)>`; `Timeline::drop_empty(&mut self)`.

- [x] **Step 1:** Tests: `timeline_matches_java` (every script of `timeline.tsv`, ids and units equal);
  `a_cleared_unit_keeps_its_value` (keys 0: AU1 500 and 10: none; `read(0)` and `read(1)` give 500, `read(2)` nothing;
  then a key at 5 with AU1 100 leaves AU1 unset there, and one with 600 gives 560 at frame 3); `face_frames_match_java`
  (`pass1`–`pass3`, `whole`, `names`, `faces`: the `.keys` of a request, numbered `(int)((offset + start) · 25)`,
  blended into an empty timeline and read frame by frame, give the `face` frames of `.fap`). They fail: no module.
- [x] **Step 2:** Implement from `AUAPFrameInterpolator.java` (`blendSegment` `:127-180`, `insertFrame` `:223-245`,
  `getAUAPFrameAt` `:264-291`, `getAUAPFramesWithIdAt` `:313-383`, `interpolate` `:385-396`, `blendMax` `:398-404`,
  `cleanOldFrames` `:81-87`, on `now`).
- [x] **Step 3:** Tests pass; commit `feat(greta-core): timeline of action units`, push.

### Task 5: Face and eyes keyframes

**Files:** Create `src/face/keys.rs`; modify `src/realizer.rs`, `src/service.rs` (the log line); test
`tests/keyframes.rs`.

**Interfaces:**
- Consumes: `Timeline`, `FaceLibrary`.
- Produces: `Part::Face(Box<ActionUnits>)` on every `AUKeyFrame`; `Realized::unknown: Vec<String>`, the names without an
  entry, each once: the service logs them on one line per request. `Realizer::realize` keeps its signature.

- [x] **Step 1:** Tests: `face_keyframes_match_java` (`pass1`–`pass3`, `whole`, `names`, `faces`: order, offset, units);
  `an_unknown_expression_is_named_and_the_face_stays_still` (`faceexp=frown` and `gaze=look_at`: empty keyframes, AU
  61–64 at 0 for the gaze, both names in `unknown`); `the_eyes_grow_with_the_time` (known bugs 1 and 2: `gaze=look_down`
  from 0 s to 3.212 s ends with AU64 at 1606, both sides). They fail: no values.
- [x] **Step 2:** Implement: the times of a face (contract's table), its 5 keys, the 4 of a gaze with an entry and the 2
  of one without, `findExistingAU`; they take the place of `face_frames`, `face()` and `frame_of` in `src/realizer.rs`.
- [x] **Step 3:** Tests pass, those of `tests/realizer.rs` unchanged (times and ends as before; their BML has no gaze
  with a name), and `keys_end_where_the_timing_says` without its `on_a_frame`: the 4 keys of a gaze with an entry are on
  frames; commit
  `feat(greta-core): values of the face and eyes keyframes`, push.

### Task 6: Lip frames

**Files:** Create `src/face/{lips,coarticulation}.rs`; modify `src/character.rs`; test `tests/lips.rs`.

**Interfaces:**
- Consumes: `Phoneme`, `Fap`.
- Produces: `pub struct LipModel` (`Clone`), new field `Character::lips: LipModel`; `LipModel::load(data: &Path,
  settings: &LipSettings) -> Result<LipModel, String>`; `pub struct LipSettings { pub weights: [f64; 7], pub
  tension_upper: f32, pub tension_lower: f32 }` (weights in the order ULO, LLO, JAW, LW, ULP, LLP, CR; from the ini keys
  `WEIGHT_*`, `BASETENSIONSUP`, `BASETENSIONINF`); `LipModel::check(&self, phonemes: &[Phoneme]) -> Result<(), String>`
  (a type without targets: `c`, `h`, `q`); `LipModel::frames(&self, phonemes: &[Phoneme]) -> Vec<Fap>`: frame `i` is `i
  · 0.04` s after the phonemes begin; the last three have FAP 1 alone, at 0.

- [x] **Step 1:** Tests: `lip_frames_match_java` (`pass1`–`pass3`: each speech's phonemes give its `lips`, numbered from
  `(int)((offset + start) · 25)`); `every_pair_of_phonemes_matches_java` (`phonemes`);
  `the_default_tension_matches_java` (`tension`); `a_phoneme_without_targets_is_refused` (the message names it);
  `odd_lists_do_not_panic` (empty; one pause of 0 s; durations that sum below 0). They fail: no module.
- [x] **Step 2:** Implement in the contract's order: padding, neighbours, targets and times, mix, values, frames.
- [x] **Step 3:** Tests pass. If a value is off by more than 1: `systematic-debugging`, from the first frame that
  differs back to its two phonemes; never a wider tolerance.
- [x] **Step 4:** Measure `frames()` on 14 (longest sentence, 285 frames) in a release build; expected: under 10 ms,
  since it runs in the service's loop. Commit `feat(greta-core): lip frames`, push.

### Task 7: The face, frame by frame

**Files:** Modify `src/face/mod.rs`; test `tests/face.rs`.

**Interfaces:**
- Consumes: `Timeline`, `AuLibrary`, `LipModel`, `Realized`.
- Produces: `Face::new(units: AuLibrary, lips: LipModel) -> Face`;
  `Face::perform(&mut self, request: &str, realized: &Realized)`;
  `Face::due(&mut self, now: f64) -> Vec<(String, ParamFrame)>`; `Face::next_due(&self) -> Option<f64>`;
  `pub fn blend(face: &Fap, lips: &Fap) -> Fap` (contract's table, integer division for the halved channels).
- Decisions the contracts leave open:
  - the stream begins at the number `(int)(start · 25)` of the first request that has a face or a speech; from then on
    each number is given out once, and `next_due` is the last one + 1. Frame `n` reads the timeline at `n + 4`;
  - lips are taken up to `n + 2`, as the Lip Model's thread does: a later request cannot replace those two frames;
  - when `due` finds the last number more than 25 behind the clock, it goes on from the clock's number, with a log line.

- [x] **Step 1:** Tests: `the_stream_is_javas` (session `stream`, each request at its clock, in the probe's order:
  numbers, channels, values, and the id wherever Java's is a request's); `nothing_goes_out_before_the_first_request`;
  `the_last_frame_is_held_between_requests` (10 s after 08: one frame per number, the same values, the same id);
  `a_laugh_changes_nothing` (as the first request: `next_due` stays `None`; later: values and id as before);
  `late_frames_leave_in_order` (0.9 s late: every number, once);
  `after_more_than_a_second_the_stream_starts_again_at_the_clock` (an hour late: one frame, the clock's number);
  `without_lips_the_face_is_sent_as_it_is`; `the_mouth_is_halved_while_she_speaks` (`blend`: FAP 5 at −7 with lips at 0
  gives −3, FAP 12 at 200 with lips at 0 and FAP 1 at 500 gives 100). They fail: no function.
- [x] **Step 2:** Implement `tick` (`LipBlender.java:126-177`) with the three holds: face until the next one, lips for 5
  frames after the last, id with them.
- [x] **Step 3:** Tests pass; commit `feat(greta-core): the face frame by frame`, push.

### Task 8: Sending the frames

**Files:** Modify `rust/crates/greta-bus/src/messages.rs`, `src/service.rs`, `src/bin/greta-core.rs`, `src/lib.rs`;
tests `greta-bus/tests/fixtures.rs`, `tests/service.rs`, `tests/live.rs`.

**Interfaces:**
- Produces: `greta_bus::messages::encode_fap(topics: &Topics, request: &str, frame: &ParamFrame, wall_ms: u64) ->
  Outgoing` (both times are the wall clock's, unlike the BAP Sender's). `Service::poll` sends feedback, body frames and
  face frames; `Service::next_due` is the earliest of the three, so never `None` once a face is shown.
- `Service::play` runs `LipModel::check` on every speech before the realizer: a refused request leaves nothing behind.

- [x] **Step 1:** Tests: `fap_message_is_javas` (headers and body of `fap.stomp`); `face_frames_go_out_on_their_time`
  (01: the first number is that of the start, then one every 40 ms); `the_face_goes_on_after_the_end` (2 s after `end`:
  50 more frames, the same id, nothing of the body); `a_speech_without_audio_leaves_the_face_as_it_is` (08, then 08 with
  an empty TTS store: the held values go on, no lip channel comes, `end` does);
  `a_refused_phoneme_drops_the_whole_request` (nothing published, the next request plays). They fail: nothing sends face
  frames.
- [x] **Step 2:** Implement. `Bench::play_to_the_end` stops half a second after the last `end` instead of when nothing
  is due.
- [x] **Step 3:** Tests pass; `tests/live.rs` (ignored) expects face frames of 01 on the shadow topic too, and stops
  half a second after `end` instead of on silence; run it next to a Greta with replayed TTS. Commit `feat(greta-core):
  face frames on the shadow topic`, push.

### Task 9: Acceptance next to Java

**Files:** Create `scripts/capture_stage3.py`, `scripts/check_stage3.py`, `tests/live_faces.rs`,
`tests/test_check_stage3.py` (repo root; added to `testpaths` of `pyproject.toml`),
`docs/rust-port/data/stage3-2026-*.tsv`; modify `scripts/capture_stage2.py` (`Recorder` takes the stream it keeps), the
contracts, `plan.md` §10.

**Interfaces:**
- `capture_stage3.py --passes N --out DIR`: one capture for the checks of all three stages. `DIR/face/<pass>/<fml>/`:
  the Rust core's answer in the format of `tests/golden/`, `both.npz` (number, mask, values and arrival of every face
  frame of each core), `java.txt` and `rust.txt` (start of the audio, then the messages) for `live_faces.rs`;
  `DIR/face/<pass>/stream.npz`: the number and arrival of every face frame of each core, those between requests
  included; `DIR/body/`: the same as `capture_stage2.py`; `DIR/java-timing.tsv`, `rust-timing.tsv`: the table of
  `measure_timing.py`, for `check_stage1.py`.
- `check_stage3.py DIR/face`: rules 2 and 4; one line per request, exit status 1 on a problem. Rule 3 is
  `live_faces.rs`.

**Acceptance** (decided 2026-12-22, `lip-blender.md`): at least 5 passes of the 16 FML, both cores on the same requests,
replayed TTS:
1. **Fixtures**: the tests of Tasks 2 to 7.
2. **Goldens**: every Rust request passes `reference.compare` on FAP, audio and end against `tests/golden/` with the
   unchanged tolerances. This alone does not see the face in 12 of 15 FML.
3. **Java, same request** (`tests/live_faces.rs`): for some draw of the planner, from Java's start, every Java frame
   from the request's 4th on is the blend of the port's lip frame and the port's face frame 3 to 5 later (or the one
   held), within 1 unit on every channel, with one shift of at most 1 frame per sentence. Channels held from the request
   before are left out and counted. Stricter for the Rust core's own stream: from its own start, some draw gives
   **exactly** its frames, all of them.
4. **Clock**: the Rust numbers have no gap and no double from the first request to the last, and the spread of
   `arrival − number · 40 ms` (95th percentile − minimum) is at most Java's + 10 ms.
5. **Nothing broken**: `check_stage1.py` and `check_stage2.py` give 0 problems on a capture with the face frames going
   out, and the reference layer passes with the core running.

- [x] **Step 1:** Tests of `check_stage3.py` on small made-up captures: `accepts_a_steady_stream`, `reports_a_gap`,
  `reports_a_number_twice`, `reports_late_frames`, `reports_a_golden_problem`. They fail, then pass.
- [x] **Step 2:** Show that the check can fail: a build whose upper lip is 2 % wider, and one with a lead of 7 frames,
  both give problems under rule 3 (not committed).
- [x] **Step 3:** Run it: Greta with replayed TTS and `greta-core`, 5 passes; then the reference layer; stop both.
- [x] **Step 4:** Record the result, with what was **not** verified (Windows and Linux live, a real synthesizer), in the
  contracts and `plan.md`; commit the data and docs, push, follow the CI run.

## Not in this stage

Cancel, `replace` and `append` (stage 4); fixing Java's bugs, the eyes' first (after the switch, with 07 recorded
again); blinking (before the Rust core drives a visible character); gazes with a target; a real synthesizer; switching
any config to the Rust core (step 8).
