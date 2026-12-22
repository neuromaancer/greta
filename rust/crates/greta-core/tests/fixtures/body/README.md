# Body fixtures: what Greta's own classes compute for head, torso, arms and hands

Greta's Behavior Realizer and `AnimationKeyframePerformer` run outside Greta by `BodyProbe.java`: BML →
`BMLTranslator.BMLToSignals` → `performSignals` → keyframes → BAP frames, with its Environment, Character Manager
(CAMILLE, `deterministic.ini`), an MPEG4 Animatable that the gaze reads the neck from, and a clock moved by hand. No
port, no TTS. One JVM per session, so nothing is left from the session before. Never edited by hand; record again and
say why in the commit message:

    JAVA_HOME=<JDK 8> uv run python rust/crates/greta-core/tests/fixtures/body/record.py [session…]
    uv run python rust/crates/greta-core/tests/fixtures/body/record.py --check-golden

Recorded 2026-12-22 on macOS (arm64) with Corretto 1.8.0_514 and the jars built on 2026-12-20. Recording twice gives
identical files. The result on Linux and Windows is **unverified**.

## Sessions

Each request starts 13 ms into a 40 ms frame, one second or more after the end of the previous one, unless told
otherwise.

| Session | Requests | Frames | Content |
|---|---|---|---|
| `pass1`, `pass2`, `pass3` | 16 each | 1882, 1880, 1880 | the 48 recorded BML of `../java/` |
| `half` | 16 | 1870 | pass 2, 20 ms into a frame (known bug 1 of `animation-keyframe-performer.md`) |
| `sweep` | 173 | 11973 | every gesture (173), head (38) and torso (29) that `lexicon_Camille.xml` names and a library has, one of each per request; times, SPC, TMP, FLD, PWR and REP go through fixed lists, which reach the five ease functions. Only every 5th frame is kept |
| `squeezed` | 7 | 249 | gestures of up to 11 poses with less time than these need, which the sweep never does, and one that must be ready at 0 |
| `gazes` | 6 | 854 | gazes too short for the head to get there, two in a request, one with a nod that begins before it or ends after it |
| `spines` | 10 | 716 | heads that overlap, add up to more than 1, repeat, or are found by their lexeme; a head that lasts no time, which gives no frame; torsos with angles, which the next torso starts from. No recorded request has any of these. Only every 5th frame is kept |
| `unknown-head` | 1 | 64 | 03 with a head that no library has |
| `unknown-torso` | 2 | — | 03 with a torso that no library has, then 04: Java throws for both (known bug 8 of `behavior-realizer-body.md`, which the port fixes) |
| `two-gestures` | 1 | 186 | the gestures of 04 and 05 in one request, the second starting 0.65 s after the end of the first |
| `chained` | 65 | 8468 | three gestures each, from 1.7 s apart to overlapping by 1.1 s: 13 shapes of one hand or both and of 1 to 11 poses, 10 times one of them is left out. Only every 5th frame is kept |
| `overlap-gestures` | 2 | 26 + 83 | 04, then 05 one second later |
| `overlap-gaze` | 3 | 86 + 130 + 83 | 07, itself 3.4 s later while the neck is turned to the right, then 15 once all is over |
| `rest` | 3 | 21; 26 + 20 | what a cancel plays, alone; then 04, and it again one second later, `replace` |
| `append` | 3 | 83, 83, 64 | 04; 05 one second later and 03 0.2 s after that, both `append`: each starts when the one before ends |
| `replace` | 6 | 26 + 83; 31 + 83; 26 + 19 | 04, 05 one second later; 07, 04 1.2 s later; 05, a gesture of 0.7 s (`brief`) one second later; the second of each `replace` |
| `halt` | 6 | 26 + 83; 26 + 70; 31 + 83 | 04, 05 one second later; 05, `brief` one second later; 07, 04 1.2 s later; the second of each `replace` with the reaction HALT |
| `overlap` | 4 | 26 + 83; 26 + 45 | the first two pairs of `halt`, with OVERLAP. A session of its own: OVERLAP changes the holds of later HALTs (known bug 6 of `cancel-and-composition.md`) |

