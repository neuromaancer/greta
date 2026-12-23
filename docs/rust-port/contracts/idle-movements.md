# Contract: Microsaccade and Body Head Noise (movements without a reason)

Status: reviewed (2026-12-23, by the maintainer; every proposal accepted)
Source: `auxiliary/Microsaccade/src/greta/auxiliary/Microsaccade/MicrosaccadeFrame.java` (`I` below), Modular module
`bin/Modular.xml:1207`, connector `SignalEmitterToSignalPerformer` (`:1607`);
`core/BodyAnimationPerformer/src/greta/core/animation/performer/BodyAnimationNoiseGenerator.java` (`N`), Modular module
`bin/Modular.xml:695`.
Used by supported configs: MODIFF_VQ.

## Microsaccade

**Role**: small movements of the eyes, so that the agent does not stare. Off until its box is ticked (`I:35`,
`I:181-189`).

**Output**: every 300 to 499 ms (`I:120-121`) one gaze signal to the Behavior Realizer, not through the Planner
(`I:95-116`): a random direction among eight, an angle that goes 1, 2, 3, 4, 4, 3, 2, 1 degrees and again (`I:80-93`),
as a gaze shift. Id `idle_Microsaccard` and a number, mode `append`. No feedback: the id contains `idle`.

**Randomness**: two draws per movement, the direction and the pause; no test fixes them.

**Threads**: one, from the start; while it is off it turns without a pause (`I:77-78`) and keeps a processor busy.

**Measured** (2026-12-22, with Greta's own Realizer): each movement lasts 0.5 s, face keyframes only.

| After | Movements sent | The last one is placed |
|---|---|---|
| 8 s | 20 | 1.9 s in the future |
| 20 s | 49 | 4.9 s in the future |

`append` means "after everything that is already placed" (`Realizer.java:188-189`), and a movement is longer than the
pause before the next. So the movements fall behind by a quarter of a second each second, and **everything that is
appended after them too**: a request appended after those 20 s began 5.0 s late. The counsellor's sentences are
appended, all but the first of an answer, and so is the end mark that makes DeepGram listen again. A `replace` starts
over.

### Known bugs, and what the port does (proposed)

| # | Bug | The port |
|---|---|---|
| 1 | The queue above | **fixed**: a movement is placed now (`blend`), never in the queue. It overlaps the end of the one before, and is blended with nothing else: see the result below |
| 2 | The busy thread | not reproduced |

Off by default, as in Java.

## Body Head Noise

**Role**: small movements of head, torso and legs. Each second it makes 25 body frames ahead, to MPEG4 Animatable
(`N:351-365`).

All three parts are off at the start (`N:61-63`), and in this configuration nothing switches them on but its window:
`bin/Modular.xml` has the parameters commented out.

**Measured** (2026-12-22):

| Case | Frames |
|---|---|
| off, on macOS (the file `BehaviorRealizer\AnimationLexicon\noise.xml` is not found, `N:69-70`) | 25 a second, empty |
| off, with the file, as on Windows | 25 a second; zeros on the root, `vl5`, hips, knees and ankles |
| head and torso on | small values on `vc2`, `vc3`, `vc5`, `vt3`, `vt9`, `vl3` |

**Proposed: not ported.** With the parts off there is nothing to see. What the zeros do to a body that moves its legs
was not looked at: no request of this configuration moves them (**unverified**).

## Observed by

Nothing in `tests/golden`. Microsaccade: `rust/crates/greta-core/tests/fixtures/ways/saccades.*`, what Java's module
sends when its draws are given, and what the realizer and the face performer make of it.

## Rust core: result (2026-12-23)

`greta-core --microsaccades`. Code: `ways/saccades.rs` (when, and where to), `face/keys.rs` (`glance`), `face/mod.rs`.

- The keyframes of the 8 directions by 1 to 4 degrees are Java's (`GazeKeyframeGenerator.java:872-1391`): the eyes begin
  at 0, are there after 0.4 s and stay. So are the frames of 32 movements that go over into each other, within 1.
- A movement is no request: it has no feedback, and the frames keep the id of the last request, or have
  `idle-Microsaccard` before the first one.
- After 20 s of them a sentence with `append` begins at once.
- **Apart from the requests.** Blended into the keyframes of a request, as `blend` does in Java, a movement changes more
  than the eyes: the model's listening face is shown by half as soon as a request is there instead of from its first
  face on. So the movements have a timeline of their own, and what they give is added to the frame: beside them a smile
  and the model's face are the same to the last unit, and a gaze is off by no more than the 4 degrees.
- After a gaze the eyes stay where it left them, as without microsaccades, and move around that. In Java the next
  movement takes them back.
- When the program was held up, the movements that were missed are left out.
- Two runs with the same `GRETA_CORE_SEED` have the same directions and pauses. They do not change the draws of the
  planner and the turn manager.
