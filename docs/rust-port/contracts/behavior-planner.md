# Contract: Behavior Planner (intentions → signals)

Status: reviewed (2026-12-20, by the maintainer; answers proposed by the session "Rust 性能提升评估" and confirmed
by the maintainer directly). Rust core, stage 1.
Source: `core/BehaviorPlanner/src/greta/core/behaviorplanner/` (`Planner.java`, `MultimodalSignalSelector.java`,
`lexicon/`, `baseline/`), with `core/Util/.../time/Temporizer.java` and `.../speech/Speech.java`; jar
`BehaviorPlanner.jar`. Used by supported configs: all five.
**Sources of the facts**: lines marked ✓ were re-read for this contract; the others come from a code survey of the
same code and are re-checked as the port exercises them (each one gets a Rust test before it is relied on).

## Role

From the intentions of one request (contract `fml-to-intentions.md`) to the signals given to the Behavior Realizer:
resolves times (calling the TTS for speech), chooses behaviours from the character's lexicon, and times them.

## Inputs

| From | Mechanism | Notes |
|---|---|---|
| Cancelable FML Receiver | `performIntentions(intentions, id, mode)` (`Planner.java:232-244`) | in the receiver's listener thread |
| Character data (working directory `bin/`) | `LEXICON` = `BehaviorPlanner/IntentionLexicon/lexicon_Camille.xml` ✓ and `BASELINE` = `BehaviorPlanner/Baseline/baseline_deterministic.xml` ✓ (`Camille_deterministic.ini:12`, `:31`); qualifiers `BehaviorPlanner/Qualifier/behaviorqualifiers.xml` from `default.ini` | `CAMILLE` → `Camille_deterministic.ini` through `Configurations/Minimal/deterministic.ini` (`docs/determinisme-headless.md`) |
| TTS | `cm.getTTS()`: `setSpeech`, `compute(doTemporize, doAudio, doPhonemes)` ✓ (`Speech.java:155-168`) | called while temporizing speech, see below |

**How the character data is read** (read in the code for the Rust core, 2026-12-21; ported in
`rust/crates/greta-core/src/{character,lexicon,expressivity}.rs`, tests `tests/lexicon.rs`):
- Ini files (`IniManager.load`, `:167-198`): trimmed lines, `//`, `#`, `;` start comments, `KEY = value` with the key
  upper-cased; a key missing from the character's file comes from `default.ini` (`ParameterSet.get`).
- Lexicon and qualifiers (`ParameterSet`): a name is looked up, case ignored, in the character's file, then in the
  default one (`lexicon.xml` for the lexicon: ten `simple` sets exist only there). Lookup `name-type`, then
  `name-*`. A later set of the same name in a file replaces the earlier one (`Definition.addParameter`). Sets of type
  `mse` are only read by `MSESelector`; a set without `<signals>` is skipped (`Lexicon.java`).
- A behaviour set's candidate combinations are all its non-empty subsets in `BehaviorSet.add`'s order (each item
  alone, then appended to each earlier combination), minus those breaking `core` (`mustPresent`) and the
  implications (`ifThen`). Example `emotion-sadness`: `[4]`, `[1,4]`, `[2,3,4]`, `[1,2,3,4]`. The largest `simple`
  set has 5 items (31 combinations); the 25-item sets are `mse`.
- A shape's probability is 1; each alternative takes its probability from the main shape while the main shape has
  more (`SignalItem.addAlternative`): `boundary-LL` head `DOWN_LEFT` keeps 0.4, face `frown` 0.7.
- Baseline (`EngineParameterSetOfSet`): per modality, the character's file, then the default `baseline.xml` for the
  parameters it lacks; `min` 0 and `max` 1 by default. The two files name the same modalities and parameters, so the
  deterministic values are used as they are. Modalities are looked up exactly, parameters ignoring case
  (`DynamicLine.getParameter`).
- Qualifiers (`BehaviorQualityComputer.computeDynamicline`): operands are numbers or `modality.parameter.value|min|max`;
  an op2 that names nothing is the intention's importance. Java applies the modalities in `HashMap` order; no
  modulation of `behaviorqualifiers.xml` reads another modality, so the order does not change the result.
  `boundary-*` raises head preference 0.8 + 0.7, limited to 1, over face 0.9.

## Processing

