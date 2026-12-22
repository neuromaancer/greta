# Rust core, stage 4 (cancel, `replace`, `append`) Implementation Plan

> **For agentic workers:** Implement this plan task by task with the `test-driven-development` skill, and use `verification-before-completion` before marking a task done. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `greta-core` obeys `greta.input.cancel` and the root attributes `composition` and `reaction_type`: clients get
Java's feedback, and a request reported `stopped` or `dead` really stops, body, face and lips.

**Architecture:** A new `Mode` goes from the FML root to the realizer, which chooses the start and puts the mode into
`Realized`; the body, the face and the callbacks read it there. A cancel is the rest pose played in `replace` mode: no
second way to stop anything. What Java does right is checked against files recorded from its own classes; what the port
fixes, against its formula; the live comparison comes last.

**Tech Stack:** Rust 2024 workspace in `rust/`, no new dependency. The Java 8 probes and Python scripts of stages 2, 3.

**Spec:** `docs/rust-port/contracts/cancel-and-composition.md` (reviewed 2026-12-22, with the decisions),
`behavior-realizer-callbacks.md`, `activemq-cancelable-fml-receiver.md`. The contracts cite the Java lines; read those
lines before porting a part. "Bug n" below is the number in the first one's table.

## Global Constraints

- Branch `rust-port` only. Commit as `git -c core.hooksPath=tools/git-hooks commit`, Conventional Commits, no AI
  attribution. **Push `rust-port` at the end of each task**; let a CI run that matters finish first, since a push
  cancels it.
