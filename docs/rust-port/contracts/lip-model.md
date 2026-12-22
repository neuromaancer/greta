# Contract: Lip Model

Status: reviewed (2026-12-22, by the maintainer; the proposed answers accepted). Rust core, stage 3.
Source: `core/LipModel/src/greta/core/animation/lipmodel/` (class `greta.core.animation.lipmodel.LipModel`), jar
`LipModel.jar`; Modular module `bin/Modular.xml:707`, lib `greta_lip_model`.
Used by supported configs: all five; described on the path of `minimal-headless-activemq` ("Lips").

Short names: `C:` = `CalculationCoarticulation.java`, `V:` = `Viseme.java`, `L:` = `LipModel.java`, `I:` =
`InterpolationLip.java`. "Probe", "goldens": `lip-blender.md`, "Evidence".

## Role

Turns the phonemes of a speech into lip frames (FAP), one per 40 ms, with coarticulation: the shape of a phoneme depends
on its neighbours. Everything is computed when the request arrives; a thread hands the frames out in time.

## Inputs

| From | Mechanism | Notes |
|---|---|---|
| Behavior Realizer | `performKeyframes(list, requestId, mode)` | only `PhonemSequence`; laughs are ignored (`L:90-91`) |
| `LIP_DATA` | `BehaviorRealizer/LipModel/LipData.xml` | per phoneme and neighbour, 7 channels with `middle`, `apex`, `apextime` |

The data has every phoneme type but `c`, `h` and `q`, which the Azure visemes never give. A vowel has targets for all
consonants and the pause; a consonant or a pause only for the vowels a, e, i, o, u, y: with a pause as its neighbour it
has none. As a neighbour, `a1` is looked up as `a`, `e1` and `E1` as `e`, and so on (`L:457-520`).

## Outputs

Lip Blender, `performFAPFrame(frame, requestId)`: number `(int)(start · 25) + i` (`L:110`, `:224`), 29 FAPs set: FAP 1
and 28 of the lips and the jaw. Then three frames with only FAP 1, at 0 (`L:284-294`).

## From phonemes to frames

**1. Padding** (`L:95-104`), in the signal's own list: a pause of 0 s in front if the first is no pause; pauses of 0.04
s behind until the last two are pauses.

**2. Neighbours** (`FindPrePhonemeAndSucPhoneme.java`): the *logical* neighbours of a vowel are the nearest phonemes on
each side that are no vowel; those of a consonant or pause, the nearest vowel or pause. The *physical* ones are at index
± 1.

**3. Targets and times** (`V:124-454`), 8 channels; the 8th is LLO again and only gives the times of FAP 1:

| Channel | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 |
|---|---|---|---|---|---|---|---|---|
| Meaning | upper lip opening | lower lip opening | jaw | lip width | upper protrusion | lower protrusion | corners | as 1 |
| `LipData` name | ULO | LLO | JAW | LW | ULP | LLP | CR | LLO |
| Weight (CAMILLE) | 15 | 70 | 7 | 40 | 30 | 30 | 1 | 70 |

- A vowel has 3 points per channel and side (previous, next): `middle, apex, middle` × weight; a consonant or pause 1:
  `apex` × weight. The first phoneme has only the next side, the last only the previous one; no data: 0.
- Apex time = mean of the two sides' `apextime` (or the only one) × duration; a vowel's first point is at half of it,
  its third halfway from the apex to the end. No data: time 0. All plus the phoneme's begin, in single precision.

**4. Coarticulation** (all but the last phoneme, `L:190-205`). With `f` = (own time − time of the physical previous) /
(time of the physical next − time of the physical previous), per channel and point; *strong* 4.5, *mild* 3.5; `A(b, f)`
goes from 0 to 1 early, `CO(b, f)` from 1 to 0 late (`C:240-262`).

*Pause*: zeros. *Vowel* (`C:89-238`), with R = {`tS`, `SS`, `q`, `w`}, B = bilabial, D = labiodental:

| Channels | Marked neighbours | Next marked, previous not | Previous marked | Neither |
|---|---|---|---|---|
| 0–2 | B, D, R | `A(mild)·next + (1−A)·prev` | `CO(mild)·prev + (1−CO)·next` | linear in `f` |
| 3 | R | same, strong | same, strong | **previous only** |
| 4, 5 | R, D | same, strong | same, strong | **previous only** |
| 6 | R, D | strong, **sides swapped** | same, strong | linear in `f` |

Then, on channels 0–6, if the physical previous is one of `u u1 o o1 O1 y` and the vowel is not: mean of that phoneme's
next-side target and the vowel's previous-side one; the same with the physical next, which wins over it (`C:216-235`).

*Consonant* (`C:64-85`, `:264-384`): with a pause (or nothing) on one side, the targets of the other side. Between two
others, only the types a, e, i, o, u, y are compared (**not `a1`, `e1`…**); each line below that applies overwrites the
one before; none applies: 0.

