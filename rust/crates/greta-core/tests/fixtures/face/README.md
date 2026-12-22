# Face fixtures: what Greta's own classes compute for the face and the lips

Greta's Behavior Realizer, `FaceKeyframePerformer`, `SimpleAUPerformer`, `LipModel` and `LipBlender` run outside Greta
by `FaceProbe.java`: BML → `BMLTranslator.BMLToSignals` → `performSignals` → keyframes → FAP frames, with its
Environment, Character Manager (CAMILLE, `deterministic.ini`) and a clock moved by hand. No port, no TTS. One JVM per
session, so nothing is left from the session before. Never edited by hand; record again and say why in the commit
message:

    JAVA_HOME=<JDK 8> uv run python rust/crates/greta-core/tests/fixtures/face/record.py [session…]
    uv run python rust/crates/greta-core/tests/fixtures/face/record.py --check-golden

Recorded 2026-12-22 on macOS (arm64) with Corretto 1.8.0_514 and the jars built on 2026-12-20. Recording twice gives
identical files. The result on Linux and Windows is **unverified**.

## Sessions

Each request starts 13 ms into a 40 ms frame, one second or more after the end of the previous one, unless told
otherwise. Except in `stream` and `modes`, each has an empty timeline to itself: its frames are what it gives alone.

| Session | Requests | Face, lip frames | Content |
|---|---|---|---|
| `pass1`, `pass2`, `pass3` | 15 each | 1472, 1537, 1306; 1666 each | the 45 recorded BML of `../java/` with audio, so all but the laugh of 10 |
| `whole` | 15 | 1536; 1666 | pass 2, on a whole frame (known bug 1 of `face-keyframe-performer.md`) |
| `names` | 128 | 6276; — | the 127 face and gaze names of `lexicon_Camille.xml`, one per request, `faceexp=neutral` twice because the lexicon gives it to a face and to a gaze; times, intensity and TMP go through fixed lists, with intensities of 0 and above 1 and TMP outside 0..1 |
| `faces` | 11 | 631; — | faces that overlap, contain each other, share their frames, follow each other, or last no time or one frame; a face with a gaze; two gazes, given in the reverse order of their times |
| `phonemes` | 21 | —; 1604 | no BML: all 256 ordered pairs of the 16 types of phoneme that a viseme can give, in 8 requests; 8 random lists; a consonant and a vowel, a single vowel, a list without pauses, one that ends in two, one of pauses only |
| `tension` | 21 | —; 1604 | `phonemes` with the lip tension of `default.ini` (50 above, 70 below) instead of Camille's (0, 0) |
| `stream` | 8 | 764 blended | the whole chain in one timeline: 07; 08 one second later; 15, 16, the laugh of 10 and a `joy` without speech, each once the one before is over; 12, and 03 three seconds later, during its second sentence |
| `modes` | 10 | 906 blended | as `stream`, with requests that do not blend: 14, 02 two seconds later, `replace`; 08, 15 one second later, `replace`; 07, 03 one second later, `append`; `joy`, `surprise` one second later, `replace`; `joy`, and one second later what a cancel plays (`rest`), `replace` |

44 requests of `names` have only empty keyframes: the 41 faces that the library does not have, and the entries without
action units (`neutral`, twice, and `embarrassment_signal_9`). The 11 gazes without an entry look straight ahead: AU 61
to 64 at 0.

What the loopback BML loses is put back: the names of the gazes of 07 (`look_down`) and 15 (`look_left`), as the lexicon
gives them for these FML, and the audio, whose phonemes come from `tests/tts/*.events` as `AzureTTS` makes them. In each
of the 48 recorded speeches the last phoneme has a negative duration: Azure gives its viseme after the end of the audio.

## Files

Text, LF. In each, `request <name> <clock> <start>` begins a request: Greta's clock when the realizer got it, and the
`absoluteStartTime` it chose, in seconds, then how it joins the one before, if not by `blend`. Numbers are written by
Java's `Double.toString`, so nothing is rounded. Times are relative to `start` (off by the rounding of `start + offset`,
up to 1e-13).

- `<session>.bml`: `request <name>`, then the BML, for the requests that are not in `../java/`.
- `<session>.keys`, in the order of Java's list:
  - `set <signal> <reference|tmp|start> <value>`: what the BML cannot carry and the probe sets on the signal before the
    realizer gets it: the name of a gaze, the TMP of a face, the start of the second speech of 12, which is
    `s1:end+0.3`;
  - `phonemes <offset> <type>:<seconds> …`: a speech, before the Lip Model adds pauses to the list;
  - `au <offset> <unit><r|l>=<value> …`: a keyframe with the units it marks; nothing after the offset if it marks none.
- `<session>.fap`: `face`, then the frames of the Simple AU Performer; `lips`, then those of the Lip Model, one part per
  speech. In each part, `channels <c1> <c2> …` each time the set of channels changes, and a line `<number> <v1> <v2> …`
  per frame, with Java's absolute frame number. A frame that sets nothing has only its number.
- `stream.fap`, `modes.fap`: what the Lip Blender gives out, one frame per number, without `request` lines: `out
  <request>` each time the id changes (`-` for an id that Java makes up, `AU Interpolation`), then the frames as above.
- `data.tsv`, tab-separated: `expression <name> <unit><r|l>=<intensity> …` for each entry of the face library;
  `unit <n><r|l> <value> <fap>=<value> …`: the FAPs of each action unit 1 to 64 and side, at 1000, 333 and 2500.
- `timeline.tsv`: 40 random scripts on `AUAPFrameInterpolator`, read 4 frames ahead of the clock: `script <n>`, then in
  the order they were made `blend <request or -> <frame>:<unit><r|l>=<value>,… …`, its keys as given, not sorted, and
  `read <frame> <clock> <request or -> <units>`, or `none` past the last key.

In `stream` Java's threads are replaced by one order, the one decided for the port: per frame number, 13 ms into the
frame, the Lip Model sends what is due, the timeline is read 4 frames ahead, the blender ticks. The first request comes
before the tick of its frame, the others after it. The Lip Model keeps its own thread, which the probe waits for.

## Checked when recorded

- **Against the goldens** (`--check-golden`, which says the rule): of the 1,630 frames of `tests/golden/`, 1,621 are the
  blend of these face and lip frames within 1 unit on every channel. The 9 others are among the first three frames of
  01, 04, 08, 09, 11 and 15, where the face of the FML recorded before is still held. The eyes of 16 (FAP 23 and 24) are
  left out: they are those of 15.
- **Against the stage-1 port** (`tests/face_fixtures.rs`): its timing gives Java's last keyframe of the face for all the
  requests of `names` and `faces` but 7: a gaze alone whose name has an entry ends on a frame in Java, and up to 40 ms
  later in stage 1, whose recorded BML had lost the names. Since task 5 of stage 3 the Rust core ends them there
  too.