1. **Temporize** all intentions ✓ (`Planner.java:253-255`): references like `s1:tm1+0.5` are resolved; an intention
   with a marker still unresolved goes to the end of the queue if that marker has references, else it is
   `schedule()`d — for speech, this **calls the TTS**, which sets start, every `tm` (from the bookmarks) and end
   (contract `azuretts.md`). After every visit, queued or not, start ≤ 0 / NaN / ∞ → 0 and end ≤ 0 / NaN / ∞ → start,
   a marker without value reading as 0 (`Temporizer.java:143-148`, `TimeMarker.java`: value 0 until set). The
   return value (`false` when references cannot be resolved) is ignored (`Planner.java:255`). Ported and tested in
   `rust/crates/greta-core/src/time.rs`. **Boundary** (corrected 2026-12-20 by
   observation): it **starts** at its `tm` and ends 0.5 s (LL) later, as the FML writes it (`start="s1:tm4"`,
   `end="s1:tm4+0.5"`). The Temporizer's own log line of the same run reads `after: s1b, start=2.038, end=2.538` for
   test 03, whose speech ends at 2.038. The earlier text said the reverse, from the shift in
   `PseudoIntentionBoundary.schedule()` (`:53-75`). Why the shift does not show (read in the code, 2026-12-21): a fake
   third marker (`PseudoIntentionBoundary.java:31-35`) makes the Temporizer call `schedule()`, which puts **new**
   shifted markers at positions 0 and 1 of the marker list (`:70`, `:72`); but `getStart()`/`getEnd()` return
   `Boundary`'s fields `start`/`end` (`Boundary.java:235-242`), still the unshifted markers, and the Temporizer's log
   and the planner read those (`Planner.java:279-280`, `MultimodalSignalSelector.java:95`, `:167`). So the Rust core
   does not shift boundaries.
2. **Sort** intentions: higher importance first; at equal importance, the one ending before the other starts first,
   else the shorter (`Planner.java:174-213`). Speech, boundary and laugh have importance 0.5.
3. **Expressivity**: the baseline cloned and modified by the qualifier `name-type` (or `name-*`), plus those of
   overlapping emotion/emphasis/rheme/ideational-unit intentions (`BehaviorQualityComputer.java:189-253`,
   `Planner.java:278-297`). Used by the tests: `boundary-*`, `performative-*`, `emotion-sadness` (gesture OAC −0.3).
4. **Selection**: `MSESelector` never accepts an intention ✓ (`MSESelector.java:1133-1138`), so
   `MultimodalSignalSelector` (lexicon type `simple`) does all of it. Lookup `simple:name-type` then `name-*`
   (`Lexicon.java:218-235`); speech → `SpeechSignal`, laugh → `LaughSignal`. For a behaviour set: candidate
   combinations of its signals (minus `core`/`implication` rules), each item kept if `Math.random() <= OAC` and its
   modality has a free hole long enough; multiplicity from importance; among combinations whose summed preference is
   within 0.1 of the best, one is drawn at random ✓ (`MultimodalSignalSelector.java:230-253`); each item's shape is
   drawn among its alternatives (`SignalItem.java:160-183`); id = intention id + `_k`.
5. **Deictic gaze**: a deictic with a non-empty target (by reference) also selects a gaze (`Planner.java:306-311`,
   `:486-513`). **Test 03 does not take it** (observed 2026-12-20: the Planner's own log, `greta.log` lines 2304-2317 of
   that day, not tracked by git, lists gesture `YouPoint_Ges_L`, head `d1_1`, torso `d1_2`, face `d1_3` and no gaze;
   the loopback BML of 03 has no `<gaze>` either). Inferred, not verified: the missing `target` attribute comes back as
   the DOM's `""` constant, so `!= ""` is false. **Rule for Rust (decided 2026-12-20)**: no deictic gaze when the target is
   missing or empty; the port's own traces confirm test 03.
6. **Timing of selected signals**: absolute seconds, speech start = 0, set by value: start/end for head, face,
   torso, gaze; ready/relax for gestures (their start/end stay unset).
7. **Send**: `performSignals(signals, id, mode)` to each signal performer (`Planner.java:661-671`): the Realizer.

## Randomness — the test configuration does not remove it

| Draw | Where | In the tests |
|---|---|---|
| OAC per item | `MultimodalSignalSelector.java:157` | neutral with OAC 1, except `07`: gesture OAC 0.7 after the sadness qualifier |
| Equal-preference combinations | ✓ `:253` | `boundary-LL`: head (preference 1.0) or face (0.9) |
| Shape alternatives | `SignalItem.java:160-183` | ✓ `boundary-LL`: head `DOWN_LEFT` / `DOWN_RIGHT` .2 / `DOWN_ASIDE_LEFT` .2 / `DOWN_ASIDE_RIGHT` .1 / `head=NeutralPosition` .1; face `frown` / `neutral` .3 (`lexicon_Camille.xml:1544-1557`) — **every test with speech (15 of 16)** |

`docs/determinisme-headless.md` says no test intention has alternatives and that emotions are drawn by
`MSESelector`; the code says otherwise (above). The goldens still pass because the boundary is short and at the end of
speech (FAP compared during speech only; BAP allows 10 % of frames off per channel, `tests/tolerances.toml`).
**Consequence for the port**: the Rust Planner draws from the same distributions (seedable random source); it cannot
be compared with Java frame for frame, only through the reference comparison.

## Output signals for the tests (survey and one observed run; to be confirmed by the port's own traces)

