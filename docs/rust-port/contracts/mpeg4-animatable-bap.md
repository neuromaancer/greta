# Contract: MPEG4 Animatable (BAP side) and the way of a body frame

Status: reviewed (2026-12-22, by the maintainer; the proposed answers accepted). Rust core, stage 2.
Source: `core/MPEG4/src/greta/core/animation/mpeg4/MPEG4Animatable.java` (class
`greta.core.animation.mpeg4.MPEG4Animatable`), `bap/` beside it, and
`core/Util/src/greta/core/util/animationparameters/APFrameList.java`; jars `MPEG4.jar`, `Util.jar`; Modular module
`bin/Modular.xml:781-795`.
Used by supported configs: all five; described on the path of `minimal-headless-activemq`.
The FAP side comes with stage 3. The wire format is in `activemq-bap-sender.md` and is not repeated here.

## Role

The agent in Greta's scene. On the body path of this config it is a **side branch**: it keeps the agent's current body
pose, which only the gaze generator reads. The frames reach the topic without it.

## The way of a frame

| Step | What happens | Where |
|---|---|---|
| 1 | The body performer makes all frames of a request and stores them by number | `animation-keyframe-performer.md` |
| 2 | Its thread takes one frame when it is due and calls its performers in connection order, each with its own list but **the same `BAPFrame` object** | `BodyAnimationBapBlender.java:122-132` |
| 3a | MPEG4 Animatable: keeps it (below) | `MPEG4Animatable.java:163-167` |
| 3b | Frame Recorder: one line in `output/headless/baps.tsv`, flushed at once (request id, frame number, mask, values) | `core/MPEG4/.../file/FrameRecorder.java:98-105`, `:156-178` |
| 3c | ActiveMQ BAP Sender: one message on topic `BAP` | `BAPSender.java:54-79` |

- **Numbering**: Greta's absolute frame number, `(int)(t · 25 + 0.5)`, set in step 1 and never changed after.
- **Masks**: a channel is set when one of the joints of the frame writes to it, even with the value 0
  (`BAP.java:55-57`). A frame has 296 channels; slot 0 (`null_bap`) may be set in memory but is never written: the text
  starts at slot 1 (`AnimationParametersFrame.java:113-129`), so 295 mask entries. A frame without any channel is sent,
  with an all-zero mask line and only its number on the value line: the frames before the first key pose (frame 0 in
  all goldens, 0 and 1 in 07 and 15, up to the boundary head in 02, 08, 12 and 14), and all frames of 06, 09, 10, 13.
- **Chunking**: one frame per call, so one per message and one per recorded line.
- **Threads**: 2 and 3 run on the performer's thread. A performer that blocks delays the others and the next frames; a
  late frame is not lost, frames due meanwhile leave together.

## Inputs

| From | Mechanism | Notes |
|---|---|---|
| Animation Keyframe Performer | `performBAPFrames(frames, requestId)` | first of its three performers |
| Gaze generator | `getCurrentBAPFrame()` (`:175-177`) | on the Realizer's thread |
| Cancel | `cancelBAPFramesById` (`:169-173`) | stage 4 |

## Outputs

| To | Mechanism | Notes |
|---|---|---|
| Its own BAP performers | passes the frames on unchanged (`:164`, `BAPFrameEmitterImpl.java:52-56`) | none is connected in this config |
| Gaze generator | the current frame | the neck channels only (`behavior-realizer-body.md`) |

## The current frame (`APFrameList.java`)

- One frame, number 0 and empty at the start, is kept for the whole session and is the agent's current pose
  (`:46-52`; `MPEG4Animatable.java:98-100`).
- A new frame is inserted by number; with the same number as one in the list it is blended into it, channel by channel
  where its mask is set; **with a smaller number than the current one it is ignored** (`:58-78`, `:94-101`).
- On each new frame and each reading, every frame up to `(int)(now · 25)` is blended into the current one and dropped
  (`:103-131`, `:138-140`).

So a channel once set keeps its last value for the session: after a gesture the arms stay at their last values here, and
the neck is the last head pose sent, normally zero (heads end at rest). The gaze sees a turned neck only when it is
planned during a head movement.

## Parameters

| Name | Where set | Value | Effect |
|---|---|---|---|
| position, orientation, scale | config | 0, identity, 1 | the orientation enters the gaze's reading of the neck (`GazeKeyframeGenerator.java:332-336`) |

## State, side effects, randomness

The current frame, for the session. No random draw, no file. Reads the clock at each call.

## Observed by

`tests/golden/*/baps.npz` have the frames of step 3c, read from the topic by the Python client (`tests/record.py:23`),
not the Animatable. Its only effect on them is the start of a gaze's head (0.05 s, `headLatency`) in 07 and 15: about
one frame, inside the tolerance.

`tests/reference.py` compares values and the frame count, **not masks** (`animation-keyframe-performer.md`, "Observed
by").

## Known bugs (kept by the port)

1. The same mutable frame object goes to all performers. Harmless here: none changes a received frame, except the
   Animatable when two frames have the same number, which the performer never sends.
2. Late frames are ignored by the Animatable but still recorded and published.

## Rust core, stage 2: result

Only the neck of the frame being shown is kept (`Neck`, `rust/crates/greta-core/src/body/mod.rs`), and a gaze reads it
when its request comes. Checked on overlapping requests recorded from Java (`tests/body.rs`, `tests/service.rs`), and by
07 and 15 next to a running Greta, where the neck is at rest (`animation-keyframe-performer.md`, "Rust core, stage 2:
result").

## Open questions / unverified

1. **Does the Rust core need an Animatable?** **Decided 2026-12-22**: only the current neck pose, as internal state of the body
   part, for the gaze. No scene, no position, until gazes with a target are ported.
2. `activemq-bap-sender.md` said that masks are compared and that the values have noise: **corrected 2026-12-22**.
3. **Is the Frame Recorder needed?** **Decided 2026-12-22**: no. The goldens and the reference tests read the topic, no test reads
   `output/headless/baps.tsv`.
