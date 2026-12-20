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
   called again (one `compute` per request in `greta.log`).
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

Speech time markers come from the TTS bookmarks by **position**, not by name: the n-th bookmark sets the n-th marker
of `[start, tm1…, end]`; the recordings never hold the last `tm` or `end`, so both equal start + audio duration
(`AzureTTS.java:354-368`, `:596-633`).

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

## Stage-1 acceptance (decided 2026-12-20)

The Java reference is the range of at least 5 Java passes of `measure_timing.py` on the same machine (for this Mac,
the data file above). Every Rust core pass of each of the 16 FML (at least 5 passes, same script, same replayed TTS):
1. same audio bytes as Java's, and the golden's duration (`tests/golden/*/audio.json`, ±0.05 s as
   `tests/tolerances.toml`);
2. its `end − start` within **[Java min − 40 ms, Java max + 40 ms]** for that FML (40 ms = one frame at 25 fps, the
   smallest time step of the output);
3. its `start` feedback within one frame of its own audio `start at`;
4. `10-rire`: `start` then `end`, no audio.
No new golden file; the tolerance applies to this check only, not to `tests/tolerances.toml`. Conditions kept: the
measurement and its raw data are in the repository (done), with at least 5 passes (done); an FML where Java alone
varies by more than 40 ms is reported to the maintainer, never silently tolerated (none on 2026-12-20: 31 ms at most).

## Open questions / unverified

1. The Realizer's keyframes depend on random Planner choices (boundary): `lastKeyFrameTime` could differ between Java
   and Rust for a reason that is not a bug; the measured spread suggests not, to be watched.
