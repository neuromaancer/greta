# Contract: Lip Blender, and the way of a face frame

Status: reviewed (2026-12-22, by the maintainer; the proposed answers accepted). Rust core, stage 3.
Source: `core/MPEG4/src/greta/core/animation/mpeg4/fap/filters/LipBlender.java` (class
`greta.core.animation.mpeg4.fap.filters.LipBlender`), jar `MPEG4.jar`; Modular module `bin/Modular.xml:863`.
Used by supported configs: all five; described on the path of `minimal-headless-activemq`.
Also here: the evidence of stage 3, what the reference check cannot see, and the acceptance.

## Role

Joins the face (`face-keyframe-performer.md`) and the lips (`lip-model.md`) into the one stream of face frames that
Greta emits. It is the clock of the face: it emits on its own tick, whether anything new came or not.

## Inputs

| From | Mechanism | Notes |
|---|---|---|
| Simple AU Performer | `performFAPFrames(list, id)` | face frames, numbered 5 ahead of the clock |
| Lip Model | the lip receiver (connector `LipSourceForLipBlender`) | lip frames, up to 2 ahead |

## One tick (`:126-177`)

`now = (int)(time · 25)`.
1. **Face**: the last frame received, whatever its number (`:131-133`), so 3 to 5 frames ahead of the lips. It is
   **held** until another one comes.
2. **Lips**: the last frame with a number ≤ `now` (`:136-139`); held for 5 more frames after the last one, then none
   (`:143-147`).
3. Neither: nothing is sent. This is only the case before the first request of the session.
4. Number: `now`, or the last one sent + 1 if that is greater (`:154-157`).
5. Both: the blend, with the **lips'** id. One only: a copy of it, with its id (`:161-172`).

**The blend** (`:259-331`) starts from the face frame. `c` = lip FAP 1 / 1000 (1, 0.5 or 0 on a phoneme, in between
elsewhere):

| FAPs | Value |
|---|---|
| 3, 4, 5, 8, 9, 10, 11, 16, 17, 51, 52, 55–58, 63 | `(face + lip) / 2`, integer division (`7/6` is 1 in Java) |
| 6, 7, 12, 13, 41, 42, 53, 54, 59–62 | `(int)(face · (1 − c) + lip · c)` |
| others | the face's; lip FAP 1 is not copied |

So an expression's mouth is **halved while she speaks**, and for 5 frames after, and comes back in one step.

## The way of a frame

| Step | What happens | Where |
|---|---|---|
| 1 | Lip Blender: one frame per tick to its three performers, in connection order | `:173-175` |
| 2a | MPEG4 Animatable: passes it on (nobody is connected) and keeps it as the current face; no module of this config reads it (only `OgrePlayer` does) | `MPEG4Animatable.java:144-160`, `:179-181` |
| 2b | Frame Recorder: a line in `output/headless/faps.tsv` | `core/MPEG4/…/file/FrameRecorder.java` |
| 2c | ActiveMQ FAP Sender: one message per frame | `activemq-fap-sender.md` |

## Timing and threads

One thread (`:101-113`): tick, then sleep 40 ms. The period is longer than 40 ms, so **frame numbers are skipped**: in
the goldens about one step in five is 2; live on this Mac, 82 steps of 2 and one of 3 out of 948 (interval between
messages: median 43.5 ms, 95 % under 45.9 ms, longest 106 ms).

**Between requests the frames go on**, at the same rate, for ever, with the last request's id:
- after the end of the lips, the last face frame: all AUs at 0 after a face, or no channel set once a boundary `frown`
  or `neutral` (empty keyframes) has cleared them;
- after 07 with a head boundary, the eyes and lids of its `look_down` (FAP 19 = 603, 25 = 64,240): she looks down
  through the pause and the first 3 frames of the next request;
- a request without face and speech (10-rire) changes nothing, not even the id.

Cancel (`:196-204`) drops the face frames of an id, not its lips: stage 4.

## State, side effects, randomness

Last face, last lips, last number sent, for the session. No random draw, no output. The thread starts with the module
and cannot be stopped (`finalize` sets the flag to false, `:208`). `computeAndSend` and `popLatestFrame` (`:212-257`)
are never called.

