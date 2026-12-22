# Contract: Face Keyframe Performer and Simple AU Performer

Status: reviewed (2026-12-22, by the maintainer; the proposed answers accepted). Rust core, stage 3.
Source: `core/Signals/src/greta/core/keyframes/face/` (classes `FaceKeyframePerformer`, `AUAPFrameInterpolator`,
`SimpleAUPerformer` of `greta.core.keyframes.face`), jar `Signals.jar`; Modular modules `bin/Modular.xml:715-721`.
Used by supported configs: all five; described on the path of `minimal-headless-activemq` ("Face", "AU to FAP").

## Role

Keeps one timeline of AU keyframes for the session, reads it 5 frames ahead of the clock, and turns each frame of action
units into a face frame (FAP) for the Lip Blender.

## Inputs

| From | Mechanism | Notes |
|---|---|---|
| Behavior Realizer | `performKeyframes(list, requestId, mode)` | only the `AUKeyFrame`s are read (`FaceKeyframePerformer.java:171-182`) |
| `AULIBRARY` | `aulibrary_autodesk.xml` (32 AUs), then `aulibrary.xml` (40 AUs) for the ones it lacks | AU → FAPs with a value; `Camille_deterministic.ini:14`, `default.ini:29` |

## Outputs

| To | Mechanism | Content |
|---|---|---|
| Lip Blender | `performFAPFrames(list of 1 frame, id)` | numbered 5 frames ahead of the clock |

## The timeline (`AUAPFrameInterpolator.java`)

**A new request** (`blend` or `append`, `FaceKeyframePerformer.java:192-195`): each keyframe gets the number
`(int)(time · 25)` (`:177`), then `blendSegment` (`:127-180`):
1. each new key is mixed with what the timeline gives at its frame (nothing after its last key);
2. each old key inside the new segment is mixed with the new segment interpolated there;
3. the new keys are inserted; at the number of an existing key they are mixed into it, and it **keeps its request id**
   (`:223-245`).
Mixing is `blendMax` (`:398-404`): an AU set in the new frame wins if it is greater than or equal to the old value.

**Reading frame n** (`:313-396`), after dropping all keys before the last one that is past (`:81-87`; one key at least
stays):
- before the first key: an empty frame; on a key: that key;
- between two keys: an AU set in the **later** key is interpolated linearly and truncated, from the value stored in the
  earlier key, whether set or not: 0 if it never was. An AU set only in the earlier key keeps the earlier value for this
  one frame, **then is cleared in the stored key** (`:388-392`): from the next frame on it is not set. **Clearing takes
  the mark away and keeps the value** (`AnimationParameter.setMask`), so a key that a later request puts between the two
  starts from the old value, and mixing (`blendMax`) compares with it;
- after the last key nothing is read (`:74-76`): the performer sends nothing.

So a new request joins the last key of the previous one to its own first key: whatever the face held is let go at once,
one frame after the request is stored, not faded.

**Ids** (`:346-361`; `FaceKeyframePerformer.java:83-89`): the request's id between two of its keys; between the keys of
two requests the id is null, and each frame gets a new `AU Interpolation` id.

## Action units to FAPs (`SimpleAUPerformer.java:95-145`)

For AU 1 to 64, right side then left side, each FAP of the AU's entry that belongs to that side (`FAPType.java`: left,
right or both): `(int)(fap value · AU value / 1000)`. Per FAP over all of them: only values ≥ 0, the greatest; only ≤ 0,
the lowest; both signs, lowest + greatest. An AU in neither library does nothing, silently: 26 AUs named in the face
library are in this case (AU3, 8, 9, 11, 13, 19, 21, 28, 31, 33, 36, 37, 40–42, 44–50, 65–68).

## Parameters

| Name | Where set | Value | Effect |
|---|---|---|---|
| `blinking` | config, `:40` | `false`; **`true` in the three configs with a window** | a blink (AU43) every 2.5 to 5 s, drawn (`:114-152`) |
| `frameDelay` | constant, `:51` | 5 | frames ahead of the clock |
| reset | constant, `:54` | 10 frames | `replace` only (stage 4) |

## Timing and threads

One thread (`:69-98`): reads the clock, takes frame `(int)(ms / 40) + 5`, sends it, sleeps to 40 ms after its reading;
when the timeline has nothing at that frame, sleeps 100 ms. The period is a little over 40 ms, so a frame number is
**skipped** now and then, and the first frames of a request are missed when the thread sleeps (up to 100 ms, but it
reads 200 ms ahead). Each frame is made when it is read: nothing depends on the start time, except the truncation of
known bug 1.

Cancel (`:225-232`) removes the keys of an id, compared by object identity: stage 4.

## State, side effects, randomness

- Across requests: the timeline, never emptied: its last key stays.
- Random: the blinks only, off in both headless configs. `stopBlinking` uses `Thread.stop`.

## Observed by

See `lip-blender.md`.

## Known bugs (kept by the port)

1. Keyframe times are `number · 0.04 + start` seconds, turned back into a number by truncation (`:177`). When the
   request starts within a rounding error of a frame boundary, single keys fall one frame early. Probe started on a
   whole frame: 8 of 37 face streams change (01, 04, all of 07 and 15); started inside a frame: none, and the golden of
   07 is matched only then.
2. An AU that the next key does not set jumps to "not set" instead of fading.
3. The last face frame may be skipped by the clock, and the Lip Blender then holds an earlier one: a trace of the
   expression stays on the face until the next request (07's golden). Live on 2026-12-22: 5 of 75 requests.

## Open questions / unverified

1. The Rust core computes and sends **every** face frame, without the skips of Java's clock (known bug 3 cannot happen).
   **Decided 2026-12-22**: yes; the check allows Java's lead of 3 to 5 frames (`lip-blender.md`).
2. Blinking: off in every reference capture, on in the visual configs. **Decided 2026-12-22**: not in stage 3; to add,
   as a parameter, before the Rust core drives a visible character (step 5 or 8). `replace` and cancel: stage 4.
3. Ids of frames between two requests: **decided 2026-12-22**: the previous request's id instead of a new `AU
   Interpolation` one. None was seen on the topic (949 live messages).
