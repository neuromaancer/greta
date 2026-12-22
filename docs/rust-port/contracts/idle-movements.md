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
| 1 | The queue above | **fixed**: a movement is placed now (`blend`), never in the queue. It overlaps the end of the one before |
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

Nothing in `tests/golden`. Microsaccade: to be recorded from Java with a given direction and angle.
