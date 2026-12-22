# Contract: Animation Keyframe Performer

Status: reviewed (2026-12-22, by the maintainer; the proposed answers accepted). Rust core, stage 2.
Source: `core/BodyAnimationPerformer/src/greta/core/animation/performer/AnimationKeyframePerformer.java` (class
`greta.core.animation.performer.AnimationKeyframePerformer`), jar `BodyAnimationPerformer.jar`; Modular lib
`greta_body_animation_performer` (`bin/Modular.xml:1088-1090`, `:1293-1296`).
Used by supported configs: all five; described on the path of `minimal-headless-activemq`, where it is named "Body"
and has no parameter.

Short names: `P/` = `core/BodyAnimationPerformer/src/greta/core/animation/`, `A/` =
`core/AnimationCore/src/greta/core/animation/`, `Q` = `core/Util/src/greta/core/util/math/Quaternion.java`.

## Role

Turns the body keyframes of a request (`behavior-realizer-body.md`) into joint rotations, one BAP frame every 40 ms,
and hands each frame to its performers when its time comes. Next: `mpeg4-animatable-bap.md`, `activemq-bap-sender.md`.

## Evidence

"Probe" below: a scratch Java program (not tracked), written for this contract on 2026-12-22. It runs the compiled
jars, without Modular and without opening a port: recorded BML of the stage-1 fixtures
(`rust/crates/greta-core/tests/fixtures/java/`, 48 requests) → Realizer → this performer and an MPEG4 Animatable, with
a hand-driven clock, `Camille_deterministic.ini`, Corretto 8, macOS arm64. Its frames, compared with the goldens
(recorded on Windows) by `tests/reference.py`: **15 of 16 FML pass, for each of the three recorded passes**; `10-rire`
cannot be compared (the recorded BML has no laugh). When the planner's draws of a pass equal the golden's, **every
value and every mask is equal** (pass 2: 02, 03, 04, 05, 07, 09, 11 and 13; slot 0, `null_bap`, aside: set in memory,
never sent). Otherwise only the neck channels `vc1`–`vc7` differ, by
at most 2617, and only during a boundary head, or where a pass has no head that the golden has.

So this module is deterministic, on both machines, and **there is no arm noise on this path**: the note of
`tests/tolerances.toml:14` and `docs/determinisme-headless.md:19,49` ("arm noise ~1440") most likely describes the
boundary head's draw (largest gap seen between two draws in 01 and 16: 1464 and 1476, on the neck). The equality with
the goldens, the channels that differ and the table of "Observed by" were checked again with separately written scripts.

## Inputs

| From | Mechanism | Notes |
|---|---|---|
| Behavior Realizer | `performKeyframes(keyframes, requestId, mode)`, on the Realizer's thread | all modalities, sorted by offset, in absolute seconds |
| Behavior Realizer | `cancelKeyframesById` (`:526-528`) | stage 4 |
| Data files | read at construction | "Parameters" |

## From keyframes to key poses

1. Fewer than 2 keyframes: nothing (`:152-155`). **start = the first keyframe's offset, end = the last one's, of any
   modality** (`:156-157`): speech and face keyframes set the length of the body stream.
2. Keyframes split by left hand, right hand, torso, head, left and right shoulder. In each list a keyframe less than
   0.01 s after the previous **kept** one is dropped (`:142`, `:172-225`): of two at the same time the first wins.
3. Trajectories (`applyTraj`, `:299-353`): nothing if the trajectory is null or linear. Never used by the 48 requests.
4. **TCB** (`applyTCB`, `:355-395`), only with more than 4 kept keyframes on a side: each position except the first
   two and the last two moves towards a spline point by FLD: `p·(1 − fld) + s·fld`, where `s` is the spline at 0.5
   through the two positions before and the two after, with tension, continuity and bias 0.5
   (`P/performer/TCB.java:28-59`; the current point itself is not in the formula). All points are computed first, then
   written **into the `Hand`'s position object**; a keyframe that shares it (`-relax` with the last `-stroke`) moves
   too. Used by 01, 03 and 05 (5, 5 and 9 keyframes), not by 04 and 11 (4).
