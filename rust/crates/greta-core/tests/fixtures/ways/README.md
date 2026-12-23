# Fixtures of the ways in (step 9): what Greta's own classes do for the turn manager's documents and a model's faces

`WaysProbe.java` runs Greta's Behavior Planner, Behavior Realizer and `AnimationKeyframePerformer` outside Greta, with
the clock, the environment and the sessions of `../body/BodyProbe.java`, and gives them documents the way
`TurnManagementModel.load` does: the `<bml>` part counts as signals too (contract
`docs/rust-port/contracts/fml-with-bml.md`). One JVM per part. Never edited by hand; record again and say why in the
commit message:

    JAVA_HOME=<JDK 8> uv run python rust/crates/greta-core/tests/fixtures/ways/record.py [part…]

Recorded 2026-12-23 on macOS (arm64) with Corretto 1.8.0_514. Recording twice gives identical files. The result on
Linux and Windows is **unverified**. `modiff`, `chain` and `saccades` open the window of a module, so they need a
display.

## The voice

There is no TTS: everything between two markers takes a second, and the sound is silence. The phonemes are the three
pauses of 0.1 s that `AzureTTS` gives a speech without any (`AzureTTS.java:410-418`), the empty one of `silence.xml`
included. They matter: a request with a single keyframe would not reach the body at all
(`AnimationKeyframePerformer.java:152-155`), and she would go on waving while she is silent.

## Sessions

`<session>.kf` and `<session>.bap`, formats as in `../body/README.md`.

| Session | Requests | Frames | Content |
|---|---|---|---|
| `nods` | 5 | 26, 39, 51; 16 + 25 | the three nods of the turn manager (`bin/Examples/DemoEN/backchannel`), one after the other; then the long one, and the short one 0.6 s later, over it |
| `turnshift` | 3 | 26 + 12 + 64 | `wave.xml`, a sentence of 2 s with a gesture; 1 s later `silence.xml`, `replace` with HALT, as `triggerHaltInterruption` does; 0.5 s after that `wave.xml` again, `append` |

- `wave.xml` has no boundary, since the planner draws a movement of the head for each. It may leave the gesture out by
  chance as well; `record.py` then says so.
- `silence.xml` is the document of `TurnManagementModel.java:490-500`.

## `documents.tsv`

Of the 15 documents that the turn manager plays, what the planner hands on to the realizer: `<file>`, then
`head <id> <lexeme> <start> <end>` for a head of the BML (those that the planner draws itself are left out), or
`speech <id>`. Each speech is there twice, known bug 1 of the contract, which the port does not have.

## The face of a model

The module of MODIFF_VQ (`MODIFF_VQFrame`, every box ticked, no port opened), its Simple AU Performer and the
`FaceBlender`, with the clock, the environment and the stream of `../face/FaceProbe.java` (contracts `modiff-vq.md` and
`face-blender.md`). The lines are made up by `record.py`, in the form of `RealTimePipeVQ.py`: a time and 17 units.

- `modiff.lines`, `modiff.fap`: 60 lines, one per frame, and the frame that the module makes of each. In twelve of the
  first forty lines a field is one that the model never writes: with an exponent, a sign or a space, empty, `nan`, `5.`,
  a number beyond the range.
- `blend.tsv`: 200 pairs of random faces, with values on both sides, on one, on none: `<face 1>`, `<face 2>`, `<what
  FaceBlender.blend makes of them>`, each `<fap>=<value> …`.
- `chain.lines`: `<frame> <line>`, 30 lines at irregular distances, up to 8 frames, some two in one frame.
  `chain.keys`, `chain.bml` and `chain.fap`, formats as in `../face/README.md`, `-` for the ids of the model: these
  lines over a smile (`joy`) and, a second later, `07-2`; the model begins 0.8 s before the smile and is silent before
  the sentence is over. Java's two blenders, each with a thread and a clock of its own, tick here one after the other,
  so that both see the same frame.

## OpenFace

- `openface.messages`: a header and 25 frames, twice, the second header with its columns in another order; made up by
  `record.py` in the form that Greta reads, since there is no OpenFace on this machine. One frame is not successful,
  some numbers have many digits or an exponent.
- `openface.lines`: the line that `OpenFaceFrame` sends to a model for each of the 50 frames (contract
  `openface-reader.md`).

## Microsaccades

`saccades.keys` and `saccades.fap`, formats as in `../face/README.md`: 32 movements, `<direction>-<degrees>`, every
direction by 1 to 4 degrees (contract `idle-movements.md`). The signals are what `MicrosaccadeFrame` sent by itself,
with draws that `WaysProbe` gave it. Two things are not as in Greta: each movement is realized with `blend` instead of
`append`, 300 to 499 ms after the one before, since that is what the port does; and the frames are those of the face
performer, 4 frames ahead of the clock as in `stream`, without the lip blender behind it: none where nothing moves.
