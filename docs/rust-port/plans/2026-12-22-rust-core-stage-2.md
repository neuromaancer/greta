# Rust core, stage 2 (body: BAP frames) Implementation Plan

> **For agentic workers:** Implement this plan task by task with the `test-driven-development` skill, and use `verification-before-completion` before marking a task done. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `greta-core` publishes on `/topic/greta.shadow.BAP` the body frames that Java's Realizer and Animation
Keyframe Performer produce for the same request: same frame numbers, same masks, values within ±1 unit (1e-5 rad).

**Architecture:** Two halves, as in Java. The realizer (`realizer.rs`) gives its head, torso and gesture keyframes their
values, not only their times. A new module `body/` turns keyframes into joint rotations (arm IK, hand shapes, spine),
interpolates them into frames, keeps the frames by number and gives them out when they are due; `Service` sends them.
Everything is checked against files recorded from Greta's own compiled classes, with no Greta running; the live
comparison on the bus comes last.

**Tech Stack:** Rust 2024 workspace in `rust/`, no new dependency. A Java 8 probe and Python scripts for recording and
checking.

**Spec:** `docs/rust-port/contracts/behavior-realizer-body.md`, `animation-keyframe-performer.md`,
`mpeg4-animatable-bap.md` (reviewed 2026-12-22, with the decisions; this plan approved the same day), `activemq-bap-sender.md` (wire format),
`behavior-realizer-timing.md` (stage 1). The contracts cite the Java lines; read those lines before porting a part.

## Global Constraints

- Branch `rust-port` only. Commit as `git -c core.hooksPath=tools/git-hooks commit`, Conventional Commits, no AI
  attribution. **Push `rust-port` at the end of each task** (maintainer, 2026-12-22); let a CI run that matters finish
  first, since a push cancels it.
