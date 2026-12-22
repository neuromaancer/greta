# Contract: Behavior Realizer, face, eyes and phonemes

Status: reviewed (2026-12-22, by the maintainer; the proposed answers accepted). Rust core, stage 3.
Source: `core/BehaviorRealizer/src/greta/core/behaviorrealizer/` (class `greta.core.behaviorrealizer.Realizer`, jar
`BehaviorRealizer.jar`) with the signals and libraries of `core/Signals/src/greta/core/` (`Signals.jar`); phonemes from
`auxiliary/TTS/AzureTTS/src/greta/auxiliary/tts/azuretts/` (`AzureTTS.jar`).
Used by supported configs: all five; described here on the path of `minimal-headless-activemq`.

Third part of the Realizer: `behavior-realizer-timing.md` has the start time, the audio and each modality's extent,
`behavior-realizer-body.md` the body's values; this one has the **values** of the face and eyes, and the phonemes. What
is done with them: `face-keyframe-performer.md`, `lip-model.md`, `lip-blender.md` (also the evidence of stage 3).

Short names: `B/` = `…/behaviorrealizer/keyframegenerator/`, `S/` = `core/Signals/src/greta/core/`. "Probe", "live
capture": the runs described in `lip-blender.md`, "Evidence".

## Role

Turns face and gaze signals into `AUKeyFrame`s (one set of action units, AU, on one 40 ms frame) and each speech into a
`PhonemSequence`. They leave in the same list as the body's keyframes, to every performer.

## Inputs

| From | Type | Notes |
|---|---|---|
| Behavior Planner | `FaceSignal`, `GazeSignal`, start and end given | the planner's gazes have no target, direction FRONT, angle 0 |
| Speech synthesis | phonemes: type and duration | made from the viseme events, below |
| `FACELIBRARY` (`facelibrary.xml`, `default.ini:30`) | reference → AUs with intensity and side | read when the character is loaded |

## From a reference to action units

`S/repositories/SignalFiller.java:61-71`: the expression of the library named by the signal's reference, upper and lower
case alike (`Definition.java:80-85`), one AU item per entry. **No entry: a message on standard output, and the face
keeps no AU but is still scheduled**, so its keyframes exist, are empty, and count for the end of the request.

Of the 127 face and gaze names of `lexicon_Camille.xml`, **52 have no entry** (41 faces, 11 gazes; counted 2026-12-22
from the parsed file; `faceexp=neutral` is given to a face and to a gaze, `faceexp=panic_fear_signal_6` to a gesture
only, so it is not counted).
Two matter for the tests:
- `faceexp=frown`, the face boundary the Planner may draw at the end of each sentence: no entry (the library only has
  `Eyebrows_Frown`, `:289`); its alternative `faceexp=neutral` (`:400`) is an empty expression. So **neither face
  boundary moves the face**: they only add empty keyframes.
- `faceexp=raise_eyebrows` (intention `boundary-HH`) and `gaze=look_at`: no entry either.

## Times of a face (`S/signals/FaceSignal.java:155-324`)

I = intensity limited to 0..1, T = TMP mapped from 0..1 to 3..1 (`:138-144`). With start and end given:

| | attack | decay | sustain |
|---|---|---|---|
| normal | start + 0.2·I·T | attack + 0.1·I·T | end − 0.2·I·T |
| `0.5·I·T` longer than the signal (`:206-210`) | start + 0.4·d | attack + 0.2·d | = decay |

The planner's 0.5 s boundaries are in the second case. The other branches (markers given by the BML) are not reached by
the planner. Every one of the 56 face and gaze signals of the recorded requests is scheduled (probe). The block
`:327-579`, with its "I cannot schedule the expression", is commented out.

## Keyframes of the face (`B/FaceKeyframeGenerator.java`)

1. If the request has a face, the eyes' keyframes already made are taken out of the list, blended together, and the
   empty ones dropped (`findExistingAU`, `:46-60`, called at `Realizer.java:166`).
2. For each face, 5 frames, scale × the signal's intensity × the AU's: start 0, attack 1.0, decay 0.9, sustain 0.9, end
   0; if attack and decay are the same time, 0.95 for the middle three (`:67-76`). Frame number `(int)(time · 25)`
   (`:95`). Value of an AU: `(int)(value · 1000)` (`S/repositories/AUAPFrame.java`).
3. They are blended into what is there with `AUAPFrameInterpolator.blendSegment` (`face-keyframe-performer.md`): where
   segments overlap, the **greatest** value of each AU wins, and each has keyframes at the other's times.
4. One `AUKeyFrame` per resulting frame, at `number · 0.04` s (`:79-85`): the time is **rounded down to the frame**.

