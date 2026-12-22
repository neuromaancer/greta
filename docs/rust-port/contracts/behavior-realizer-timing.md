# Contract: Behavior Realizer, timing and audio

Status: reviewed (2026-12-20, by the maintainer; answers proposed by the session "Rust 性能提升评估" and confirmed
by the maintainer directly). Rust core, stage 1 (the frames of the Realizer come in stages 2-3,
callbacks are in `behavior-realizer-callbacks.md`).
Source: `core/BehaviorRealizer/src/greta/core/behaviorrealizer/Realizer.java` and `keyframegenerator/`, with
`core/Signals/.../keyframes/AudioKeyFrame.java`; jar `BehaviorRealizer.jar`. Used by supported configs: all five.
**Sources of the facts**: lines marked ✓ were re-read for this contract or for earlier ones; the others come from a
code survey and are re-checked as the port exercises them.

## Role

Turns the Planner's signals into keyframes on Greta's clock, sends them to the keyframe performers (body, face, lips,
audio, Audio Sender), and registers the request for its callbacks.

## Inputs

| From | Mechanism | Notes |
|---|---|---|
| Behavior Planner | `performSignals(signals, requestId, mode)` | same thread as the Planner; speech already synthesized (the Planner called the TTS) |
| Clock | `Timer.getTime()`: seconds since the `Timer` class was loaded | |

## Processing (stage-1 part)

1. A new Temporizer over the signals (`Realizer.java:126-128`); speech markers are already set, so the TTS is not
   called again (one `compute` per request in `greta.log`). Same Temporizer as the planner's, forward-reference bug
   included (`behavior-planner.md`, "Known bugs").
2. Keyframe generators in a fixed order (gesture, speech, head, laugh, shoulder, torso; gaze and face see every
   signal), then a stable sort by offset (`Realizer.java:87-171`). Speech gives, at its start: `SpeechKeyframe`,
   `PhonemSequence` (if phonemes), `AudioKeyFrame` (if audio > 0 ms) (`SpeechKeyframeGenerator.java:46-66`).
3. **absoluteStartTime = `Timer.getTime()` read after planning, TTS and generation** (`Realizer.java:187`), not the
   reception time; `max(lastKeyFrameTime, now)` in `append` mode; minus the first keyframe's offset if negative
   (`:184-191`). Every keyframe is shifted by it (`:197-201`).
4. **lastKeyFrameTime**: kept across requests; in `blend` mode only raised, to the largest keyframe offset, audio
   offset + duration, phoneme offset + durations (`:192-216`) ✓ (printed at `:236-239`).
5. Keyframes sent to every performer in connection order (`:279-286`); then `addAnimation(id, absoluteStartTime,
   lastKeyFrameTime)` ✓ (`:241`).

## Outputs (stage 1)

- **Audio**: the `AudioKeyFrame`'s offset = speech start + absoluteStartTime becomes the Audio Sender's `start at`
  (seconds); its buffer is the whole WAV of the TTS, header included ✓ (contracts `activemq-audio-sender.md`,
  `azuretts.md`). Duration as Greta computes it: `floor(bytes / 32)` ms (`Audio.java:193-198`).
- **Feedback**: `start` when the clock passes absoluteStartTime, `end` when it passes lastKeyFrameTime (contract
  `behavior-realizer-callbacks.md`).

Speech time markers come from the TTS bookmarks by **position**, not by name: the bookmarks, sorted, with one more
at the audio's duration, set `[start, tm1…, end]` after `start` (`AzureTTS.java:340-368`, `:554-648`; contract
`azuretts.md`).

## Keyframe times per modality (read for the Rust core, 2026-12-21)