- Before each commit: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` (in `rust/`),
  `uv run pytest` (repo root).
- A commit never mixes moving code with changing behaviour.
- Exactness: frame numbers and masks equal, values within ±1 unit, keyframe times and values within 1e-9.
- Java's known bugs are reproduced (both contracts, "Known bugs"), the half-frame bug included. **One exception
  (maintainer, 2026-12-22)**: an unknown torso is left out with a log line, instead of stopping the core for good.
- Refused with an error that names the signal, as in stage 1: gazes with a target, pointing, coarticulated and `rest`
  gestures, trajectories, touch positions, shoulders. `replace`, `append`, interruption, cancel: stage 4.
- Arithmetic as Java does it: `f32` where Java has `float` (constants `0.3f`, `0.1f`, `0.01f`, `0.2f`, `0.25f`,
  `0.001f`, `0.0362f`; hand shapes; library quaternions), the same order of operations, `as i32` for `(int)`.
- `tests/golden/`, `tests/tts/`, `tests/fml/`, `tests/tolerances.toml` and `tests/reference.py` are not touched.
- Fixtures come from committed scripts, never edited by hand. JDK 8 (`JAVA_HOME`), `uv` for Python.
- Only one Greta at a time (port 61613); stop only what you started, by its PID.
- A contradiction with a contract is written into the contract in the same commit.

## Review Focus

1. **Shapes that the 16 FML never play.** They use a handful of the 225 gesture, 47 head and 47 torso shapes that
   `lexicon_Camille.xml` names, and three of the five ease functions. Any other FML must move as in Java. Test in Tasks
   4, 5 and 7: the `sweep` session (`sweep_*`).
2. **Two gestures in one request, 0.5 s apart or more.** They share the rest pose's `Hand` objects, which TCB then
   writes to in the middle of the sequence, so the first and last keyframes move too. No test FML has two gestures.
   Test in Task 7 (`two_gestures_share_the_rest_pose`).
3. **A request arriving while another plays**: its frames replace those of the same number, the first one's later
   frames go on, and a gaze planned during a rightward head loses its latency for the rest of the session. Test in
   Task 8 (`overlap_*`).
4. **A shape that no library has, or a target the arm cannot reach.** 18 torso, 5 head and 35 gesture shapes of the
   lexicon are in no library. Java rests the head and leaves the gesture out; an unknown torso makes it fail that request
   **and every later one** (`behavior-realizer-body.md`, known bug 8). The core plays the request without the torso
   (decision below) and never panics. Test in Task 4 (`unknown_head_rests`, `unknown_torso_is_left_out`) and Task 6
   (`unknown_hand_shape_leaves_the_fingers_out`, `ik_matches_java`, whose targets include the shoulder itself and a point
   10 m away).
5. **The core wakes late** (busy planning, slow broker): every frame due leaves, in order, none twice. Test in Task 8
   (`late_frames_leave_in_order`).

## File Structure

| File (`rust/crates/greta-core/`) | Responsibility |
|---|---|
| `tests/fixtures/body/BodyProbe.java`, `record.py`, `README.md` | record what Java computes |
| `src/math.rs` (new) | `Vec3`, `Quat`: the methods of `Vec3d` and `Quaternion` that the body path uses |
| `src/spine.rs` (new) | head and torso libraries, phases (`SpineSignal`), their keyframes |
| `src/gesture.rs` | adds openness, the schedule with its poses, the gesture keyframes |
| `src/realizer.rs` | order of the generators, gaze, `Realized.keyframes` |
| `src/body/mod.rs` (new) | `Body`: frames by number, due frames, current neck pose |
| `src/body/joints.rs` (new) | the 89 joints and their BAP channels |
| `src/body/data.rs` (new) | skeleton, hand shapes, intervals, read from `bin/` |
| `src/body/ik.rs` (new) | the arm's mass-spring IK |
| `src/body/pose.rs` (new) | a keyframe → joint rotations (`SymbolicConverter`) |
| `src/body/frames.rs` (new) | TCB, propagation, interpolation, numbering |
| `src/service.rs`, `greta-bus/src/messages.rs` | sending the frames |
| `scripts/capture_stage2.py`, `scripts/check_stage2.py` (new) | live acceptance |

---

### Task 1: Body fixtures

**Files:**
- Create: `tests/fixtures/body/{BodyProbe.java,record.py,README.md}`, `tests/fixtures/body/<session>.{kf,bap}` and, for
  the sessions whose BML is not in `../java/`, `<session>.bml`; `tests/fixtures/body/{math,ik}.tsv`;
  `tests/common/body.rs` (reader)

**Interfaces:**
- Produces one file of each kind per session; `tests/fixtures/body/README.md` has the formats as recorded, in short:
  each request begins with a line `request <name> <clock> <start>` (seconds; the clock is what `realize` takes as `now`);
  a request that makes Java throw has the line `throws <exception>` instead of data. Frames go to the request whose id they
  carry; frame numbers are Java's absolute ones, keyframe offsets are relative to the request's start.
  - `.bap`: `frames <count> every <k>`, `channels <c1> <c2> …` each time the set of channels changes, and one line per
    frame, `<number> <v1> <v2> …`. Slot 0 is left out;
  - `.kf`, tab-separated, numbers as `Double.toString`: `extent <first> <last>` (keyframes of any modality);
    `head <offset> <id> <sagittal> <vertical> <lateral> <pwr>` (an angle is `<value>:<direction or ->`); `torso` the same
    plus `<joint>=<x>,<y>,<z>,<w>;…`; `hand <offset> <id> <left|right> <shape> <x> <y> <z> <qx>,<qy>,<qz>,<qw>
    <global|local> <openness> <fld> <pwr> <stroke_end|useless> <object>`, where `<object>` numbers the distinct Java `Hand`
    objects of the request. `gazegenerator_<n>` is written `gazegenerator`, `restgenerator_<n>` `restgenerator`.
- Sessions, each one JVM and one Character Manager, requests in file order:

| Session | Content | Start |
|---|---|---|
| `pass1`, `pass2`, `pass3` | the 48 recorded BML of `../java/` | 13 ms into a frame |
| `half` | pass 2 again | 20 ms into a frame (known bug 1) |
| `sweep` | every gesture, head and torso shape that `lexicon_Camille.xml` names (`signal` and `alternative`) and a library has, the `rest` gestures aside (refused), one of each kind per request (173 requests: 173 gestures, 38 heads, 29 torsos); SPC, TMP, FLD and PWR go through fixed lists that reach the five ease functions. `.kf` in full, `.bap` every 5th frame | 13 ms |
| `unknown-head` | hand-made: 03 pass 2 with a head that no library has | 13 ms |
| `unknown-torso` | hand-made: 03 pass 2 with the torso `anger`, then 04 | 13 ms |
| `two-gestures` | hand-made: the gestures of 04 and 05 in one request, 0.65 s apart | 13 ms |
| `overlap-gestures` | 04, then 05 after 1 s | 13 ms |
| `overlap-gaze` | 07 pass 2, then itself after 3.4 s (during its `DOWN_RIGHT`), then 15 | 13 ms |

- `math.tsv`: inputs and results of the `Quaternion` methods of Task 2 for 50 seeded random inputs and the edge cases
  (identity, opposite, half turns, gimbal ±90°). `ik.tsv`: the skeleton's joints; for each side, 40 targets, openness → shoulder
  and elbow quaternions and the loop count.
- Reader: `pub fn session(name: &str) -> Vec<Request>`; `pub struct Request { pub name: String, pub clock: f64,
  pub start: f64, pub signals: Vec<Signal>, pub throws: bool, pub extent: Option<(f64, f64)>, pub keyframes: Vec<String>,
  pub frame_count: usize, pub every: usize, pub frames: Vec<ParamFrame> }`. `signals` are built from the **BML's rounded
  times and expressivity**, as the probe's are, not by the planner.

- [x] **Step 1:** Commit the probe from its scratch version with the formats and sessions above, and `record.py`
  modelled on `tests/fixtures/realizer/record.py`.
- [x] **Step 2:** Run `JAVA_HOME=<JDK 8> uv run python tests/fixtures/body/record.py` twice; expected: identical files.
  Expected too, and written in the README: 48 + 16 requests with the frame counts of the contract; `overlap-gaze` shows
  the second gaze's head starting at + 0, not + 0.05 (observed, and the third's too: contract, known bug 4); both
  requests of `unknown-torso` have `throws` (observed on 2026-12-22).
- [x] **Step 3:** `record.py --check-golden`: pass 2 against `tests/golden/`, values and masks, for the eight FML of the
  contract's "Evidence" (02, 03, 04, 05, 07, 09, 11, 13); expected: all equal, slot 0 aside. Observed: equal; the goldens
  of 03 and 04 repeat their last frame once more (performer contract, known bug 1).
- [x] **Step 4:** The reader, with the tests `body_fixtures_are_complete` (every recorded request of `../java/` has its
  files; every frame has as many values as channels) and `signals_have_the_extent_of_java` (stage 1's timing of the signals
  read gives Java's first and last keyframe).
- [x] **Step 5:** Commit `test(greta-core): body fixtures recorded from Java` (an estimated 3 MB of text), push.

### Task 2: Quaternions and vectors

**Files:** Create `src/math.rs`; test `tests/math.rs`.

**Interfaces:**
- Produces: `pub struct Vec3 { pub x: f64, pub y: f64, pub z: f64 }` (`Add`, `Sub`, `Mul<f64>`, `length`, `dot`,
  `cross`, `normalized`); `pub struct Quat { pub x: f64, pub y: f64, pub z: f64, pub w: f64 }` with `IDENTITY`,
  `from_axis_angle(axis: Vec3, angle: f64)`, `from_euler_xyz(degrees: [f32; 3])`,
  `from_bases(rotated: [Vec3; 3], original: [Vec3; 3])`, `Mul`, `inverse(self)`,
  `slerp(self, to: Quat, t: f64, allow_flip: bool)`, `euler_xyz(self) -> Vec3`. All `Copy`.

- [x] **Step 1:** Test `quaternions_match_java`: every line of `math.tsv` within 1e-12, and equal for the methods without
  trigonometry (`from_bases`, `inverse`, `mul`). Fails: no module.
- [x] **Step 2:** Implement from `Quaternion.java` (`slerp` `:549-572`, linear when `1 − |cos| < 0.01`; `euler_xyz`
  `:674-702`, gimbal case included; `from_bases`: `fromRotatedBasis` `:1286-1293`).
- [x] **Step 3:** Test passes (worst gap 4.4e-16); commit `feat(greta-core): quaternions of the body path`, push.

### Task 3: Joints and data files

**Files:** Create `src/body/{mod,joints,data}.rs`; modify `src/character.rs`, `src/lib.rs`; test `tests/body_data.rs`.

**Interfaces:**
- Produces: `pub type JointId = usize`; `pub fn joint(name: &str) -> Option<JointId>`;
  `pub fn channels(joint: JointId) -> [usize; 3]` (BAP slot of X, Y, Z; 0 = none);
  `pub struct BodyData { pub skeleton: Skeleton, pub hand_shapes: HandShapes, pub head: Intervals, pub torso: Intervals }`
  (`Clone`), a new field `Character::body`;
  `Skeleton::position(&self, joint: &str) -> Option<Vec3>` (global, rest pose);
  `HandShapes::get(&self, name: &str, left: bool) -> Option<&[(JointId, Quat)]>`;
  `pub struct Intervals { pub forward: f64, pub backward: f64, pub turn_left: f64, pub turn_right: f64, pub roll_left:
  f64, pub roll_right: f64 }`, degrees. (Planned as three values in radians: Java keeps one per direction, and turns
  degrees into radians in two ways, `Math.toRadians` and `· PI / 180 · 0.45`, so the conversion stays with its users.)

- [x] **Step 1:** Tests: `joints_are_javas` (89 joints; `vc1` → X 53, Y 52, Z 51, the order of `BAPType.java`;
  `l_index0` → only Z); `camille_intervals` (head 50/90/60°, torso 45/45/45°); `left_shapes_mirror_the_right` (Y and Z
  negated, `r_` → `l_`); `shapes_of_camille_come_first` (`HandShapeLibrary.java:63-102`);
  `missing_file_is_an_error` (the path is in the message).
  Done against `data.tsv`, recorded from Java's own classes, as `joints_are_javas`, `skeleton_matches_java`,
  `intervals_match_java`, `hand_shapes_match_java`, `each_direction_has_its_own_interval`, `missing_file_is_an_error`,
  `incomplete_file_is_an_error`.
- [x] **Step 2:** Implement; `Character::load` reads `IK_SKELETON`, `HANDSHAPE_REPOSITORY`, `HEAD_INTERVALS`,
  `TORSO_INTERVALS` like its other keys.
- [x] **Step 3:** Tests pass; commit `feat(greta-core): skeleton, hand shapes and intervals`, push.

### Task 4: Head and torso keyframes

**Files:** Create `src/spine.rs`; modify `src/realizer.rs`, `src/character.rs`; test `tests/keyframes.rs`.

**Interfaces:**
- Consumes: Task 1's reader, `Quat`.
- Produces: `pub enum Direction { Forward, Backward, Leftward, Rightward }`;
  `pub struct Angle { pub direction: Option<Direction>, pub value: f64 }`;
  `pub struct HeadPose { pub sagittal: Angle, pub vertical: Angle, pub lateral: Angle, pub pwr: f64 }`;
  `pub struct TorsoPose { pub sagittal: Angle, pub vertical: Angle, pub lateral: Angle, pub rotations: Vec<(JointId,
  Quat)>, pub pwr: f64 }`; `Keyframe` gets `pub part: Part`, `pub enum Part { None, Head(HeadPose), Torso(TorsoPose),
  Hand(HandPose) }` (`HandPose`: Task 5);
  `pub struct Libraries { pub gestuary: Gestuary, pub heads: SpineLibrary, pub torsos: SpineLibrary, pub head_turns:
  Intervals }` (`Default`, `Clone`); `Realizer::new(now: f64, libraries: Libraries)`; `Character::libraries` replaces
  `Character::gestuary`; `Realized::keyframes`, in time order (the function `keyframes` is private now).
- `Realizer` keeps the torso's default position across requests. The head's is always at rest, since every head ends
  there (a gaze that is a shift, which the planner never makes, would change it): not kept.

- [x] **Step 1:** Refactor commit, no behaviour change: `Libraries`; the generators run in Java's order (gesture, speech,
  head, laugh, torso, then eyes and face). Existing tests pass unchanged except the constructor's argument.
- [x] **Step 2:** Tests, on whole sessions so that the default positions carry over: `head_keyframes_match_java` and
  `torso_keyframes_match_java` (`pass1`–`pass3`: order, id, offset, values, PWR; the FML with a gaze, 07 and 15, wait
  for Task 5); `sweep_heads_and_torsos`; `limit_jumps_above_one` (1.0 → 1.0, 1.01 → 1.101);
  `unknown_head_rests` (a reference and a lexeme in no library: two keyframes, at its start and end, with the default
  position); `unknown_torso_is_left_out` (no torso keyframe, the others as without it, and 04 after it as in
  `pass2`). They fail: no values.
- [x] **Step 3:** Implement `SignalFiller`'s head and torso, `SpineSignal.schedulePhases` with the `float` casts of
  `timeBeetween`, then the two generators (`addMovement`, `limit`; the copies lose their PWR).
- Added while doing it: a recorded session `spines` (10 requests) for what the recorded requests do not have: heads that
  overlap, repeat, share their end or last no time, and torsos with angles. The tests are one per session
  (`recorded_…`, `…_of_the_lexicon_…`, `overlapping_heads_and_turned_torsos_match_java`), heads and torsos together, so
  that their order counts too. A torso with a `<Collapse>` is refused: no lexicon names one.
- [x] **Step 4:** Tests pass; commit `feat(greta-core): values of the head and torso keyframes`, push.

### Task 5: Gaze and gesture keyframes

**Files:** Modify `src/gesture.rs`, `src/realizer.rs`; test `tests/keyframes.rs`.

**Interfaces:**
- Produces: `Hand` gets `pub openness: f64` (attribute `openness` of `<hand>`, 0 without it) and `pub global: bool`
  (attribute `global` of the wrist's orientation; three gestures of the lexicon have it, `sweep-016` to `sweep-018`);
  `pub struct HandPose { pub left: bool, pub shape: String, pub position: Vec3, pub wrist: Quat, pub global: bool,
  pub openness: f64, pub object: usize, pub stroke_end: bool, pub fld: f64, pub pwr: f64 }`, completed from the rest pose
  (keyframes with the same `object` share one Java `Hand`: a position written to one is written to all);
  `pub fn schedule(signal: &Signal, gestuary: &Gestuary) -> Result<Option<Scheduled>, String>` replaces `span`;
  `pub struct Scheduled { pub start: f64, pub ready: f64, pub stroke_start: f64, pub stroke_end: f64, pub relax: f64,
  pub end: f64, pub poses: Vec<(f64, Pose)> }` (relative time, pose);
  `Realizer::realize(&mut self, signals: &[Signal], neck_yaw: f64, now: f64)`; `Realized.keyframes` stay in seconds from
  `absolute_start`.

- [x] **Step 1:** Refactor commit: `span` → `schedule`, same times; existing tests pass.
- [x] **Step 2:** Tests: `every_body_keyframe_matches_java` (`pass1`–`pass3`, all FML; the `object` numbers up to
  renaming); `sweep_gestures`; `both_arms_are_posed` (05 moves the right arm, its left keyframes hold the rest
  pose); `gaze_loses_its_latency_when_the_neck_is_right` (neck yaw −0.02 → the head starts at the gaze's start, and
  still does for the next gaze with yaw 0; `GazeKeyframeGenerator.java:340-342`). They fail: no values.
- [x] **Step 3:** Implement: the gaze's values and its `head_latency`; rest poses (`rest=along` read again per request),
  propagation, the five keyframe kinds with halved FLD and PWR, dropped `-start` when ready ≤ start.
- Added while doing it: two recorded sessions, `squeezed` (7 requests: up to 11 poses in less time than they need, a
  gesture ready at 0) and `gazes` (6: too short, two in a request, with a nod before or after), found missing by breaking
  the code on purpose. The tests are one per session (`recorded_keyframes_match_java`, `keyframes_of_the_lexicon_…`,
  `two_gestures_…`, `squeezed_gestures_…`, `unusual_gazes_match_java`), every hand, head and torso together. A `-ready` or
  `-relax` keyframe at the time of a `-stroke` of the same hand is not compared: whether Java makes it hangs on the last
  bit of a sum, and its performer drops the second of two keyframes at the same time.
- [x] **Step 4:** Tests pass, `every_body_keyframe_matches_java` now with 07 and 15 for the head and torso too; commit
  `feat(greta-core): values of the gaze and gesture keyframes`, push.

### Task 6: From a keyframe to joint rotations

**Files:** Create `src/body/{ik,pose}.rs`; test `tests/body_pose.rs`.

**Interfaces:**
- Consumes: `BodyData`, `HandPose`, `HeadPose`, `TorsoPose`.
- Produces: `pub struct ArmIk`, `ArmIk::new(skeleton: &Skeleton, left: bool) -> Result<ArmIk, String>`,
  `ArmIk::solve(&self, target: Vec3, openness: f64) -> Solved`, `pub struct Solved { pub shoulder: Quat, pub elbow: Quat,
  pub loops: u32 }`; `pub type Joints = BTreeMap<JointId, Quat>`;
  `Converter::new(data: BodyData) -> Result<Converter, String>`, `Converter::arm(&self, hand: &HandPose) -> (Joints,
  Vec3)` (rotations, wrist target), `Converter::head(&self, head: &HeadPose) -> Joints`,
  `Converter::torso(&self, torso: &TorsoPose) -> Joints`.

- [x] **Step 1:** Tests: `ik_matches_java` (`ik.tsv`: loop counts equal, quaternions within 1e-9; the 150-loop cases,
  the shoulder itself and the 10 m target among them); `torso_without_direction_turns_right` (vertical 0.392699 without
  direction → negative torsion, the gaze's bug); `neck_spread` (0.1 on `vc1`, `vc2`, `vc3`, `vc5`, `vc6`, 0.2 on `vc4`,
  `vc7`); `unknown_hand_shape_leaves_the_fingers_out`; `global_wrist_is_turned_back_by_the_arm`
  (`ArmIKsolver.java:178-181`; the frames of `sweep-016` to `sweep-018` check its values in Task 7). They fail: no module.
- [x] **Step 2:** Implement the IK (masses in the order shoulder, elbow, wrist, each seeing the positions already moved in
  the loop), then the converter.
- [x] **Step 3:** Tests pass; commit `feat(greta-core): arm IK and joint rotations`, push.

### Task 7: From key poses to frames

**Files:** Create `src/body/frames.rs`; test `tests/body_frames.rs`.

**Interfaces:**
- Consumes: `Converter`, `Realized.keyframes`.
- Produces: `pub fn frames(converter: &Converter, keyframes: &[Keyframe], start: f64) -> Vec<ParamFrame>`
  (`greta_bus::frames::ParamFrame`, 295 values), empty under 2 keyframes; `start` is `Realized.absolute_start`.

- [x] **Step 1:** Tests, each session through one `Realizer`, requests in order, `now` = the fixture's start:
  `frames_match_java` (`pass1`–`pass3`: numbers and masks equal, values ±1; a failure names request, frame, joint
  channel, both values); `half_frame_starts_lose_the_same_frames` (`half`); `sweep_frames`;
  `two_gestures_share_the_rest_pose` (session `two-gestures`); `laugh_gives_two_empty_frames` (`10-rire`: numbers 0 and 1
  from the start, no channel, as its golden); `one_keyframe_gives_no_frame`. They fail: no function.
- [x] **Step 2:** Implement in the contract's order: split, 0.01 s filter, TCB with more than 4 keyframes (writing through
  `object`), rotations, propagation on `vt6`, the loop on accumulated `t`, the five ease functions, later parts
  replacing earlier ones.
- [x] **Step 3:** Tests pass. If a value is off by more than 1: `systematic-debugging`, starting from the `.kf` and
  `ik.tsv` of that request; never a wider tolerance.
- Found: on the Mac that recorded them, all values are equal, not only within 1. The tests also refuse a session with more
  than 1 % of its values 1 off (values rounded otherwise would be). Added by hand, for what no recording has: the limits
  of the five ease functions, two poses less than 0.01 s apart, a frame at the very time of a pose.
- [x] **Step 4:** Measure `frames()` on 05 (longest gesture) in a release build; expected: under 10 ms, since it runs in
  the service's loop; measured: 0.4 ms, and 0.8 ms for 11, the slowest (debug build: 5 and 12 ms). Commit `feat(greta-core): body frames`, push.

### Task 8: Sending the frames

**Files:** Modify `src/body/mod.rs`, `src/service.rs`, `rust/crates/greta-bus/src/messages.rs`; tests `tests/body.rs`,
`tests/service.rs`, `greta-bus/src/messages.rs`.

**Interfaces:**
- Produces: `Body::new(converter: Converter) -> Body`; `Body::perform(&mut self, request: &str, realized: &Realized)`
  (blend: replaces the frames of the same number); `Body::due(&mut self, now: f64) -> Vec<(String, ParamFrame)>` (numbers
  ≤ `(int)(now · 25)`, in order; those at or below the last one sent are dropped); `Body::next_due(&self) ->
  Option<f64>` (first number / 25); `Body::neck_yaw(&self, now: f64) -> f64` (the seven torsions, tilts and rolls of the
  frames due, combined as `GazeKeyframeGenerator.java:311-342`);
  `greta_bus::messages::encode_bap(topics: &Topics, request: &str, frame: &ParamFrame, clock_ms: u64, wall_ms: u64)
  -> Outgoing`, `request` with its number (`fx03_2`). `Service::new` returns a `Result`: a skeleton may lack an arm.
- `Service::poll` sends feedback and due frames; `Service::next_due` is the earlier of the two.
- The SEMAINE command messages that Java sends around each frame are **not** sent: no known consumer (`plan.md:53`);
  whether the switched core needs them is decided at step 8.

- [x] **Step 1:** Tests: `bap_message_is_javas` (headers and body of a captured message of `greta-bus`'s fixtures, times
  aside); `frames_leave_when_due`; `late_frames_leave_in_order`; `a_sent_number_is_never_sent_again`;
  `overlap_replaces_the_same_numbers` and `overlap_gaze_loses_its_latency` (sessions `overlap-*`, against the fixture's
  whole stream); `speech_only_request_sends_empty_frames` (06: all-zero masks). They fail: nothing sends frames.
- [x] **Step 2:** Implement; the frames are computed inside `handle`, before its messages go out (Task 7 has the cost).
- `speech_only_request_sends_empty_frames`: the planner may draw a head for the boundary at the end of 06, so that the last
  frames may set the neck; nothing else.
- [x] **Step 3:** Tests pass; extend `tests/live.rs` (ignored test) to expect BAP on the shadow topic; commit
  `feat(greta-core): body frames on the shadow topic`, push.

### Task 9: Acceptance next to Java

**Files:** Create `scripts/capture_stage2.py`, `scripts/check_stage2.py`, `tests/test_check_stage2.py` (repo root;
added to `testpaths` of `pyproject.toml`), `docs/rust-port/data/stage2-2026-*.tsv`; modify the contracts, `plan.md`
§10, `docs/rust-port/contracts/README.md`.

**Interfaces:**
- `capture_stage2.py --passes N --out DIR`: for each FML, `tests/reference.py`'s own `capture()` on a `GretaClient`
  whose output topics are the shadow ones, while a second client records Java's BAP of the same request; arrival time of
  every frame.
- `check_stage2.py DIR`: one line per request, exit status 1 on a problem.

**Acceptance (approved 2026-12-22 with this plan):** at least 5 passes of the 16 FML, both cores on the
same requests, replayed TTS:
1. **Goldens**: every Rust request passes `reference.compare` on BAP, audio and end against `tests/golden/` (a variant
   counts, as in `tests/test_reference.py`) with the unchanged tolerances;
2. **Java, same request**, both streams counted from their first frame: same number of frames, same masks and values ±1 on every channel that no planner draw moves:
   all but the neck (51–71) and 07. A request whose start is 20 ms into a frame, for either core, is counted and left
   out (known bug 1);
   *Changed while running it, confirmed by the maintainer on 2026-12-22:* "same number of frames" became "one
   frame apart at most, counted and reported; the frames both have are compared". Two cores that draw and start on
   their own cannot meet the first wording: the boundary drawn at the end moves the end of a request (by up to 24 ms
   in the durations planned), and a request that lasts a whole number of frames gets one more or not by the rounding
   of its start (known bug 1). Added in exchange, and stricter: `tests/live_draws.rs` makes every request of the
   capture again from Java's start, and some draw of the planner must give exactly Java's frame numbers and masks,
   with values ±1, the neck and 07 included;
3. **Sending**: per request, the spread (95th percentile − minimum) of `arrival − number · 40 ms` is at most Java's
   + 10 ms, and frames arrive in order;
4. **Nothing broken**: stage 1's acceptance (`check_stage1.py`) on the same session: 0 problems; the reference layer
   with the core running: 38 passed, as before.

**Result, 2026-12-22, macOS only**: 0 problems under the four rules, rule 2 as changed above; figures in
`contracts/animation-keyframe-performer.md`, "Rust core, stage 2: result". The reference layer has 52 tests now, all
passed: the 38, 12 of `check_stage2.py`, and 2 of `check_stage1.py` written since.

- [x] **Step 1:** Tests of `check_stage2.py` on small made-up captures: `accepts_equal_streams`, `reports_a_wrong_mask`,
  `reports_two_units`, `leaves_out_a_half_frame_start`, `reports_late_frames`. They fail, then pass.
- [x] **Step 2:** Show that the check can fail: a build of the core with the elbow's angle changed by 2 % gives problems
  under rule 2 (not committed).
- [x] **Step 3:** Run it: Greta with replayed TTS and `greta-core`, 5 passes; then the reference layer; stop both.
- [x] **Step 4:** Record the result, with what was **not** verified (Windows and Linux live, a real synthesizer), in the
  contracts and `plan.md`; commit the data and docs, push, follow the CI run. CI of `5f3c23ae`: Windows and Linux pass;
  the macOS job got no runner from GitHub and did not run (the same checks pass on the Mac of the measurement).

## Not in this stage

The face (stage 3), cancel and `replace` (stage 4), fixing Java's bugs (bug 8 in Java included), the Frame Recorder, the body noise of MODIFF_VQ,
switching any config to the Rust core (step 8).
