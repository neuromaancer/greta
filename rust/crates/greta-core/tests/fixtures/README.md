# Java trace fixtures of the Rust core (stage 1)

`java/<NN>-<pass>.json`: one request of a running Java Greta, per test FML (`tests/fml/<NN>-*.xml`) and pass, made by
`record.py` (instructions in its docstring; `meta.json` says when, on what and from which commit). Never edited by
hand: record again instead.

Each file holds, for the same request:
- `bml`: the Planner's signals, as the loopback config sends them over the bus (`greta.loopback.BML`), verbatim:
  ids, modalities, lexemes, times (3 decimals), expressivity (`SPC`, `TMP`, `FLD`, `PWR`, `REP`, `OPN`, `TEN`) of
  gestures and heads, and the speech with its marks and boundary;
- `feedback`, `start_ms`, `end_ms`: the feedback the Realizer sent (Greta's clock, ms);
- `audio_start_s`, `audio_bytes`, `audio_sha256`: the audio message(s) of the request (the TTS WAV, header included);
- `end_after_audio_ms` = `end_ms − round(audio_start_s · 1000)`: what the Rust Realizer's timing is tested against
  (plan, Task 7).

## Why the loopback config, and what it loses

Only the loopback config shows the Planner's choices (which boundary, which alternative) together with the timing of
the same request. Its BML is lossy (`docs/rust-port/plan.md`, Q11): a test reading `bml` must skip what it cannot
carry.

| Lost | Where | Effect on timing |
|---|---|---|
| Laugh signals | 10 (`<bml>` is empty) | none: zero-length request either way (`start`, `end`) |
| Gaze target and lexicon reference | 07 (`e1_2`), 15 (`p1_0`): `offsetDirection="FRONT"`, `target=""` | none seen (below) |

Not lost, corrected 2026-12-21: 03's torso `d1_2` is in the BML of every pass, as `<greta:torso>` in the namespace
`GretaNameSpace`; the first version of this table said it was absent (the check looked for `<torso`). The planner
test (`tests/planner.rs`) compares it like the other signals.

**Timing is the same as without the loopback**, checked when recorded (2026-12-20). For each FML and boundary modality
(head or face) that both runs have, `end_after_audio_ms` here and in
`docs/rust-port/data/java-stage1-timing-2026-12-20.tsv` (direct config, 5 passes) differ by at most 2 ms (07 and 15,
whose gazes are lost here, included). One exception: one head boundary of 13 gave 8671 ms in the direct run against
8664 ms here and in its other direct run (probably another head alternative). The boundary modality of the direct
run comes from that run's Java log, which is not tracked.

## Choices seen in this recording (boundary `s1b_0`, and `s2b_0` for 12)

Head or face in most FML; only head in 02, 06, 16; only face in 14. A head boundary ends about 20 ms later than a face
one in 03, 04, 08, 09, 13, 15; 7 ms later in 16 (against the direct run's face), 6 ms in 11, 5 ms in 01; no
difference in 05 and 07.

## `ssml/`: the SSML Java builds for text the test files do not have

`special.ssml` is what AzureTTS sends to its worker for the speech of `special.xml` (an ampersand, quotes, escaped
brackets, `#!`/`!#`, a carriage return, an `L` boundary without end), produced by Greta's own `Speech.toSSML` through
`SsmlProbe.java` (`AzureTTS.java:275-287`). Record again, never by hand:

    JAVA_HOME=<JDK 8> rust/crates/greta-core/tests/fixtures/ssml/record.sh

Recorded 2026-12-21 with Corretto 1.8.0_514 and the `Util.jar` built on 2026-12-20 (`core/Util` has not changed
since). It shows that `&` becomes `&amp;`, quotes stay as they are, and `<`, `>` (as well as `#!`, `!#`) reach the TTS
as raw brackets.
