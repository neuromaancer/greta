# Contract: Behavior Realizer, body keyframes

Status: reviewed (2026-12-22, by the maintainer; the proposed answers accepted). Rust core, stage 2.
Source: `core/BehaviorRealizer/src/greta/core/behaviorrealizer/` (class `greta.core.behaviorrealizer.Realizer`, jar
`BehaviorRealizer.jar`) with the signals, keyframes and libraries of `core/Signals/src/greta/core/` (`Signals.jar`).
Used by supported configs: all five; described here on the path of `minimal-headless-activemq`.

This is the second half of `behavior-realizer-timing.md`: that contract has the start time, the audio, the callbacks
and each modality's first and last keyframe; this one has the **values** of the head, torso, gesture and shoulder
keyframes and the times in between. What the performer does with them: `animation-keyframe-performer.md`.

Short names: `B/` = `core/BehaviorRealizer/src/greta/core/behaviorrealizer/keyframegenerator/`, `S/` =
`core/Signals/src/greta/core/`. "Probe" = the runs described in `animation-keyframe-performer.md`, "Evidence".

## Role

Turns head, torso, gesture, shoulder and gaze signals into `HeadKeyframe`, `TorsoKeyframe`, `GestureKeyframe` and
`ShoulderKeyframe` on Greta's clock. All keyframes of a request, face and speech included, go in one list to every
performer (`Realizer.java:230`, `:279-287`).

## Inputs

| From | Type | Notes |
|---|---|---|
| Behavior Planner | `Signal`s, filled from the libraries (`S/repositories/SignalFiller.java`) | FLD, PWR, SPC, TMP come from the character's baseline; the test gestures get FLD 1.0 and PWR 0.6 (probe) |
| MPEG4 Animatable | its current BAP frame, neck channels `vc1`–`vc7` | read by the gaze (`B/GazeKeyframeGenerator.java:311-316`): **the body output feeds back** |
| Environment | the scene's nodes | gaze target and pointing only |
| Data files | see "Parameters" | read when the character is loaded |

## Order of the work

`Realizer.java:109-249`: signals to generators; the gaze makes its body signals **first** and adds them to the head
and torso generators as shifts (`:148`); then gesture, speech, head, laugh, shoulder, torso (`:87-97`, `:150-152`);
stable sort by offset (`:153`); eyes and face; sort again (`:171`); shift by the start time (`:197-201`).

## Head (`B/HeadKeyframeGenerator.java`)

