# Contract: Behavior Realizer, timing and audio

Status: draft (2026-12-20), waiting for review. Rust core, stage 1 (the frames of the Realizer come in stages 2-3,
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

## Measured variation of Java (2026-12-20, macOS, 3 passes of the 16 FML, replayed TTS)

| Quantity | Spread between passes |
|---|---|
| `end − start` feedback time, per FML | 0 to 23 ms (e.g. 01: 4306–4318 ms; 13: 8633–8656 ms) |
| `start` feedback − audio `start at` | 2 to 17 ms |
| audio | same bytes (replay) |

## Stage-1 acceptance (proposal, for review)

For each of the 16 FML, the Rust core run side by side with Java on the same request:
1. same audio bytes and the golden's duration (`tests/golden/*/audio.json`, ±0.05 s as `tests/tolerances.toml`);
2. its `end − start` within **±40 ms (one frame)** of Java's for the same request (measured spread ≤ 23 ms);
3. its `start` within one frame of its own audio start;
4. `10-rire`: `start` then `end`, no audio.
No new golden file; the tolerance applies to this side-by-side check only, not to `tests/tolerances.toml`.

## Open questions / unverified

1. The ±40 ms tolerance of the stage-1 check (above).
2. The Realizer's keyframes depend on random Planner choices (boundary): `lastKeyFrameTime` could differ between Java
   and Rust for a reason that is not a bug; the measured spread suggests not, to be watched.