Checked against Greta's own realizer run on the 48 recorded BML (`rust/crates/greta-core/tests/fixtures/realizer/`,
`RealizerProbe.java`): max(its `last`, the audio duration) equals Java's measured end within 0-2 ms for all 45 requests
with audio. Ported in `rust/crates/greta-core/src/{realizer,gesture}.rs` (tests `tests/realizer.rs`, each modality's
extent against the probe's, and the end of each request within 2 ms):
- **Speech**: keyframe, phoneme sequence (viseme to viseme, pauses of `0.1f` below 3 phonemes) and audio, all at the
  speech's start; the end waits for the audio and the phonemes.
- **Laugh**: phonemes and an audio keyframe without audio at its start: a laugh ends where it starts.
- **Face**: AU keyframes on 40 ms frames, `(int)(t · 25)`, from the start frame to the end frame
  (`FaceKeyframeGenerator`); so a face boundary ends on the frame before its end, the 17-23 ms of
  "Where the spread comes from".
- **Head**: from the earliest start to the latest end of the heads (`HeadKeyframeGenerator`).
- **Torso**: from start to end, the last phase at the end (`SpineSignal.schedulePhases`).
- **Gaze** (the planner's: no target, FRONT, angle 0): ready and relax at the thirds; in the test scene Java finds a
  yaw of 90° and shoulder angles 0, so it adds two head shifts (`start + 0.05` to `+ 0.5655`, `relax` to `+ 0.5655`),
  two torso signals (the second ends at `relax + end − 0.2`: 07's end) and the eyes' AU keyframes at its end. That
  is a gaze whose name has no entry in the face library, as every gaze of the loopback BML; with an entry its last AU
  keyframe is on the frame of its end, up to 40 ms before (`GazeKeyframeGenerator.java:850,984`; found 2026-12-22 with
  the face fixtures; the Rust core does the same since task 5 of stage 3). A gaze with a target needs the
  scene's geometry: refused in stage 1.
- **Gesture** (the planner's: ready and relax given): `GestureSignal.schedule` with `FittsLaw` from the gestuary's
  poses (scaled by SPC) to the default rest pose: start = ready − preparation (0 if negative), end = relax +
  retraction (05's end). A gesture missing from the gestuary (07's `dispersed`) has no keyframe. Two gestures less
  than 0.5 s apart (coarticulation), rest gestures and gestures timed by start/end: refused in stage 1; the first are
  ported since step 8 (`behavior-realizer-body.md`, "Gestures less than 0.5 s apart").

## Randomness

Shoulder phase in `ShoulderKeyframeGenerator.java:289` (values only); gesture noise off (`GestureSignal.java:347`).

## State carried between requests

`lastKeyFrameTime` (blend maximum), the rest pose of the gesture generator, the gaze generator's current gazes and
interpolator (cleared, `GazeKeyframeGenerator.java:988`), the static TTS flags of `Speech`, the global clock.

## Measured variation of Java

Data: `docs/rust-port/data/java-stage1-timing-2026-12-20.tsv`, 5 passes of the 16 FML (80 requests), produced by
`rust/crates/greta-bus/scripts/measure_timing.py` (macOS, replayed TTS). Every request got `start` then `end`.

| Quantity | Spread between passes |
|---|---|
| `end − start` feedback time, per FML | 1 to 31 ms; largest: `13-accents-fr` 8633–8664 ms (31), `12-deux-phrases` 28, `09` 25, `15` 24 |
| `10-rire` | 0–1 ms (zero length; the fix of `behavior-realizer-callbacks.md`) |
| audio | same bytes (replay) |

**Where the spread comes from** (observed 2026-12-20; the Java log of the same run is not tracked, the Rust core's
fixtures will pin it): given the Planner's draws, Java's timing repeats to about 1 ms. `end` feedback − audio
`start at` is 2539–2540 ms for test 03 with a head boundary and 2521 ms with a face one; 4041–4042 and 4064–4065 ms
for 09. A head boundary ends about 20 ms later than a face one in 03, 04, 06, 08, 09, 13 and 15, makes no difference
in 02, 05, 07, 11, 14 and 16, and 7 ms in 01 (the head alternative may matter too: 13 gave 8664 and 8671 ms with two
head boundaries). The rest is the lag of the `start` feedback, 4–18 ms after the audio start. So the ±40 ms margin
covers the boundary draw, and the Rust core can be tested to a few ms when it makes the same draws as a recorded Java
request.

## Stage-1 acceptance (decided 2026-12-20)

The Java reference is the range of at least 5 Java passes of `measure_timing.py` on the same machine (for this Mac,
the data file above). Every Rust core pass of each of the 16 FML (at least 5 passes, same script, same replayed TTS):
1. same audio bytes as Java's, and the golden's duration (`tests/golden/*/audio.json`, ±0.05 s as
   `tests/tolerances.toml`);
2. its `end − start` within **[Java min − 40 ms, Java max + 40 ms]** for that FML (40 ms = one frame at 25 fps, the
   smallest time step of the output); for `07-emotion-tristesse` also within **[3636 ms, 3750 ms]**, its short
   variant (added 2026-12-22, see below);
3. its `start` feedback within one frame of its own audio `start at`;
4. `10-rire`: `start` then `end`, no audio.
No new golden file; the tolerance applies to this check only, not to `tests/tolerances.toml`. Conditions kept: the
measurement and its raw data are in the repository (done), with at least 5 passes (done); an FML where Java alone
varies by more than 40 ms is reported to the maintainer, never silently tolerated (none on 2026-12-20: 31 ms at most).

**Result, 2026-12-21** (macOS, replayed TTS, both cores on the same requests): accepted, 80 requests, 0 problems
(`check_stage1.py` on the files of `docs/rust-port/data/`). `start` 1 to 3 ms after the audio (Java 4 to 18).

**The short variant of 07** (found while measuring on 2026-12-21; second range decided by the maintainer on
2026-12-22): `07-emotion-tristesse` has a short variant that the reference of 2026-12-20 does not contain. Sadness
keeps its gesture with probability 0.7 in each of two combinations, and the gaze comes with the gesture, so 0.3 · 0.3
= 9 % of the requests have neither and end about 1.5 s earlier (known for the goldens, which have a `short/`
reference: `docs/determinisme-headless.md`). Of 60 requests in the same session, Java drew it 6 times (3676 to 3710
ms; otherwise 5163 to 5169) and Rust 4 times (3681 to 3716; otherwise 5171 to 5176). With the first range alone, a
correct core would fail a run of 5 passes in about 38 % of the cases, as Java's own passes of the acceptance run (pass
2: 3709 ms). The second range is Java's 3676 to 3710 ms, ± 40 ms. The acceptance run met no short 07 in Rust, so it
passes with or without it; with the 60 passes of 07 added, 140 requests, 0 problems, for Rust and for Java judged by
the same rules.

## Open questions / unverified

1. The Realizer's keyframes depend on random Planner choices (boundary): `lastKeyFrameTime` could differ between Java
   and Rust for a reason that is not a bug; the measured spread suggests not, to be watched.