1. `schedulePhases` on every head (`:57-66`), below. Signals sorted by end (`:132-134`).
2. **Shifts** (direction shifts of the planner and the gaze's two), in that order: a copy of the last keyframe, or of
   the default position, at the head's start, then a keyframe from its **last phase only** (`:71-91`).
3. If a non-shift ends later than the last keyframe (or there is none): a copy of the last keyframe (or default
   position) at the end of the **last non-shift** (`:95-100`). If a non-shift starts earlier than the first: the
   default position at its start (`:106-110`).
4. Each non-shift, by start, is **added onto** those keyframes (`addMovement`, `:199-244`): each of its phases is
   blended with the value interpolated at its time, and each existing keyframe inside it is blended with the movement
   interpolated there. `SpineDirection` add/multiply: `S/signals/SpineDirection.java:84-123`.
5. `limit`: a value above 1 becomes `1 + value/10` (`:306-310`).
6. The last keyframe is the **default position of the next request** (`:128`, `:159-163`). It is always at rest: every
   non-shift ends in a zero phase, and so does a gaze that is not a gaze shift.

Parameters are lost on the way: the copy constructor of `HeadKeyframe` copies no expressivity
(`S/keyframes/HeadKeyframe.java:63-72`), so every keyframe of steps 2 (start), 3 and 4 has PWR 0 and is interpolated
linearly. All head keyframes of the 48 recorded requests have PWR 0 (probe).

A head whose reference (after its `=`) is no id of the library is looked up by its lexeme (`SignalFiller`,
`HeadLibrary.findOneForLexeme`): `NOD` and `SHAKE` of Camille's lexicon. Several entries share these lexemes; the first
in the order of Java's `HashMap` wins, `Nod_Big` and `ShakeRightLeft` (fixture `sweep`).

**Phases of a head** (`S/signals/SpineSignal.java:234-385`, filled by `SignalFiller`): a zero phase `start`, the
library's phases × repetitions, and, unless it is a shift, a zero phase `end`. Then:
- values (`:352-385`), once: `min + warp(SPC)·(max − min)`; first and last phase with SPC 1;
- times: first phase at start, last at end, the others between attack and sustain; a single pose is doubled to make a
  hold (`:256-266`); nods, shakes and tilts without imposed repetitions repeat as often as the hold allows
  (`:278-300`), using `timeBeetween` (`:509-518`: 27 to 90 °/s, plus 10°);
- if the head is too short for its amplitude, its middle phases are scaled by
  `max(min(1, wanted/target), 0.1·(1 + warp(SPC)))` (`:323-335`).

Orientation in `timeBeetween` goes through **`float`** casts (`:452-468`); the port keeps them.

## Torso (`B/TorsoKeyframeGenerator.java`)

Per signal, in order of arrival (`emptyComparator`, `:100-102`), two keyframes: the default position at the start,
with the signal's parameters, and one from the last phase (`:47-96`). The last one becomes the default position, but
only its vertical torsion and sagittal tilt (`:110-113`): lateral roll, collapse and joint rotations are not carried
over. A torso of the library may carry **joint rotations** instead of angles (`You`, `TorsoGestures.xml:971-980`:
`vt2`, `vt5`, `vt12`, `vl5` as `float` quaternions, `S/repositories/TorsoLibrary.java:98-196`); they go to the
keyframe unchanged (`S/keyframes/TorsoKeyframe.java:41-56`).

## Gaze, body part (`B/GazeKeyframeGenerator.java:205-835`)

Only the planner's gaze is reached: no target, FRONT, angle 0 (`behavior-realizer-timing.md`); the test scene gives a
yaw θ of 90°. Then:

| Signal | Time | Value |
|---|---|---|
| head to target (`:761-800`) | start + headLatency → + 0.5655 s | vertical torsion LEFTWARD, `toRadians(θ/2)` = 0.785398 |
| head to rest (`:815-821`) | relax → + 0.5655 s | 0 |
| torso to target (`:565-635`) | start + 0.1 + latency → time at target + 1 | vertical torsion `sign·toRadians(θ)/4` = 0.392699, **no direction** |
| torso to rest (`:653-659`) | relax → time back + end − 0.2 | 0 |

- The head's 0.785398 is an angle in radians used as a **ratio** of the 90° limit (the parameter is documented as a
  ratio, `:1516-1517`), so the head turns 70.7°, not 45°.
- `headLatency` is 0.05 s. It becomes 0 **for the rest of the session** when the neck's yaw, read from the current
  BAP frame, is below the gaze's yaw (`:340-342`), which is 0 without a target (`:2051-2056`): that is, when a gaze is
  planned while the head is still turned to the right, for example during a rightward boundary head of an earlier
  request. All goldens have 0.05. The probe shows the other case when its clock skips frames (07, pass 2: neck off by
  2185 units). A second reset (`:1188-1190`) is in a branch the tests never take.
- θ thresholds (`:434-478`): up to 35° eyes only, up to 45° the head too, above it the torso too (negative θ: 20° and
  45°).

## Gesture (`B/GestureKeyframeGenerator.java`, `B/ExpressiveGestureModifier.java`)

1. The last phase of each gesture is marked "stroke end" (`:174-176`).
2. Rest pose: `rest=along` at first (`:59-64`), the last `rest` gesture after that; one per request is kept by its
   reference and read again from the library (`:330-335`). The config's `rest_pose = rest=along` is the receiver's
   parameter, used for its cancel messages only (`activemq-cancelable-fml-receiver.md`).
3. A hand missing in a pose takes the previous pose's, and first the rest pose's (`propagatePoses`,
   `S/signals/gesture/GestureSignal.java:217-228`): the unused arm is **posed at rest on every keyframe**, not absent.
4. Keyframes (`ExpressiveGestureModifier.java:47-104`), one left and one right each (`:281-292`):

| Id suffix | Time | Pose | FLD, PWR, TMP |
|---|---|---|---|
| `-start` | start; dropped if ready ≤ start (`:76-79`) | start rest pose | halved |
| `-ready` | ready, if before stroke-start | first pose | halved |
| `-stroke` | stroke-start + the pose's relative time, for each pose | each pose | first halved, the others full |
| `-relax` | relax, if after stroke-end | last pose | halved |
| `-end` | end, if after the last time | end rest pose | halved |

`phaseType` is `stroke_end` for the last pose (so on `-relax` too), `useless` otherwise. The trajectory is the hand's:
null in every recorded request (174 of 174 gesture keyframes of the probe).

