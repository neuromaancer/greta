# Contract: MODIFF_VQ (the model's action units on the face)

Status: reviewed (2026-12-23, by the maintainer; every proposal accepted)
Source: `auxiliary/MODIFF_VQ/src/greta/auxiliary/modiff_vq/MODIFF_VQFrame.java` (`M` below; class
`greta.auxiliary.modiff_vq.MODIFF_VQFrame`) and `Server.java` beside it (`S`); Modular module `bin/Modular.xml:525`.
The model: `bin/Common/Data/MODIFFVQ/RealTimePipeVQ.py` (`P`), stays Python.
Used by supported configs: MODIFF_VQ.

## Role

The MODIFF_VQ model reads the action units of the user's face and answers with those of a listening face. This module
receives them over TCP, smooths them, and gives them to a Simple AU Performer of its own, which makes face frames for
the Face Blender (`face-blender.md`).

## Inputs

| From | Mechanism | Format |
|---|---|---|
| `RealTimePipeVQ.py` | TCP; Greta **listens** on `localhost:5561` (`M:429`, `M:438`; `S:90-101`) and takes one client | one text line per frame |

**A line**: a time and 17 numbers, separated by commas: AU 1, 2, 4, 5, 6, 7, 9, 10, 12, 14, 15, 17, 20, 23, 25, 26, 45
(`M:766`, `M:782`). The model writes them with four decimals (`P:428-445`), 40 ms apart
(`bin/Common/Data/MODIFFVQ/Deps.py:225-232`), in the scale of OpenFace, 0 to 5, already damped for the mouth and the
eyebrows (`P:95-102`). Java does not divide them.

The time is read and has no effect on when the frame is played.

## Outputs

| To | Mechanism | Format |
|---|---|---|
| Simple AU Performer | `performAUAPFrame(frame, id)` (`M:1114-1124`) | the action units on both sides of the face; number `(int)(now · 25)`; id `From_AU_Parser` and a number, new for each line |
| Behavior Realizer | `addAnimation(id, now, frame number)` (`M:1118`, `M:1123`) | known bug 1 |
| the client | the text `null`, once, when it connects (`M:584-592`) | the model does not read it |

The body frames of this module are always an empty list: the head and gaze code is commented out (`M:866-919`).

## The values

For each action unit whose box is ticked (`M:830-864`):

    v = 0.05 · received + 0.95 · v before        (v = 0 when the program starts)

`v` is kept as long as the program runs, also when the client leaves (`M:74`). So a step is 63 % there after 20 frames,
0.8 s. A field that does not match `[-+ ]?\d*\.?\d+` (`M:1152-1154`), such as `1e-05`, leaves its action unit out of
that frame. The action units become FAPs as everywhere (`face-keyframe-performer.md`).

**Measured** (2026-12-22, the module's own window and a TCP client):

| Boxes | Frames |
|---|---|
| none ticked | nothing is sent |
| "Perform" only | a frame without any FAP per line |
| "Perform" and all action units | a frame per line, number = now, FAPs 3, 6–11, 16–22, 31–42 and 53–62 set, growing as above |

## Parameters

| Name | Where set | Default | Effect |
|---|---|---|---|
| address, port | window | `localhost`, 5561 | |
| Enable | window (`M:445`, `M:558-608`) | off | opens the port |
| Perform | window (`M:492`, `M:1099`) | off | sends frames |
| one box per action unit, Select All | window (`M:499`, `M:618-623`) | off | |

## Timing and threads

One thread opens the port and waits, another reads and handles each line at once (`M:566-597`). No buffer: the model's
pace is the pace of the frames. A cancel does not concern it.

## State, side effects, randomness

The smoothed values. No random draw, no file.

## Observed by

Nothing in `tests/golden`. Recorded from Java by a script, lines → face frames: `modiff` and `chain` of
`rust/crates/greta-core/tests/fixtures/ways/`.

## Known bugs, and what the port does (proposed)

| # | Bug (measured) | The port |
|---|---|---|
| 1 | The end of each frame is given in frames where the Realizer expects seconds (`M:1109`, `M:1118`), so at 25 times the clock: each frame starts and never ends. 32 frames: 32 `start`, no `end`; the Realizer's list grows by 25 a second, and the next `replace` says `stopped` for every one of them | **fixed**: the frames are not requests; nothing is registered, no feedback |
| 2 | A line with too few fields stops the reading for good (`ArrayIndexOutOfBoundsException` at `M:858`); the client can go on sending, nothing moves any more | **fixed**: the line is skipped, with a message |
| 3 | When the client leaves, the port is closed only by a click; it cannot come back | **fixed**: the core waits for the next client |
| 4 | Without a Realizer that has started, the first line ends the reading (`NullPointerException`, `M:1123`) | cannot happen |
| 5 | Numbers with an exponent are skipped | kept: the model never writes one |
| 6 | The smoothing depends on the number of lines, not on time | kept |
| 7 | When the model stops, its last face stays (`face-blender.md`) | kept |

## Rust core: result (2026-12-23)

`ways/modiff.rs` gives the faces of Java for the 60 recorded lines, each value within 1 (`tests/ways_face.rs`). A line
that does not begin with a number is skipped like one with too few fields; in Java it ends the reading as well
(`Double.parseDouble`, `M:816`). The id of the frames is `From-AU-Parser_0`, always the same: clients cut an id at
its first `_`, and read `From` with Java.

## Open questions / unverified

- Does the model itself run on a Mac, and how fast? **Unverified**: it needs PyTorch and a large audio model
  (`../step-9-by-hand.md`, 2).
- Which boxes are ticked in the experiment? The written steps (`Modiff_vq_interface_runing_steps.txt`) do not say.
  Proposed: all of them by default, with an option for a list.