- Before each commit: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` (in `rust/`),
  `uv run pytest` (repo root).
- A commit never mixes moving code with changing behaviour.
- Exactness: frame numbers and channels equal, values within ±1 unit, times within 1e-9.
- Kept as in Java: the feedback, message for message; a cancel stops every request (bug 8). Fixed: bugs 1 to 6. Not
  reproduced: bug 7. Java's code is not changed.
- Still refused: ids with `stop` or `renew`, rest gestures in FML.
- `blend` stays exactly what it is: every test of stages 1 to 3 passes unchanged, except those that say that cancels
  and modes are ignored.
- Arithmetic as Java does it: `(int) (new * weight + old * (1 - weight))`, `as i32` for `(int)`.
- `tests/golden/`, `tests/tts/`, `tests/fml/`, `tests/tolerances.toml` and `tests/reference.py` are not touched.
- Fixtures come from committed scripts, never edited by hand. JDK 8 (`JAVA_HOME`), `uv` for Python.
- Only one Greta at a time (port 61613); stop only what you started, by its PID.
- A contradiction with a contract is written into the contract in the same commit.

## Decisions the contract leaves open

1. **What a fade starts from**: for each channel, the value it would show at that frame: that of the waiting frame, else
   the last one sent. Java takes only the waiting frame and counts 0 where it sets nothing, which makes an arm at rest
   jump. Both are the same where the old frames set the channel.
2. **What a fade goes to**: the new request's value; while it sets none yet, the first one it will set (its first frame
   is always empty); 0 if it never sets one. To 0 go the head and the torso, whatever moved them, and the arms and legs
   only if a waiting frame moves them: arms at rest are not at 0 and stay where they are.
3. **The next torso** starts where the last one stayed (stage 2). After a `replace` without a torso it stands at 0, so
   the realizer starts the next one from 0 too.
4. **HALT and OVERLAP outside the arms and legs**: what the new request sets is Java's from its first frame on, without
   a fade (acceptance, rule 4); what it does not set goes to 0 as in decision 2.
5. **The lips** close over the 5 frames after those already handed over: the old lips times 4/5, 3/5, … 0. A new
   sentence that begins at once is mixed into the old one as in Java instead.
6. **The face** is Java's own `replace`: neutral in the timeline at the 10th frame, so shown at the 6th, since the face
   is read 4 frames ahead. Java's cancel loses it only because the keys are removed first (bug 2), which the port does
   not do.
7. **Ids**: from a `replace` or a cancel on, body, face and lip frames carry the new request's id, except the lip frames
   already handed over (2 at most). In Java the face's have a made-up id.
8. **A cancel stops every request sent before it**, one that Java would still be planning included. In Java the cancel
   of A runs beside the planning of B, so B, sent a few milliseconds before the cancel, starts after it and survives
   (observed, 4 of 4); a little later it is stopped with A (bug 8). In the port it is always stopped. This is a third
   exception to the acceptance's rule 1.

## Review Focus

1. **A `replace` that the core refuses** (a gaze with a target, a sentence that was never recorded in replay mode, bad
   XML) must not stop what plays: nobody would speak at all. Test in Task 6
   (`a_refused_replace_stops_nothing`).
2. **A cancel or a `replace` while a fade still runs**, twice in a row or 0.1 s apart: the second starts from what is
   shown, without a jump. Tests in Tasks 4 (`a_fade_starts_from_the_fade_before`) and 5.
3. **Cancelling a queue**: A plays, B and C are appended. All three end, C's lips and gesture never come, and what is
   sent next starts at once and not after the time C would have taken. Test in Task 6
   (`a_cancel_empties_the_queue`).
4. **A `replace` when nothing plays**, the usual case for a client that always sends it: no jump, arms at rest do not
   move, no feedback for requests that are over. Tests in Tasks 4 (`arms_at_rest_stay`) and 6.
5. **A client that waits for a cancelled request that had not started**: Greta says `dead`, and `wait()` returns now.
   Test in Task 7.

## File Structure

| File (`rust/crates/greta-core/`) | Responsibility |
|---|---|
| `tests/fixtures/body/BodyProbe.java`, `record.py`, `README.md`; the same three in `tests/fixtures/face/` | record Java's modes and the rest pose |
| `src/mode.rs` (new) | `Mode`, `Reaction`: how a request joins those still playing |
| `src/fml.rs` | the root's `composition` and `reaction_type` |
| `src/realizer.rs`, `src/gesture.rs` | start and end by mode; the rest pose of a cancel |
| `src/callbacks.rs` | `stopped` and `dead` for all |
| `src/body/compose.rs` (new) | pure functions: the fade, HALT and OVERLAP |
| `src/body/mod.rs`, `src/character.rs` | the frames of a mode; the hold times of the `.ini` |
| `src/face/mod.rs`, `src/face/timeline.rs`, `src/face/lips.rs` | the face to neutral, the lips closed or mixed |
| `src/service.rs`, `src/bin/greta-core.rs`, `src/lib.rs` | modes and cancels from the bus |
| `scripts/capture_stage4.py`, `scripts/check_stage4.py`, `tests/live_compositions.rs` (new), `tests/live.rs` | live acceptance |
| `clients/python/greta_client/client.py`, its README and tests | `dead` ends a request |

---

### Task 1: Fixtures of the modes

**Files:**
- Modify: `tests/fixtures/body/{BodyProbe.java,record.py,README.md}`,
  `tests/fixtures/face/{FaceProbe.java,record.py,README.md}`, `tests/common/{body,face}.rs`; tests
  `tests/body_fixtures.rs`, `tests/face_fixtures.rs`
- Create: `tests/fixtures/body/{rest,append,replace,halt,overlap}.{kf,bap}`,
  `tests/fixtures/face/modes.{keys,fap}`, and `.bml` for requests that are not in `../java/`

**Interfaces:**
- The probes read `reaction_type` next to `composition` on the BML's root. A request without a BML file (`-`) is the
  rest pose, made as `CancelableFMLReceiver.java:161-170` does, in the mode the list gives. Neither probe removes
  anything first: that is bug 2, which the port does not have.
- Body sessions, all 13 ms into a frame, one JVM each (OVERLAP changes the hold time for good, bug 6):

| Session | Requests |
|---|---|
| `rest` | the rest pose alone, `blend`; 04, the rest pose 1 s later, `replace` |
| `append` | 04; 05 1 s later, `append`; 03 0.2 s after that, `append` |
| `replace` | 04; 05 1 s later, `replace`; once over, 07; 04 1.2 s later, `replace`; once over, 05; `iconic=TouchHands` (ready 0.05 s, relax 0.3 s) 1 s later, `replace` |
| `halt` | 04; 05 1 s later, HALT; once over, 05; `iconic=TouchHands` 1 s later, HALT; once over, 07; 04 1.2 s later, HALT |
| `overlap` | the first two pairs of `halt`, with OVERLAP |

- Face session `modes`, recorded as `stream` is: 14; 02 2 s later, `replace` (a shorter one over a longer one); once
  over, 08; 15 1 s later, `replace` (a face over a face); once over, 07; 03 1 s later, `append`. Every replacing request
  speaks at once, so bug 1 does not show.
- The mode is a fourth field of the `request` line (`replace`, `append`, `halt`, `overlap`), left out for `blend`, so
  the files of the other sessions do not change. Readers: `pub mode: String` on both `Request`s, `blend` when left out;
  `common::face::stream(name: &str)` takes the session's name.

- [x] **Step 1:** Extend the probes and both `record.py`; record the new sessions twice, expected: identical files.
  Record the old sessions once, expected: `git diff` shows nothing.
- [x] **Step 2:** Tests: `the_rest_pose_is_the_one_seen_on_the_bus` (channels 32 to 180, 69 of them, 38 at 0, 46 at
  66000, 47 at -84799, as in the capture of 2026-12-22; it lasts 0.80 s ± 0.01); `a_halt_lasts_seventy_frames_at_least`
  (25 + 10 + 25 + 10 after the first number); `modes_are_complete` (every request has frames). They fail until the
  readers take the fourth field.
- [x] **Step 3:** Write the sessions, their number of frames and the rest pose's keyframes into the READMEs, and the
  keyframes into the contract in place of its first "unverified" point.
- [x] **Step 4:** Commit `test(greta-core): cancel and composition fixtures recorded from Java`, push.

### Task 2: The mode of a request

**Files:** Create `src/mode.rs`; modify `src/fml.rs`, `src/realizer.rs`, `src/callbacks.rs`, `src/lib.rs`,
`tests/common/{body,face}.rs`; tests `tests/fml.rs`, `tests/realizer.rs`, `tests/callbacks.rs`.

**Interfaces:**
- Produces: `pub enum Reaction { None, Halt, Overlap }`; `pub enum Mode { Blend, Append, Replace(Reaction) }`, both
  `Copy`, `Mode::default()` is `Blend`; `Mode::read(composition: Option<&str>, reaction: Option<&str>) -> Mode`
  (`replace`, `append` in the exact case, `HALT`, `OVERLAP` in any; `REPLAN` is `Reaction::None`);
  `fml::Root { id, mode: Mode, ignored }`; `Realizer::compose(&mut self, signals: &[Signal], mode: Mode, neck_yaw: f64,
  now: f64) -> Result<Realized, String>`, of which `realize` is the `Blend` case, signature unchanged; `Realized::mode:
  Mode` and `Realized::now: f64`; `Callbacks::stop_all(&mut self, now: f64) -> Vec<Feedback>`; `Request::mode` of the
  fixture readers becomes a `Mode`.

- [x] **Step 1:** Tests. `tests/fml.rs`: `the_root_gives_the_mode` (`replace`; `REPLACE` is `Blend`; `append` with
  `reaction_type="HALT"` is `Append`; `replace` with `halt`, `Overlap`, `REPLAN`, `x`); the two assertions that a
  composition is ignored now say it is not; `reaction_duration` and `social_attitude` still are.
  `tests/realizer.rs`: `append_starts_when_the_last_one_ends` (4 s from 10.0, appended at 11.0: start 14.0; at 20.0:
  start 20.0); `replace_starts_now_and_forgets_the_last_end` (8 s from 10.0, a 2 s `replace` at 11.0: end 13.0; the
  next `append` starts at 13.0); `blend_keeps_the_later_end`; `a_request_without_keyframes_keeps_the_last_end`;
  `starts_are_javas` (the requests of the sessions `append`, `replace`, `halt` and `overlap`).
  `tests/callbacks.rs`: `stopping_all_tells_the_waiting_first` (two pending, two started: `dead`, `dead`, `stopped`,
  `stopped`, in the order registered; then nothing is due, no `end` comes); `silent_ids_stop_silently` (`rest1`).
  They fail: no type.
- [x] **Step 2:** Implement (`Realizer.java:184-218`, `CallbackSender.java:189-197`).
- [x] **Step 3:** Tests pass; commit `feat(greta-core): start and feedback by composition mode`, push.

### Task 3: The rest pose of a cancel

**Files:** Modify `src/gesture.rs`, `src/realizer.rs`; tests `tests/keyframes.rs`, `tests/realizer.rs`.

**Interfaces:**
- Consumes: `Mode`, `Realizer::compose`.
- Produces: `Realizer::rest(&mut self, now: f64) -> Realized`: the keyframes of `rest=along` from `now`, in
  `Mode::Replace(Reaction::None)`, `last_keyframe` its end; without that gesture in the gestuary, no keyframes.

- [x] **Step 1:** Tests: `rest_keyframes_match_java` (session `rest`: names, times, hands, wrists, objects);
  `rest_lasts_what_java_says` (its end, and an `append` after it starts there);
  `a_rest_gesture_in_a_request_is_still_refused`; `the_next_torso_starts_upright_after_a_rest` (03's torso, `rest`,
  then a torso: its first keyframe is that of a new realizer, decision 3; a `replace` with a torso of its own starts
  from the old one, as in Java). They fail: no function.
- [x] **Step 2:** Implement: the schedule of a gesture given only its start (`GestureSignal.java:364-371`, `:559-565`:
  preparation, stroke, no hold, retraction), poses as `GestureKeyframeGenerator.java:177-181` propagates them.
- [x] **Step 3:** Tests pass; commit `feat(greta-core): the rest pose of a cancel`, push.

### Task 4: The body in every mode

**Files:** Create `src/body/compose.rs`; modify `src/body/mod.rs`, `src/character.rs`, `src/service.rs` (the
constructor); tests `tests/body.rs`, `tests/character.rs` (new).

**Interfaces:**
- Consumes: `Realized::mode`.
- Produces: `pub struct Holds { pub hold: i32, pub retract: i32 }` (frames, `(int)(s · 25)`), `Character::holds` from
  `INTERRUPTION_GESTURE_HOLD_DUR` and `INTERRUPTION_GESTURE_RETRACT_DUR`, 0 when neither the character nor the default
  gives them; `Body::new(converter: Converter, holds: Holds) -> Body`; `Body::perform` and `Body::due` keep their
  signatures. In `compose.rs`: `pub const FADE: i32 = 10`; `pub fn interrupted(frames: Vec<ParamFrame>, pose:
  &ParamFrame, reaction: Reaction, holds: Holds) -> Vec<ParamFrame>`, Java's rule alone (`B:242-422`), for the live
  test too.
- `Body` keeps the last value of every channel instead of the neck's 21; `neck_yaw` reads it there.

- [x] **Step 1:** Move the neck's memory to all channels, no behaviour changed; tests pass; commit
  `refactor(greta-core): the body keeps the last value of every channel`.
- [x] **Step 2:** Tests against Java, in `tests/body.rs`: `append_matches_java`, `halt_matches_java`,
  `overlap_matches_java` (sessions of those names, every frame; except, with HALT and OVERLAP, channels Java leaves at
  a tenth, which must be 0, and those of decision 4); `replace_matches_java` (sessions `replace` and `rest`, frame 2 on:
  equal wherever Java sets the channel in the old frame and the new one, and everywhere after the 10th).
- [x] **Step 3:** Tests of what the port fixes: `a_fade_is_ten_equal_steps` (04 cancelled at 1 s: channel 38 from
  -155962 to 0, each frame 15596 ± 1 further, the first one included);
  `a_turned_head_comes_back` (07 cancelled at 1.2 s: all 21 neck channels exactly 0 in the 10th frame, `neck_yaw` 0);
  `a_short_request_fades_for_ten_frames` (a `replace` of 2 frames over 04: 10 frames, the arms at 0 in the last);
  `a_fade_starts_from_the_fade_before` (cancelled twice, 0.1 s apart: no channel moves by more between two frames
  than in a single fade, ± 1); `arms_at_rest_stay` (04 over, then a `replace` of speech alone: no arm channel is sent);
  `halt_over_nothing_is_a_replace`; `halt_holds_after_an_overlap` (25 held frames).
  `tests/character.rs`: `holds_come_from_the_ini` (Camille 25 and 25, Alice 0 and 0).
- [x] **Step 4:** They fail: every mode blends. Implement: `replace` takes away what waits from the first new number on
  and puts the faded frames there, at least 10; HALT and OVERLAP leave the first new frame out, as Java does, and are a
  plain `replace` without a stored frame for the second or with fewer than 2 frames. The one frame whose head and torso
  Java empties by accident (`B:338-346`) is empty there too: a channel that is not set keeps its value.
- [x] **Step 5:** Tests pass; commit `feat(greta-core): replace, append, HALT and OVERLAP of the body`, push.

### Task 5: The face and the lips in every mode

**Files:** Modify `src/face/{mod,timeline,lips}.rs`; tests `tests/face.rs`, `tests/face_timeline.rs`.

**Interfaces:**
- Consumes: `Realized::mode`, `Realized::now`.
- Produces: `Timeline::replace(&mut self, now: i32, keys: Vec<(i32, ActionUnits)>, request: &str)`
  (`FaceKeyframePerformer.java:197-216`: what it holds for `now + 5` goes to neutral at `now + 10`, then the new keys
  are blended in; decision 7 for the request). `Face::perform` keeps its signature.
- The lips of a `replace`: the first sentence, if it begins no later than the next frame to hand over, is mixed into the
  old lips, frame i of its first `min(10, n)` being i/10 new (`L:404-455`); otherwise the old ones close first (decision
  5). In both cases no other lips of an older request stay.

- [x] **Step 1:** Tests: `modes_match_java` (session `modes`: numbers, channels, values, and the id wherever Java's is a
  request's); `a_cancel_brings_the_face_to_neutral` (08 cancelled at 1 s: from the 10th frame on every channel is 0,
  for 1 s; those that the lips do not touch reach 0 at the 6th frame without turning back, and not before the 5th);
  `a_cancel_closes_the_mouth` (11 cancelled at 2 s: lips at 0 at most 7 frames later, FAP 1 included, and still at 0
  when its sentence would have ended); `a_request_cancelled_before_its_start_never_shows` (04, 06 appended, cancelled:
  no frame with 06's id); `a_laugh_that_replaces_closes_the_mouth`; `a_later_sentence_does_not_bring_the_old_lips_back`
  (a `replace` that speaks 1 s after its start: 0 in between); `a_second_cancel_changes_nothing_at_rest`;
  `a_cancel_before_any_face_sends_nothing` (`next_due` stays `None`). They fail: every mode blends.
- [x] **Step 2:** Implement.
- [x] **Step 3:** Tests pass, `the_stream_is_javas` unchanged; commit
  `feat(greta-core): face and lips stop with their request`, push.

### Task 6: Cancels and modes on the bus

**Files:** Modify `src/service.rs`, `src/lib.rs`, `src/bin/greta-core.rs` (doc comments); tests `tests/service.rs`,
`tests/live.rs`.

**Interfaces:**
- Consumes: all of the above.
- `Service::handle` on `BusMessage::Cancel`: an id among the last 200 played, over or not, plays `Realizer::rest` as
  `cancel-<id>`; another one gives a log line. The id is remembered once its request was accepted. Cancels of `cancel-…`
  ids are unknown, as in Java.
- Order of what is published for a `replace` and a cancel: its audio, `dead` and `stopped` of the others, then its own
  `start` if it is already past (`R/Realizer.java:230-241`).

- [ ] **Step 1:** Tests: `a_cancel_stops_everything` (11, 06 blended over it, cancel of 11: `stopped` twice, `start` and
  `end` of `cancel-r1` 0.80 s apart, no other `end`, no body frame of either after the first of `cancel-r1`);
  `a_cancel_empties_the_queue` (04, two appended, cancel of the second: `dead`, `dead`, `stopped`; no frame of theirs
  after; the next `blend` starts at once, the next `append` when the rest pose ends);
  `a_finished_request_can_be_cancelled` (what plays then is stopped); `an_unknown_cancel_changes_nothing`;
  `the_201st_request_forgets_the_first`; `a_replace_stops_the_others_then_starts`;
  `an_appended_request_sends_its_audio_at_once` (`start at` in the future, equal to its `start`);
  `a_refused_replace_stops_nothing` (a gaze with a target, bad XML: what plays gets its `end`);
  `a_replace_over_nothing_tells_nobody`; `halt_over_nothing_plays` (bug 5: audio, `start`, `end`).
  `cancel_is_ignored_in_stage_1` goes. They fail: cancels are ignored.
- [ ] **Step 2:** Implement; the log line about ignored attributes no longer names a stage.
- [ ] **Step 3:** `tests/live.rs` (ignored): `a_cancel_right_after_its_request_finds_it` (02 and its cancel sent
  together, 50 times, 0.9 s apart: every one is reported `stopped` or `dead`, none `end`). Run it next to a Greta with
  replayed TTS. If one is lost, the broker does not keep the order between the two topics: stop, write it into the
  contract (bug 7) and ask the maintainer before adding a memory of early cancels.
- [ ] **Step 4:** Tests pass; commit `feat(greta-core): cancel, replace and append on the bus`, push.

### Task 7: `dead` in the Python client

**Files:** Modify `clients/python/greta_client/client.py`, `clients/python/README.md`; test
`clients/python/tests/test_client.py`.

- [ ] **Step 1:** Tests: `test_dead_ends_the_wait` (`speak`, `stop`, `dead` from Greta: `wait(rid, 1)` returns an event
  of type `dead`); `test_dead_before_the_start_fires_no_callback` (`on_speech_end` is for started requests only). The
  first fails with a timeout.
- [ ] **Step 2:** Implement in `_handle_feedback`; the docstring of `wait` and the README's table name the three types.
- [ ] **Step 3:** Tests pass; commit `fix(client): a dead request ends the wait`, push.

### Task 8: Acceptance next to Java

**Files:** Create `scripts/capture_stage4.py`, `scripts/check_stage4.py`, `tests/live_compositions.rs`,
`tests/test_check_stage4.py` (repo root; added to `testpaths` of `pyproject.toml`),
`docs/rust-port/data/stage4-2026-*.tsv`; modify the contracts, `plan.md` §10, `docs/rust-port/data/README.md`.

**Interfaces:**
- `capture_stage4.py --passes N --out DIR` plays the scenarios of `data/stage4-java-2026-12-22.tsv` to both cores at
  once, all but `an id with stop`, which the Rust core refuses. `DIR/<pass>/<scenario>/`: `events.tsv` for each core
  (the columns of the data file, with the audio's SHA-256), `frames.npz` (number, arrival, request, mask and values of
  every body and face frame of each core), and per request `java-<id>.txt`, `rust-<id>.txt` (body messages) for
  `live_compositions.rs`.
- `check_stage4.py DIR`: rules 1, 2, 3 and 5 and the elbow of rule 4; one line per scenario, exit status 1 on a problem.

**Acceptance** (contract, "Acceptance of stage 4"), 3 passes, replayed TTS:
1. **Feedback**: the same kinds for the same ids in the same order. Exceptions, by scenario name in the script: HALT
   over nothing (Java loses it); the cancels Java loses (`cancel B, queued behind A`, `request and cancel sent
   together`, and any of `cancel 2 to 16 ms after the request` that ends in Java); `cancel A while B is planned`
   (decision 8). For each the script has the feedback that the Rust core must give instead.
2. **Times**: `stopped`, `dead` and `start` of `cancel-<id>` within 40 ms of the message; its `end` 0.80 s later, an
   appended `start` at the end of the one before, both ± 40 ms.
3. **Audio**: the same bytes, `start at` within 40 ms of the core's own `start`.
4. **Body** (`tests/live_compositions.rs`): for some draw of the planner, `append`, HALT, OVERLAP and everything after
   the 10th frame of a `replace` are Java's rule on the request's own frames, ± 1, for both cores, bugs 3 and 4 aside;
   the Rust core's are also exactly what `Body` gives. The pose that HALT holds is that of the draw found for the
   request it interrupts; from its first OVERLAP on, Java's HALT holds for 0 frames (bug 6), the Rust core's for 25. The
   elbow of 04 and 11, cancelled while held, goes back in ten equal steps, ± 1.
5. **Face and lips**: from 10 frames after a cancel until another request moves it, every channel of the Rust core is 0.
6. **Nothing broken**: the captures and checks of stages 1 to 3 (5 passes) give 0 problems, and the 59 tests of the
   reference layer pass with the core running.

- [ ] **Step 1:** Tests of `check_stage4.py` on small made-up captures: `accepts_the_same_feedback`,
  `reports_a_missing_stopped`, `reports_another_order`, `reports_a_late_stop`, `reports_other_audio`,
  `reports_lips_after_a_cancel`, `reports_an_elbow_that_jumps`, `takes_only_the_listed_exceptions`. They fail, then
  pass.
- [ ] **Step 2:** Show that the check can fail: a build that keeps the old lips, and one whose fade has 9 steps, both
  give problems (not committed).
- [ ] **Step 3:** Run it: Greta with replayed TTS and `greta-core`, 3 passes, then stages 1 to 3, then the reference
  layer; stop both.
- [ ] **Step 4:** Record the result, with what was **not** verified (Windows and Linux live, a real synthesizer, how it
  looks in a viewer), in the contracts and `plan.md`; commit the data and docs, push, follow the CI run.

## Not in this stage

Fixing Java's bugs; cancelling one request and not the others; rest gestures in FML and ids with `stop` or `renew`; a
cancel during a slow synthesis, which needs the synthesizer on a thread of its own (with step 4 of the port); the Python
client passing on the frames of `cancel-<id>`, which it drops today for both cores; switching any config to the Rust
core (step 8).
