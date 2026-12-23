# Contract: Face Blender (the listening face and the face of a request)

Status: reviewed (2026-12-23, by the maintainer; every proposal accepted)
Source: `core/MPEG4/src/greta/core/animation/mpeg4/fap/filters/FaceBlender.java` (`F` below; class
`greta.core.animation.mpeg4.fap.filters.FaceBlender`), jar `MPEG4.jar`; Modular module `bin/Modular.xml:859`,
connector `FaceSourceForFaceBlender` (`:1667`).
Used by supported configs: MODIFF_VQ.

## Role

Joins two streams of face frames into one, before the Lip Blender adds the lips (`lip-blender.md`).

## Inputs

| Stream | From | Mechanism |
|---|---|---|
| face 1 | MODIFF_VQ, through its Simple AU Performer | `performFAPFrame(s)` (`F:159-173`) |
| face 2 | Face Keyframe Performer (the requests), through the other one | the second receiver (`F:73-88`, `setFace2Source`, `F:380-382`) |

## Outputs

To the Lip Blender, one frame per tick: the blend, with the id of face 1; or a copy of the only face there is, with
its own id; nothing before the first frame of either (`F:132-154`). Number: now, or the last one sent + 1 if that is
greater (`F:136-139`).

## One tick (`F:115-157`)

Every 40 ms and the time of the tick itself (`F:94-105`), on a thread of its own:

1. **Face 1**: the last frame received, whatever its number, held for ever.
2. **Face 2**: the last frame that is due, in order. It is held for 5 more frames when nothing follows, then dropped.
3. The blend, if both are there.

**The blend** (`F:239-376`) starts from face 1. These FAPs come from both, all others from face 1 alone:

| FAPs | Value |
|---|---|
| 14, 15, 18, 23–40, 43–50, 64–68 | not in face 2: face 1's. Not in face 1: face 2's. In both: `(int)(face1 · 0.5 + face2 · 0.5)` |
| 19–22 (eyelids) | the same, but in both: the greater one |

So with MODIFF_VQ on (FAPs 1–13, 16, 17, 41, 42 and 51–63 are face 1's), **the jaw and mouth of a request's face are not
seen**, and its eyebrows count for half.

**Measured** (2026-12-22): eyelid 19 at 500 from face 2 → 500; FAP 37 at 39 and 90 → 64; FAP 48 only in face 2 → copied;
FAP 3 at 44 in face 1 → 44. The face is MODIFF_VQ's alone 14 frames after the last frame of face 2. After the last line
of the model: its last face, about 24 frames a second, for as long as it was watched.

## Parameters

None in the configuration (`blendingDelay` is 0, `F:44`).

## Cancel

`cancelFAPFramesById` drops the frames of face 1 with that id, and passes the cancel on (`F:176-184`). The receiver of
face 2 has no such method (`F:73-88`): the frames of a cancelled request that were already sent stay in its list and
are played, at most the few that the Face Keyframe Performer sends ahead (5 frames, `lip-blender.md`).

## State, side effects, randomness

The last frame of each stream, the waiting frames of face 2, the last number. No random draw.

## Observed by

Nothing in `tests/golden`: `minimal-headless-activemq` has no Face Blender. Recorded from Java by a script: `blend`
(200 pairs of faces) and `chain` (a model, two requests, both blenders) of
`rust/crates/greta-core/tests/fixtures/ways/`.

## Known bugs, and what the port does (proposed)

| # | Bug | The port |
|---|---|---|
| 1 | Two ticks in a row, here and in the Lip Blender, each with its own clock: a frame can wait up to 40 ms more | **one tick** for both: the core has one clock for the face. At most one frame earlier than Java |
| 2 | Face 1 is held for ever, also when the model has stopped | kept: the Lip Blender holds the last face in the same way today. The core says that the model has left |
| 3 | A cancel does not reach face 2 | the core cancels before frames are made; nothing to reproduce |
| 4 | `finalize` does not end the thread (`F:187-190`); `computeAndSend` and `popLatestFrame` are never called | not reproduced |

Without MODIFF_VQ asked for, the core has no Face Blender and its face stays what the goldens say. In Java, face 2
alone passes through as a copy, numbered now instead of 5 ahead.

## Rust core: result (2026-12-23)

`face/blender.rs` gives the 200 blended faces of Java exactly, and the chain with the Lip Blender frame by frame, each
value within 1 (`tests/ways_face.rs`).

Behind a Face Blender the face of a request comes with the lips of its time; without one, the Lip Blender shows it about
4 frames ahead (`lip-blender.md`). In Java the blender is there from the start. The core has one from the first line of
the model on: if that comes while the face of a request is moving, this face stands still for 4 frames, once, and then
goes on.

## Open questions / unverified

- The two blenders were recorded as one chain with one clock. How far Java's own two threads drift apart in a running
  Greta was not measured.