5. Each keyframe becomes a set of joint rotations (next section), then **propagation** (`:250-297`): from the second
   arm keyframe on, the wrist target's displacement `d` from the previous one turns `vt6` by `d.z·0.1/s` around X, then
   `d.x·0.1/s` around Y, with `s` = 170 if `|d.x|` or `|d.z|` > 1, else 1. It accumulates on the arm's own rotations.

## Joint rotations (`P/performer/SymbolicConverter.java`)

**Gesture space** (`:120-144`), from the skeleton (`Skeleton/greta_skeleton.xml`, rest pose): origin = X of
`HumanoidRoot`, Y of the elbow, Z of the shoulder; scale = the distance shoulder–wrist on the three axes, X negated on
the right. The wrist target is `position · scale + origin`. Symbolic positions are numbers already
(`SymbolicPosition.java`, a `UniformPosition`).

**Arm** (`:246-385`):
- hand shape: Euler angles in degrees read as `float` (`HandShape.java:65-72`), one quaternion per finger joint;
  on the left Y and Z are negated and `r_` replaced by `l_` (`:199-221`);
- wrist: the pose's local orientation as it is; global orientation is computed by the IK (`ArmIKsolver.java:178-181`);
- shoulder and elbow by the IK, with `openness · mean arm length · 0.0362f`;
- the scripted rest poses of `RestPose.xml` (`:269-276`, `:282-323`) are never used: `isScript` is always false
  (`ExpressiveGestureModifier.java:286-289`). Touch points: not reached.

**Arm IK** (`P/body/ArmIKsolver.java`), a small mass-spring system, reset before each keyframe (`:139-149`):
- shoulder (fixed, mass 2), elbow and wrist (mass 1), springs of the bones' lengths in both directions (`:55-81`);
- each loop: the wrist is pulled to the target, the elbow pushed sideways (+X left, −X right) by `0.2f · openness`
  for 31 loops (`A/DirectionalMassConstraint.java:30`, `:61-70`), then each mass, in the order shoulder, elbow, wrist,
  applies its springs, moves (Verlet, `0.25f`, damping `0.2f`, `A/Mass.java:29`, `:220-231`) and resets. A mass sees
  the positions already moved in the same loop;
- springs: stiffness `0.3f`, damping `0.1f`, no force below `0.01f` (`A/MassSpringConstraint.java:92-102`,
  `A/PositionMassConstraint.java:94-114`);