## Evidence (2026-12-22)

- **Probe**: Greta's own Realizer, Face Keyframe Performer, Simple AU Performer, Lip Model and the blend above, on the
  45 recorded requests with audio (15 FML, 3 passes each; `rust/crates/greta-core/tests/fixtures/java/`), with a clock
  it controls. Not committed; it becomes the recorder of the fixtures.
- **Against the goldens**: rule "golden frame f = blend of face frame f + 3 to f + 5 (or the last one, or the one before
  it) and lip frame f", one shift of 0 or 1 frame per FML, best of the 3 passes, **every channel within 1 unit**. 1,630
  golden frames:
  - 9 are not explained, all among frames 0 to 2 (01, 04, 08, 09, 11, 15), where the previous request's face may still
    be held: that face is not in the golden, so this cause is **unverified**;
  - in 16-hochement FAP 23 and 24 are at 121,500 in every frame, the eyes of 15, recorded just before; its other
    channels are explained;
  - 12-deux-phrases: each of its two sentences may start one frame apart (rounding).
- **Lead of the face**, in the 249 frames where only one lead fits: 4 frames 158 times, 5 frames 80, 3 frames 11.
- **Live capture**: Greta on this Mac with replayed TTS, requests 15, 16, 07, 05, 07, 12, 10, 02: 949 messages. All
  carried a request's id.

## Observed by

FAP streams of `tests/golden/*/faps.npz`, all but 10 (no frame). What the check compares (`tests/tolerances.toml`):
frames during the audio only, values within 150 on 90 % of them, ±1 frame, 80 % of the frames found, FAP 23–26 not
looked at. **What it cannot see**, measured by changing the goldens and comparing them with themselves:

| Change | Result |
|---|---|
| no lips and no face at all (all values 0) | fails in all 15 |
| lips kept, everything else of the face at 0 | **passes in 12**, fails only in 07, 08, 09 |
| the whole stream 3 frames (120 ms) late | **passes in 03, 05 and 13** |

Few channels exceed 150: the lower lip (FAP 5, 10, 11, up to 496) everywhere, some others in some FML. The goldens alone
cannot accept the port, as for the body.

## Known bugs (kept by the port unless said)

1. `7/6 * face` is integer arithmetic: the mouth is weighted 1, not 7/6 (`:323`).
2. The face is taken 3 to 5 frames early (120 to 200 ms), depending on the phase of two threads.
3. Frame numbers are skipped, because the sleep does not subtract the time of the work.

## Acceptance of stage 3 (decided 2026-12-22)

1. **Fixtures recorded from Java** (probe): AU keyframes, face frames and lip frames of the 45 requests and of the two
   sweeps (`behavior-realizer-face.md` Q3, `lip-model.md` Q1): same numbers, same channels set, values within 1 unit.
2. **Reference check**, unchanged (`tests/reference.py`, tolerances and goldens as they are), on the Rust frames of the
   16 FML.
3. **Next to a running Java**, 5 passes of the 16 FML: every Java frame, from the request's 4th on, is the blend of
   Rust's lip frame and Rust's face frame 3 to 5 later (or held), within 1 unit on every channel, with one shift of at
   most 1 frame per sentence. Left out, and counted: the channels that a draw of the Planner moves (07) and those held
   from the request before.
4. **Clock**: the Rust frames have no gap and no number twice, and their delay spreads at most 10 ms more than Java's.

## Open questions / unverified

1. The Rust blender's clock. **Decided 2026-12-22**: one frame every 40 ms without gaps (bug 3 not reproduced: a skipped
   frame is never wanted, and the reference check accepts both), and a fixed lead of **4** frames, the most frequent in
   the goldens.
2. Idle frames between requests: **decided 2026-12-22**: the same (25 per second, last face, last id), on the shadow
   topic; nothing before the first request.
3. Bugs 1 and 2 (lead of the face): **decided 2026-12-22**: reproduce; the goldens contain them.
4. The current face of the MPEG4 Animatable, the Frame Recorder, the SEMAINE command messages and the dump on standard
   output: **decided 2026-12-22**: not ported, as in stage 2.
5. **Unverified**: requests that overlap on face or lips; Windows and Linux.