Observed in one run (loopback BML, 2026-12-20), boundary `s1b_0` in brackets: 01 face greet, gesture GreetNew_Ges_R,
head NOD [face frown]; 02 [face frown]; 03 gesture YouPoint_Ges_L, head NOD, torso You, face neutral [face frown]
(corrected 2026-12-21: the torso `d1_2` is in the BML as `<greta:torso>`, which the first check missed); 04 gesture
Beat_Pos_B_Social,
face joy [head Down_Left]; 05 gesture HandWave_Ges_R [face frown]; 06 faces smile_big_open, joy [face neutral];
07 head Down, gesture dispersed, gaze, face sadness [face frown]; 08, 09 one face [face frown]; 10 nothing (laugh
dropped by the BML); 11 as 04 [face frown]; 12 [head NeutralPosition], s2 [head Down_Left]; 13 [face frown];
14 [head Down_Right]; 15 gaze [face frown]; 16 head nod [face frown]. Survey:

All speech tests: `SpeechSignal` (s1; s1 and s2 in 12) and the boundary (head or face). Plus: 01 face `greet`, gesture
`GreetNew_Ges_R`, head `NOD`; 03 gesture `YouPoint_Ges_L`, head `Nod_Big`, torso `You`, face `neutral`; 04/11 gesture
`Beat_Pos_B_Social`, face `joy`; 05 gesture `HandWave_Ges_R`; 06 faces `smile_big_open` and `joy`; 07 head `DOWN`,
gesture `adjectival=dispersed`, gaze `look_down`, face `sadness` (subset drawn, see above); 08, 09 one face; 10
`LaughSignal` 0–3 s, intensity 0.8; 15 gaze `look_left`; 16 head `nod`.

## Rust core, stage 1 (`rust/crates/greta-core/src/{planner,select,signals}.rs`, test `tests/planner.rs`)

Checked against the 48 recorded requests (3 passes of the 16 files, Task 1 fixtures), Java's choices replayed: the
same signals in the same order, with the same modality, shape, times to 1 ms, and intensity, SPC, TMP, FLD, PWR, REP
to 0.0006. Details confirmed in the code on the way:
- Existing signals (`Planner.java:313-325`): those already selected whose start and end values overlap the
  intention; a marker without value reads 0, so a gesture (timed by ready/relax) overlaps nothing and never cuts a
  hole.
- Holes (`MultimodalSignalSelector`): an existing signal of the item's modality cuts the hole (`findHoles`), a face
  never does (`hasSameModality`); each item of a candidate needs a hole as long as its shortest shape; a signal
  starts at its modality's largest hole and ends at the hole's end, or earlier at its shape's `max`. The test files
  never have two signals of one modality at once; `a_head_waits_for_an_earlier_head` and `faces_never_wait` cover it
  from the code.
- Gestures are timed by ready/relax when their reference has a category before `=` other than `ADJECTIVALS`; the
  lexicon writes `adjectival=`, so every gesture of the tests is (`SignalProvider.getBegining`).
- Order sent to the realizer (`:519-537`): a new signal with a start value goes before the first signal, from the
  first overlapping one, that starts later; any other is appended. So 03 sends its gesture, then the speech.
- A deictic with a target that is not empty also gets a gaze, from a one-item set whose shape is named `gaze`, aimed
  at what follows the `:` (`:306-311`, `:487-511`). Only `WorldIntention` is targetable (`:517`), so nothing else
  sets a target.
- Where Java throws or does not return, the Rust core returns an error and the request gets `dead`: a modality missing
  from the baseline (`NullPointerException`; the lexicon's `pointing` item); a multiplicity outside the candidates'
  sizes, i.e. an importance outside [0, 1] (Java loops forever); a first combination whose preference is at most 0.1
  (Java draws among more combinations than it kept and may throw). No test file reaches them.
- The NVBG treatment (`:336-484`) is off (`CharacterManager.use_NVBG` is false) and not ported; strokes are filled by
  `EmptyStrokeFiller` (`:136`), which adds none.

## Timing and threads

Runs in the receiver's thread; the TTS call blocks it (one FML at a time, contract of the receiver). Measured
2026-12-20 (macOS, 3 passes): feedback `start` 2–17 ms after the audio start.

## State, side effects

Lexicon, baseline and qualifiers loaded from files; no state carried between requests found in this path
(**unverified**).

## Observed by

All reference tests, through the Realizer: which behaviours appear (BAP, FAP) and the speech timing (audio).

## Known bugs (kept)

The by-reference `""` comparisons of the FML translator decide the deictic gaze (above).

The Temporizer's normalisation runs after every visit, including the visit that queues an item because a reference
cannot be resolved yet (it names a later item): that item's start becomes 0 and its end 0 at once, and its reference
is never used. None of the 16 test files has such a forward reference (speech comes first). Kept and tested
(`forward_reference_falls_to_zero`).

## Decisions (2026-12-20)

- `docs/determinisme-headless.md` is corrected in a documentation-only commit (the two statements above, and its
  line 49, which names `lexicon.xml` where the test configuration uses `lexicon_Camille.xml`).
- In Rust, no deictic gaze when the target is missing or empty.

## Open questions / unverified

None at review; the facts not marked ✓ are confirmed by Rust tests as the port reaches them.