`rest` in the last sessions is the signal that `CancelableFMLReceiver.cancelNow` makes; nothing is removed first, as a
cancel does (known bug 2 of `cancel-and-composition.md`).

Left out of the sweep: the gestures of the category `rest`, which the port refuses, and the names of the lexicon that no
library has.

## Files

Text, LF. In each, `request <name> <clock> <start>` begins a request: Greta's clock when the realizer got it, and the
`absoluteStartTime` it chose, in seconds, then how it joins the one before, if not by `blend`. A request that made Java
throw has `-` as start and the line `throws <exception>` instead of data. Numbers are written by Java's
`Double.toString`, so nothing is rounded.

- `<session>.bml`: `request <name>`, then the BML, for the requests that are not in `../java/`.
- `<session>.kf`: the body's keyframes in the order the performers get them, taken before the performer changes them;
  tab-separated; times are relative to `start` (off by the rounding of `start + offset`, up to 1e-13).
  - `extent <first> <last>`: the first and the last keyframe of any modality, which set the length of the frames;
  - `head <time> <id> <sagittal> <vertical> <lateral> <pwr>`, an angle being `<value>:<direction or ->`;
  - `torso`: the same, then the joints' quaternions, `<joint>=<x>,<y>,<z>,<w>;…` sorted by name, or `-`;
  - `hand <time> <id> <left|right> <shape> <x> <y> <z> <wrist> <global|local> <openness> <fld> <pwr>
    <stroke_end|useless> <object>`: the wrist's quaternion `<x>,<y>,<z>,<w>`; `<object>` numbers the distinct `Hand`
    objects of the request, because the performer's spline changes them in place;
  - the ids `gazegenerator_<n>` and `restgenerator_<n>` are written without their number, which counts the JVM's.
- `<session>.bap`: `frames <count> every <k>`: how many frames Java gave out, and that every `k`th is here; then
  `channels <c1> <c2> …` each time the set of channels changes, and a line `<number> <v1> <v2> …` per frame, with Java's
  absolute frame number. Channel 0 (`null_bap`) is never sent and left out. A frame that sets nothing has only its
  number.
- `math.tsv`: method, inputs, result, tab-separated, of `greta.core.util.math.Quaternion`: 50 seeded draws per method,
  then identity, half turns and turns 0.001 rad from them, opposites, near and equal ends, `t` past 1, gimbal lock. The
  methods are named as in `src/math.rs`; quaternions are `x y z w`, a basis is its three vectors, Euler angles go in as
  degrees (`float`) and come out as radians.
- `ik.tsv`: `joint <name> <local position> <world position>` of the skeleton, then per arm 40 targets:
  `<left|right> <target> <openness> <loops> <shoulder> <elbow>`, `openness` already scaled as `ArmIKsolver` takes it,
  `loops` how many times it iterated (150 at most).
- `data.tsv`: the character's data as the performer holds them: `joint <name> <BAP of X> <Y> <Z>` (`JointType`, 0 for an
  axis it does not have); `bone <name> <world position at rest>`; `head` and `torso` with their greatest angles in
  degrees; `shape <name> <left|right> <joint>=<x>,<y>,<z>,<w>;…` for every shape of the character's file and the
  default's.

The frames of a request are those Java gave out under its id. A request that overlaps the previous one has no frame for
the moment it starts: the previous one's was already sent (`BodyAnimationBapBlender.java:106`).

## Checked when recorded

- **Against the goldens** (`--check-golden`): for the eight FML where pass 2 made the planner's choices of
  `tests/golden/` (02, 03, 04, 05, 07, 09, 11, 13), every value and every mask is equal. 03 and 04 have one frame less
  than their golden, which repeats its last frame: both requests last a whole number of frames, and then the rounding of
  `start + n · 0.04` decides whether Java gives one more.
- **Against the stage-1 port** (`tests/body_fixtures.rs`): its timing gives the first and the last keyframe of `extent`
  for all the requests it is meant for, the 173 of the sweep included.