- stop when the sum of the three accelerations (the fixed shoulder's too) ≤ `0.001f`, or after
  **150 loops** (`:160-175`): an unreachable or slow target gives a pose that depends on the loop count;
- shoulder = rotation from the skeleton's basis to the new one (`:192-211`; `Q:1286-1293`), with a fixed X axis when
  the arm is within `|cos| > 0.99` of straight; elbow = flexion around X only (`:213-223`).

**Head** (`:513-593`): angle = value · the interval's maximum (vertical 90°, sagittal 50°, lateral 60°), an unset
direction gives 0; order Y·X·Z. Spread over the neck: 0.1 for `vc1`, `vc2`, `vc3`, `vc5`, `vc6`, 0.2 for `vc4`, `vc7`,
0.9 in all.

**Torso** (`:387-511`): the keyframe's joint rotations as they are, if it has any. Otherwise vertical · sagittal ·
lateral, each `value · interval` (the last two × 0.45, the first not). Vertical and lateral test for LEFTWARD, sagittal
for FORWARD; anything else goes the other way, **an unset direction too** (`:412-460`). With a collapse, other joints
(`:463-473`), not reached. Otherwise spread by `slerp` from identity: 0.3 for `vl5` and `vl3`, 0.2 for `vt7`
and `vt12`.

**Shoulder** (`:231-244`, `P/body/Shoulder.java:43-108`): not reached.

## From key poses to frames (`:468-523`, `:571-595`)

`for (t = start; t <= end + 0.04; t = t + 0.04)`: `t` is **accumulated**, 0.04 = `Constants.FRAME_DURATION_SECONDS`.
For left arm, right arm, torso, head, left and right shoulder, in this order, into one frame:
- a key pose becomes current when `t` is **strictly** greater than its time: the frame at `start` has no channel, and
  so has every frame before the first key pose of a modality;
- between two key poses, all joints of either are interpolated (`A/Frame.java:85-104`, a joint missing on one side is
  the identity) by `slerp`, linear when `1 − |cos| < 0.01` (`Q:549-572`), with an ease function **of the next** pose:

| Next pose | Function |
|---|---|
| stroke end (gestures) | EaseOutBack, `s = 0.20158` |
| PWR < 0.1 | linear |
| PWR < 0.3 / < 0.7 / < 0.95 / above | EaseInOutSine / EaseOutQuad / EaseOutBack / EaseOutBounce |

  The probe loaded only EaseOutBack, EaseOutQuad and the linear one: the others are never reached by the 48 requests;
- after the last key pose, its own rotations are held to the end of the request, without the joints only the previous
  pose had (03: `vt7` and `vl3` stop being set at frame 51);
- a joint set by two parts: the later part replaces it. `vt6` (both arms): the right arm's wins over the left's.

**Values** (`:650-675`): Euler angles, roll X, pitch Y, yaw Z (`Q:674-702`, gimbal case included), to the joint's three
BAPs (`core/MPEG4/src/greta/core/animation/mpeg4/bap/JointType.java`), `(int)(radians · 100000)`: truncated towards
zero. A joint without that axis writes to `null_bap` (0), which nothing emits; of the finger joints only the `*1` have
three axes. Root translation: never set here.

**Frame number** (`:651`): `(int)(t · 25 + 0.5)`.

## Outputs

| To | Mechanism | Content |
|---|---|---|
| MPEG4 Animatable, Frame Recorder, BAP Sender, in that order | `performBAPFrames(list of 1 frame, requestId)` | one call per frame; the same frame object to all three |

Between requests and after the last frame **nothing is emitted**; the last pose stays with the receivers.

## Timing and threads

- `performKeyframes` computes all frames of the request at once, on the Realizer's thread, and stores them by frame
  number (`P/performer/BodyAnimationBapBlender.java:138-144`).
- A thread per module (`:64-66`, `:94-120`) wakes every 10 ms and sends the stored frames whose number is at most
  `(int)(now · 25)`, in order, one by one. A frame numbered at or below the last one sent is dropped (`:106`). So a
  frame leaves between 20 ms before and about 30 ms after its time `t` (rounding of the number, then the 10 ms sleep);
  frames already due when the request is stored leave together.
- Composition (`:164-240`): `append` and `blend` store the frames, **replacing** those of the same number whatever
  their channels (no mixing); `replace` mixes the first `min(10, n)` with what was stored, and clears what comes after.
  All test requests are `blend`. `replace` with HALT or OVERLAP (`:242-422`) and the cancel: stage 4.

## Parameters

| Name | Where set | Value (CAMILLE) | Effect |
|---|---|---|---|
| `IK_SKELETON` | character ini | `Skeleton/greta_skeleton.xml` | bone lengths, gesture space |
| `HANDSHAPE_REPOSITORY` | character ini | `HandShape_camille.xml`, over the default (the files of the characters used before are kept in memory, never searched: `ParameterSet.get`) | finger rotations (`HandShapeLibrary.java:63-102`); a joint the shape leaves out is not set (`relax`: the four `0` joints) |
| `HEAD_INTERVALS`, `TORSO_INTERVALS` | `default.ini:65-66` | `HeadIntervals.xml`, `TorsoIntervals.xml` | maximal angles |
| `TOUCHPOINT`, `RESTPOSE_REPOSITORY` | `default.ini` | read, then unused on this path | |
| `INTERRUPTION_GESTURE_HOLD_DUR`, `_RETRACT_DUR` | character ini | 1, 1 | interruption only (stage 4) |

`SYMBOLIC_CONVERSION` and `GESTURESPACE` of `default.ini` are read by no Java class of `core` and `auxiliary`.
Constants without a parameter here: `usePropagation`, `weightPropagation` 0.1, `useTraj` (`:78-90`).

## State, side effects, randomness

- Across requests: the frames not sent yet and the last number sent. No pose is remembered: a request starts from its
  own first key poses, not from where the body is.
- Random draws: **none**. The jar's draws are in `BodyAnimationBAPFrameEmitter`, `BodyAnimationArmNoise` and
  `BodyAnimationNoiseGenerator`, none of which this config creates.
- Clock: only for sending. Values and frame count do not depend on the start time (probe, 5 start phases), with one
  exception, known bug 1.
- `CharacterBody`, `IdleMovement` and a second skeleton are built and never used (`:102-105`); `ExpressiveTorso` too.
- Prints a line for an unknown hand shape (`SymbolicConverter.java:203-206`).

## Size of the code, and AnimationDynamics (Q13 of `plan.md`)

**`auxiliary/AnimationDynamics` needs no port.** The probe's class-loading log (`-verbose:class`, 16 FML) has **no class
of its jar**. In `core` it is imported by two classes only, `ArmsRelativeTorsoDynamicsMotion` (used by nobody on this
path) and `RelaxArmDynamicsMotion` (used by `testFunction`, whose only call is commented out, `:107`, `:677`).

Of its 74,988 lines, 67,989 (91 %, 55 files under `src/greta/org/joml`, package `org.joml`) are a copy of **JOML**, the
Java OpenGL Math Library, with its camera and LWJGL demos: MIT licence, "(C) Copyright 2015-2016 Richard Greenlees" in
the headers. The other 6,999 carry Greta's header: `rbdl` 2,671, `mgik` 1,545, `math` 1,103, `kinematics` 817,
`optimization` 701, `styleIK` 162. Whether some of them derive from another library (RBDL by its name) is **unverified**
and no longer matters.

Classes loaded by the 16 FML, in lines with comments / without comments and blank lines:

| Part | Lines | Classes that do the work |
|---|---|---|
| BodyAnimationPerformer | 2,864 / 1,992 | AnimationKeyframePerformer 755, SymbolicConverter 622, BodyAnimationBapBlender 504, ArmIKsolver 245, Arm 153, Head 76, Torso 64, TCB 60, ExpressiveFrame 45 = **2,524**; constructed only: RestPoseFactory, ExpressiveTorso |
| AnimationCore | 2,305 / 1,579 | Skeleton 373, Mass 241, Frame 212, Joint 173, IKSkeletonParser 124, 4 constraints 346 = **1,469**; constructed only: CharacterBody, IdleMovement, LoweBodySpace |
| MPEG4, BAP side | 931 / 642 | MPEG4Animatable 248, BAPType 231, JointType 157, BAPFrame 116, BAP 79, emitter 100 |
| Util, for the body | 2,074 / 1,451 | Quaternion 1,299 (about ten methods used), Vec3d 311, frame lists 464 |
| Realizer, body side | 4,514 / 2,780 | gaze 2,499 (its body part: 631 lines, `:205-835`), shoulder 768, gesture 439, head 325, modifier 294, torso 189 |
| Signals, for the body | 2,869 / 1,739 | SpineSignal 791, head, torso and hand libraries 1,048, keyframes 579, SpinePhase and SpineDirection 282, SignalFiller 169 |

About 15,600 lines to read (10,200 of code), of which the 16 FML need an estimated **4,000 to 5,000 lines of code**: the
constructed-only classes, the unused branches of the gaze, the performer, the blender (interruption) and `Quaternion`
left out (estimate, not measured). `GestureSignal` and the gestuary (stage 1) are not counted.

## Observed by

BAP streams of `tests/golden/*/baps.npz` (all 16 FML). Channels that move, peak-to-peak in 1e-5 rad:

| FML | Arms, fingers | Neck | Spine |
|---|---|---|---|
| 01 | right arm (209177), right hand | nod (3839) | `vt6` (2197) |
| 03 | both arms (138199), both hands | nod (3839) | `vt2` (24623), `vt12` (4926), `vt6` |
| 04, 11 | both arms (155962), both hands | 11: boundary (732) | `vt6` (3695, 3687) |
| 05 | right arm (182195), right hand | none | `vt6` (4038) |
| 07 | none | gaze and head down (25368) | `vt7`, `vt12` (6168), `vl3`, `vl5` (9252) |
| 15 | none | gaze (24674) | same as 07 |
| 16, 07 `short/` | none | nod (1209), head down (2617) | none |
| 02, 08, 12, 14 | none | boundary only (≤ 717) | none |
| 06, 09, 10, 13 | no channel in any frame | | |

What the check compares (`tests/tolerances.toml`, `tests/reference.py`): values, each channel, within 3000 on 90 % of
the frames, ±1 frame of shift; the frame count ±2. **What it cannot see**, measured by changing the goldens themselves
and comparing them with the originals:

| Change | FML that fail |
|---|---|
| all values 0 | 7: 01, 03, 04, 05, 07, 11, 15 |
| all masks false | **none**: masks are not compared |
| neck 0 | 4: 01, 03, 07, 15 |
| spine 0 / `vt6` 0 | 3: 03, 07, 15 / **none** |
| arms × 0.95 | 5: 01, 03, 04, 05, 11 |
| late by 1 / 2 / 3 frames | none / 4 / 6 |

So nine FML (02, 06, 08, 09, 10, 12, 13, 14, 16) pass with a body that never moves, and `vt6`, the masks and the
boundary heads are never checked. The arms and hands are well checked.

## Known bugs (kept by the port)

1. **Frames lost when the request starts half-way between two frames.** The number is rounded from an accumulated `t`:
   if `start · 25` ends in .5, some `t` round down and others up, so two frames get the same number (the second replaces
   the first) or one is skipped. The clock counts whole milliseconds (`DefaultTimeController.java:32-43`) and the first
   keyframe of the 15 FML with speech is at 0, so this can touch 1 request in 40; not all of them (63 of 200 simulated
   starts at that phase, for 3 s of frames). Probe started 20 ms into a frame: one frame
   fewer in 9 of 15 FML, a hole in one of them (12), and values up to one frame early. No golden has a hole.
   The same accumulated `t` decides the last frame of a request that lasts a whole number of frames (03: 2.52 s, 04:
   3.32 s): the goldens have 65 and 85 frames, the last two equal, the probe's starts give 64 and 84 (about 83 % of
   4000 simulated starts give the higher count). Seen in a running Greta on 2026-12-22: the same FML has one frame more
   or less from one pass to the next, in Java alone (01: 109 or 110, 03: 64 or 65, 04: 84 or 85), so two cores that
   start at different times may differ by one frame without any error. The boundary that the planner draws at the end
   does the same: it moves the end of the request, by up to 24 ms in the durations that the Rust core planned (12).