| Channels | Previous | Next | Mix |
|---|---|---|---|
| 0–2 | a | any | CO strong |
| | any | a | A strong |
| | e, o | u, i, y | CO mild |
| | u, i, y | e, o | A strong |
| | e, o / u, i, y | e, o / u, i, y (same group) | linear |
| 3 | e i u o y | a | CO strong |
| | a | e i u o y | A strong |
| | e i u o y | e i u o y | linear |
| 4, 5 and 6 | u o y | any of the six | CO strong |
| | any of the six | u o y | A strong |
| | a e i | a e i | linear |

Channels 3–6 are left at 0 for the consonants `tS`, `q` and `w` (`C:321`).

**5. FAP values** (`V:471-675`), `t` the mixed target of the channel:

| Channel | FAPs = value |
|---|---|
| 0 | 4, 8, 9 = −t·r0; 51, 55, 56 = −t·r1 |
| 1 | 5, 10, 11 = −t·r2; 52, 57, 58 = −t·r3 / 2 |
| 2 | 3 = t; 41, 42 = t / 4 |
| 3 | 6, 7, 53, 54 = t; 61, 62 = t·r5 |
| 4 | 17 = t; 63 = t·r4 |
| 5 | 16 = t |
| 6 | 12, 13, 59, 60 = t |
| 7 | 1 = 1000 for a bilabial or labiodental, 0 for a pause, 500 otherwise |

r0 to r3 are 1, then: a bilabial has r1 × 3. Others: previous-side lip width (a vowel's apex) > 0 → × 0.9, 0.7, 0.9,
0.6; < 0 → r1 and r3 × 1.1; then r1 and r3 × 0.8 if a logical neighbour is bilabial, unless the phoneme is among the
first two or last two. r5 = 0.05 if the previous-side lip width is > 0, else 0.02. r4 = 0.0025 if the previous-side
upper protrusion is > 0, else −0.05. The lip tension adds to channels 0, 1 and 2 (`V:492-513`, `:620-636`): 0 for
`Camille_deterministic`.

**6. Frames** (`I:41-187`, `:249-372`, `TCBSpline.java`): per FAP, a curve through 0 at time 0, all points, and 0 at the
total duration. Tension 1: between two points `v0 + (v1 − v0)(3s² − 2s³)`. Frame `i` is the curve at `i · 0.04`,
truncated to an integer (`L:222-279`), for as long as the time is at most the total duration (the sum of all phonemes,
the negative one too). The curve is computed in pieces, from vowel to vowel, and the time is accumulated in single
precision over all of them. Two points at the same time give NaN, which Java's cast turns into 0 (so does Rust's `as
i32`).

**Check of this section** (2026-12-22): the lips of 14 FML (all but 10 and 12) computed again from the text above by
a throwaway script: the same number of frames as Java's Lip Model, and 0 of 43,587 values more than 1 unit apart.

## Parameters

| Name | Where set | Value | Effect |
|---|---|---|---|
| `WEIGHT_*` | `Camille_deterministic.ini:3-8`, `CR` from `default.ini:40` | above | see step 3 |
| `BASETENSIONINF`, `BASETENSIONSUP` | `Camille_deterministic.ini:9-10` | 0, 0 (default 70, 50) | see step 5; names are compared without case (`Definition.java:79-84`), confirmed by the probe |

They are static fields: with two characters, the last one loaded wins for both.

## Timing and threads

A thread (`L:313-341`) wakes every 10 ms and sends, in order, every stored frame with a number up to `now + 2`; a number
at or below the last one sent is dropped. `append` and `blend` store by number, the newer replacing the older
(`L:392-402`); `replace` fades over 10 frames (`:404-428`): stage 4. The module has no cancel.

## State, side effects, randomness

- No random draw. The lip frames of the three recorded passes are the same for every FML (probe).
- Across requests: the frames not sent yet, the last number sent.
- Prints `[LipModel] updateFrames() : mode …` for each speech.

## Observed by

FAP streams of all goldens but 10: see `lip-blender.md`. The 15 FML use 16 of the phoneme types and 156 of the 256
ordered pairs of these.

## Known bugs (kept by the port)

1. Channels 3 to 5 of a vowel without a marked neighbour take the previous side twice: `… + f · prev` (`C:154`, `:181`).
2. Channel 6 swaps the sides when the next phoneme is marked (`C:192`).
3. `tS` is tested twice where `SS` was meant (`C:321`): `SS` is not left at 0 on channels 3 to 6.
4. A consonant next to `a1` (viseme 1, the most frequent vowel of the tests) mostly gets target 0: `a1` is not `a`
   there.
5. FAP 18 is computed and never copied to a frame.
6. The padding changes the list of the speech signal itself; no effect seen.

## Open questions / unverified

1. Check of the port: lip frames equal to Java's (same numbers, same FAPs set, values within 1 unit) on the 45 recorded
   requests, plus a sweep recorded from Java: all ordered pairs of the 16 types the Azure map gives, each between other
   phonemes, and one run with the default tension (70, 50). **Decided 2026-12-22**.
2. Bugs 1 to 4 shape every reference: **decided 2026-12-22**: reproduce them.
3. `c`, `h`, `q`, or a type without data: Java would stop with a null pointer (read, not run). **Decided 2026-12-22**:
   refuse the request with an error.
4. **Unverified**: a speech whose phonemes last longer or shorter than the frames counted beforehand (`I:254-261`) could
   overflow Java's array; not met. The port must not panic on it.