The keyframes of one gesture **share the `Hand` objects** of its poses: `-stroke` of the last pose and `-relax` have
the same one. The performer changes positions in place (its contract, "TCB"), so both move. The rest pose is shared
too (`S/signals/gesture/GestureSignal.java:802-808`, `getRestPoseAt`): `-start` and `-end` of all gestures of a request
have the same two `Hand` objects. With one gesture they are the first and last keyframes, which TCB leaves alone; with
two gestures some are in the middle (fixture `two-gestures`; no test FML has two gestures).

**Gestures less than 0.5 s apart** (`:238-301`; fixture `chained`; documents of `bin/Examples` have them, no test FML
does). In the order of their strokes, each gesture is joined with the following ones, up to the first that starts 0.5 s
or more after its end:

1. The stroke of the second begins before the end of the first's: the second is **left out** (`:253-257`).
2. Else the two meet in one pose: where the first one's last pose has the hand if the second one's first pose uses it,
   at rest otherwise (`:260-269`). The end of the first and the start of the second are computed again from it.
3. If the second would then still start before the end of the first, there is no time to meet: with `m` = the longer of
   the two movements, the second is ready at the earlier of its stroke's start and the first's relax + `m`, the first
   relaxes at the later of its stroke's end and that − `m` (`:277-287`). The first then ends as it relaxes and the
   second starts as it is ready, so neither `-end` nor `-start` is made: the hands go from pose to pose.

In case 3 the second one's start pose is its first pose itself (`:289-294`): what that leaves open (a shape, a wrist)
comes from the default rest pose, not from the first gesture. A hand that it does not use goes to rest in both cases.

Not reached by the 16 FML, and refused by the port (`gesture.rs`): `rest` gestures, ideational units (`:197-208`),
pointing at a target (`:77-163`), trajectories, touch positions. Java throws when a gesture that the library gives no
pose (`empty=empty`) is less than 0.5 s from another (`:261-262`); the port refuses the request too, with the reason.

## Shoulder (`B/ShoulderKeyframeGenerator.java`, 768 lines)

No shoulder keyframe in the 48 recorded requests (probe). Read to line 420 only; the "shake" model draws
`Math.random()·1.56` (`:289`). Contents beyond that: **unverified**.

## Outputs

| To | Mechanism | Content |
|---|---|---|
| Body, Face, Lips, Audio, Audio Sender, in that order | `performKeyframes(keyframes, requestId, mode)` | one list, sorted by offset, absolute seconds; see `animation-keyframe-performer.md` for its use |

Body keyframes per FML (probe, three recorded passes): 01 gesture + nod; 03 gesture + nod + torso `You`; 04, 11
gesture; 05 gesture of 6 poses; 07 head down + gaze (its gesture `dispersed` is not in the gestuary); 15 gaze; 16 nod;
02, 06, 08, 09, 10, 12, 13, 14 none. In addition a boundary head or face at the end of each sentence, by a draw of the
planner (`behavior-planner.md`).

## Parameters

| Name | Where set | Value | Effect |
|---|---|---|---|
| `GESTUARY` | character ini | `gestuary_camille.xml`, over `gestuary.xml` of `default.ini` | poses |
| `HEADGESTURES`, `TORSOGESTURES` | `default.ini:19-20` | `HeadGestures.xml`, `TorsoGestures.xml` | phases |
| `HEAD_INTERVALS`, `TORSO_INTERVALS` | `default.ini:65-66` | head 50/90/60°, torso 45/45/45° | used here for durations, in the performer for angles |
| character | `Greta.ini` `CURRENT_CHARACTER` | `CAMILLE`, `Camille_deterministic.ini` through the config's Ini Manager | baseline |

No Modular parameter.

## State, side effects, randomness

- Across requests: the head's and the torso's default position, the reference of the rest pose, `headLatency`, the
  Animatable's current frame (through the gaze), `lastKeyFrameTime`.
- Random draws: only the shoulder's "shake" phase. The gestures' position noise exists and is off
  (`GestureSignal.java:232-247`, `:347`). The other draws of a request are the planner's.
- Clock: once, for the start time. Keyframe times and values do not depend on it: the probe gives identical body
  frames for start times 0, 7, 13.3, 26 and 39 ms into a frame.
- Prints much debug text on standard output (gaze, torso); not part of the contract.

## Observed by