2. The gaze's torso turns the wrong way (`behavior-realizer-body.md`): `:413-428` takes an unset direction as right.
3. The torso's vertical angle uses the **lateral** interval (`:414`, `:421`) and lacks the 0.45 of the two others. Both
   intervals are 45°, so only the missing factor shows.
4. `vt6` of the left arm is overwritten by the right arm's; both arms are always posed, so the left propagation is lost.
5. The IK's side test compares strings with `==` (`ArmIKsolver.java:155`), as does the cancel with IDs
   (`BodyAnimationBapBlender.java:151`): they work because the objects are the same.
6. The spline of TCB leaves the current point out; with FLD 1 the stroke's position is replaced by it.
7. A `blend` request replaces the frames of a running one instead of mixing with them.
8. The rotation between two bases (`Quaternion.fromRotatedBasis`, used by the IK) turns the wrong way round the half turn:
   within 0.0032 rad of 180°, when X is the main axis, `w` has the wrong sign (`Quaternion.java:292`), an error of 0.0063 rad
   at most. Observed with the table `math.tsv`; whether any recorded request reaches it is **unverified**.

## Rust core, stage 2: result

Measured on 2026-12-22 on macOS only (replayed TTS, `minimal-headless-activemq`, both cores answering the same requests;
rules in `../plans/2026-12-22-rust-core-stage-2.md`, Task 9; data in `../data/stage2-2026-12-22.tsv`):