## Keyframes of the eyes (`B/GazeKeyframeGenerator.java:872-1391`)

For a gaze without target, FRONT, angle 0 (`:959-1027`), the only one the planner makes here:
- **with an entry in the face library** (`gaze=look_down`, 07: AU64 0.5 and AU43 0.2; `gaze=look_left`, 15: AU61 1.0):
  frames at start, ready, relax and end (thirds, `S/signals/GazeSignal.java:220-222`). The scale of each is **its own
  time in seconds** (`:976-979`; the argument is the scale, and Java passes the marker's value) × the intensities. The
  value grows with time, is not limited to 1, and is not brought back to 0 at the end;
- **without an entry** (`gaze=look_at` and others): two keyframes at the gaze's end with AU 61–64 at 0, left eye then
  right eye (`:1021-1022`, `:1439-1448`).

Measured: in 07, FAP 25/26 end at 64,240 = 40,000 · 0.5 · 3.212 s in the probe, and at 63,440 in the golden, which stops
one frame earlier; in 15, FAP 23/24 = 121,500 in both, twice the full turn of the eyes to the left (60,000 · 2.025 s).

A gaze with a target needs the scene's geometry: refused since stage 1.

## Phonemes of a speech

`AzureTTS.java:370-396`: one phoneme per viseme event, from the event to the next one in time order, the last one to the
end of the audio (`trimUnprocessedEventsBuffer`, `:595-640`). Fewer than 3: pauses of `0.1f` s are added (`:410-418`).

| Viseme | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 | 12 | 13 | 14 | 15 | 16 | 17 | 18 | 19 | 20 | 21 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Type | pause | a1 | a | o | e | e | y | w | o | a | o | a | a | r | l | s | SS | th | f | d | k | p |

(`AzureTTSConstants.java:57-81`, then the IPA map of `core/BehaviorRealizer/…/ClientPhoneme.java`; 12 is `h`, turned
into `a` at `AzureTTS.java:386-388`.) So `b`, `m` and `p` are all `p`; there is no `u`, `i`, `t`, `v`…

The last viseme of the recorded sentences comes **after** the end of the audio: in all 16 the last pause has a negative
duration (−0.05 s in 07). It is kept.

`B/SpeechKeyframeGenerator.java:42-72`: `PhonemSequence` with id `<speech>_phonems`, at the speech's start. A laugh
gives a `LaughPhonemSequence`, which the Lip Model does not read: **a laugh moves neither lips nor face** (10-rire).

## Order (`Realizer.java:148-201`)

Body keyframes; sort by time; eyes; face; sort again; shift by the start time. The sort is stable.

## Outputs

| To | Content |
|---|---|
| Face Keyframe Performer | the `AUKeyFrame`s of the list |
| Lip Model | the `PhonemSequence`s of the list |

## State, side effects, randomness

- No random draw. Across requests: the eyes' rest position (read by the branches with a target only).
- Prints the reference that has no entry, one line per phoneme, and the eyes' keyframes.

## Observed by

FAP streams of `tests/golden/*/faps.npz`: only 07, 08 and 09 see the face at all (`lip-blender.md`, "Observed by").

## Known bugs (kept by the port)

1. The eyes' intensity is the time in seconds. A `look_down` late in a long sentence turns the eyes and closes the lids
   more than one at the start; beyond 1 s, more than the maximum.
2. The eyes are never brought back (`end` has the greatest value). They let go only when a later request has a face
   keyframe: 16-hochement, recorded after 15, looks to the left from its first frame to its last (golden).
3. `faceexp=frown` and 51 other names of Camille's lexicon are missing from the face library.
4. `AUItem` limits an intensity to 0..1, then overwrites it with the value it was given
   (`S/repositories/AUItem.java:93-98`, `:105-110`).

## Open questions / unverified

1. Bugs 1 and 2 are visible. Reproduce or fix in Rust, as for the unknown torso in stage 2? **Decided 2026-12-22**:
   reproduce. The golden of 07 has the eyelids of bug 1 (595; tolerance 150), so a fix fails the reference test until 07
   is recorded again, and that is the maintainer's decision. To fix once the Rust core has replaced Java, as its own
   change.
2. Bug 3: **decided 2026-12-22**: same as Java (no AU), with one log line per request that names the missing expression.
3. Check of the port: AU keyframes (frame, AUs, values) equal to those of Greta's own realizer, on the 45 recorded
   requests with audio, plus a sweep over every face and gaze name of Camille's lexicon. **Decided 2026-12-22**.
4. **Unverified**: BML with inner markers for a face (attack, decay…); the port refuses them, like the unused branches
   of the body.