The BAP streams, through the performer: see "Observed by" of `animation-keyframe-performer.md`, with what they cannot
see. The keyframes themselves are in no golden. The stage-1 fixtures
(`rust/crates/greta-core/tests/fixtures/realizer/`) have each modality's first and last offset, not the values.

## Known bugs (kept by the port, except 8)

1. **The gaze turns the torso the wrong way**: its torsion has no direction (`:586-587`) and the performer takes
   anything that is not LEFTWARD as right. In goldens 07 and 15 the neck peaks at +12337 (`vc1_torsion`) while
   `vt12_torsion` peaks at −6168. For a gaze to the right `sign·θ` is positive too, so the torso always turns to the
   same side (read, not exercised).
2. The gaze's head angle in radians is used as a ratio (above).
3. `limit` jumps: 1.0 stays 1.0, but 1.01 becomes 1.101 (`HeadKeyframeGenerator.java:306-310`).
4. `headLatency` set to 0 for one gaze stays 0 for all the following ones: a request's output depends on what the
   agent was doing when it arrived, earlier in the session. Observed on 2026-12-22 (fixture `overlap-gaze`): 07, then 07
   again after 3.4 s, while the neck is turned to the right: the second gaze's head reaches its target 0.05 s earlier
   (0.6155 s instead of 0.6655 s); so does the head of 15, started when all is over (0.025 s and 0.5905 s instead of 0.075 s
   and 0.6405 s).
5. The copy constructor of `HeadKeyframe` drops the expressivity.
6. `TorsoKeyframe`s share their `SpineDirection` objects with the phases (`TorsoKeyframe.java:41-71`); no effect seen.
7. A gesture that is not in the gestuary is dropped with a message on standard output (07).
8. **A torso that is not in the library stops the realizer for good.** It has no phase, and `TorsoKeyframeGenerator:83`
   asks for its last one (`get(-1)`): `ArrayIndexOutOfBoundsException`, the request gives nothing. The signals are cleared
   only after a success (`KeyframeGenerator.generateKeyframes`), so the bad torso comes back in **every later request**,
   which fails too. Observed on 2026-12-22 with the probe (03 with the torso `anger`, then 04 and 02: all three fail) and in
   a running Greta (`minimal-headless-activemq`: 06 and 02 play, 06 with the emotion `relief` gives nothing, and 06 and 02
   give nothing after it: no audio, no frame, no `end`, one exception in the log per request). Only a restart helps.
   18 torso shapes of `lexicon_Camille.xml` are in this case, among others for the intentions
   `emotion-relief`, `emotion-panic_fear`, `emotion-embarrassment` and `turntaking-takethefloor`; no test FML draws one.
   An unknown head has no phase either, but only gets its start and end keyframes at the default position (fixture
   `unknown-head`).

## Rust core, stage 2: result

`rust/crates/greta-core/src/{realizer,spine,gesture}.rs`. Its keyframes are equal to those of Greta's own realizer for
all the recorded requests that Java answered. Known bug 8 is fixed in the port, on purpose; the other bugs are
reproduced. Next to a running Greta, 2026-12-22: `animation-keyframe-performer.md`, "Rust core, stage 2: result".

## Open questions / unverified

1. Unused branches (gaze with a target, pointing, coarticulation, `rest` gestures, trajectories, shoulders): port them
   in stage 2, or go on refusing them with a clear error as in stage 1? **Decided 2026-12-22**: refuse; no golden or recorded
   request can check them, and a refusal is visible while a wrong port is not. Shoulders: same.
   **Coarticulation is ported since 2026-12-22** (step 8): 9 of the 185 documents of `bin/Examples` that the core reads
   have it, and the fixture `chained` (65 requests of three gestures, recorded from Greta's own classes) checks it:
   every keyframe and every BAP value is equal to Java's.
2. Check of the port, **decided 2026-12-22**: compare its keyframes (time, values, PWR, phase type) with those of Greta's own
   realizer on the 48 recorded BML, by extending `RealizerProbe.java`; the goldens alone are too loose.
3. The feedback from the emitted neck to the gaze means the port needs the current BAP frame inside the core. Its
   only effect on this path is `headLatency` (without a target the influence is EYES, `:345-358`).
4. `ShoulderKeyframeGenerator.java` after line 420 and `TrajectoryDescription.compute` were not read.
5. **Known bug 8**: the Rust core must not stop for good. **Decided 2026-12-22** (once the bug was confirmed in a running
   Greta): the port fixes it. It leaves the unknown torso out with a log line and plays the rest, as Java does for an
   unknown gesture. A deliberate difference from Java, whose code is not changed.