- 5 passes of the 16 FML, 80 requests, **0 problems** (`check_stage2.py`). Goldens: every Rust answer passes the
  unchanged tolerances for the body, the audio and the end.
- Same request, both cores: 203,904 values compared outside the neck and 07, **all equal**, and all masks equal. 6
  requests started 20 ms into a frame and were left out (known bug 1). 18 of the others have one frame more in one core.
- Java's frames made again (`tests/live_draws.rs`): from Java's start, some draw of the Rust planner gives exactly
  Java's frame numbers, masks and values for **all 80 requests**, the neck, 07 and the 6 left out included (284,063
  values, all equal; at most 36 draws tried).
- Sending: in order; the delay of a request's frames spreads over 0.1 to 11.9 ms (Java 2.9 to 15.2), at most 2.6 ms more
  than Java's for the same request (`10-rire`, 2 frames).

- Stage 1's acceptance again in the same session: 80 requests, 0 problems. With the core running, the reference layer
  passes (52 tests, among them the 16 reference and 6 config tests).
- The checks can fail: with the elbow's angle 2 % too large, `live_draws.rs` refuses 01, 03, 04, 05 and 11, the FML with
  an arm gesture, in all 5 passes, and nothing else; `check_stage2.py` refuses the same five next to Greta (one pass of
  these and 02, which it accepts). The goldens alone miss it in 03 (largest gap 1687, tolerance 3000).

One rule was changed while running it, **confirmed by the maintainer on 2026-12-22**: "same number of frames" became
"one apart at most, counted", for the reason given in known bug 1; the second check above was added in exchange.

**Not verified**: the core next to a running Greta on Windows and Linux (its tests pass there in CI, with the values
recorded from Java on macOS); a real synthesizer; the branches refused (open question 4).

## Open questions / unverified

1. **How exact must the port be?** Everything above is plain arithmetic, so equality is possible, except where Java's
   `Math.sin`, `cos`, `acos`, `asin`, `atan2` and Rust's differ in the last bit. **Decided 2026-12-22**: the port is
   tested against fixtures of the probe, committed with it (all 48 recorded requests: frame numbers, masks, values), with
   masks and numbers equal and values within ±1 unit; the goldens stay as they are for the whole chain.
2. **Tolerance of the goldens**: 3000 hides nine FML. Tightening `tests/tolerances.toml` needs the maintainer's approval
   (`golden-rules`), and the boundary draw alone gives up to 1476. **Decided 2026-12-22**: unchanged, since question 1 covers more.
3. **Known bug 1**: reproduce it (the fixtures then need the start time, which they have), or number the frames by
   counting? **Decided 2026-12-22**: reproduce, as every other bug; removing it is a later, separate change.
4. **Unused branches** (trajectories, touch points, scripted rest poses, shoulder): **decided 2026-12-22**: refused with
   an error, as in stage 1, not ported blind. `replace`, interruption and cancel: stage 4, as planned.
5. **Correct the "arm noise" note** in `docs/determinisme-headless.md` and `tests/tolerances.toml` (comment only)?
   **Decided 2026-12-22**: the first is corrected; `tests/tolerances.toml` stays untouched.
6. **MODIFF_VQ config**: it has a "Body Head Noise" module (`BodyAnimationNoiseGenerator`, `bin/Modular.xml:695-696`),
   which the four minimal configs do not have. **Decided 2026-12-22**: out of scope, the Rust core replaces the minimal
   ActiveMQ path; its own contract if that config is ever ported.
7. Two body requests that overlap in time: **observed 2026-12-22** (fixtures `overlap-gestures`, `overlap-gaze`). The later
   one replaces the earlier from its second frame on, at once and with all its channels: the arms jump to its rest pose. Its first
   frame is dropped, since the earlier request's frame of that number was already sent.
8. **Unverified**: the probe's result on Linux; `Shoulder.compute` and the unused branches against real output.
