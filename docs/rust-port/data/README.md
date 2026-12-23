# Measurements of the Java and Rust cores, for the Rust port

- `java-stage1-timing-2026-12-20.tsv`: 5 passes of the 16 FML of `tests/fml/` on `minimal-headless-activemq` (macOS
  27.3 arm64, Corretto 8u514, replayed TTS, commit `6443561e`), by `rust/crates/greta-bus/scripts/measure_timing.py`
  (instructions in its docstring). One row per request: feedback types in order, start/end feedback times (ms,
  Greta's clock), audio `start at` and bytes. Basis of the stage-1 acceptance proposal
  (`contracts/behavior-realizer-timing.md`). Not edited by hand.
- `java-stage1-timing-2026-12-21.tsv`, `rust-stage1-timing-2026-12-21.tsv`: the stage-1 acceptance run, 5 passes of the
  16 FML, both cores answering the same requests at the same time (same Mac and configuration; `greta-core` of
  `d2c61ae2`, debug build, draws seeded with 1797891817784531000), by the same script with `--shadow-out`. Same columns,
  plus the SHA-256 of the request's audio. Judged by `rust/crates/greta-core/scripts/check_stage1.py`. In pass 2, Java
  drew the short variant of 07.
- `java-07-variants-2026-12-21.tsv`, `rust-07-variants-2026-12-21.tsv`: 60 passes of `07-emotion-tristesse` alone, right
  after, in the same session: how often each core draws the short variant, and how long it is.
- `stage2-2026-12-22.tsv`: the stage-2 acceptance run (body frames), 5 passes of the 16 FML, both cores answering the
  same requests at the same time (macOS 27.3 arm64, `minimal-headless-activemq`, replayed TTS; `greta-core` of
  `dc4826a7`, release build, draws seeded with 1797943426736206000). Captured by
  `rust/crates/greta-core/scripts/capture_stage2.py`, one row per request written by `check_stage2.py --tsv`: start of
  the audio on each core's clock (s), body frames, values compared with Java's (0 for 07 and for a request that starts
  20 ms into a frame), largest gap, spread of the frames' delays (ms), problems. The captures themselves (every frame
  of both cores) are not kept in the repository.
- `java-stage2-timing-2026-12-22.tsv`, `rust-stage2-timing-2026-12-22.tsv`: right after, in the same session, 5 passes
  of `measure_timing.py` (columns of 2026-12-21), judged by `check_stage1.py`: the body frames do not change stage 1.
- `stage3-2026-12-22.tsv`: the stage-3 acceptance run (face frames), 5 passes of the 16 FML, both cores answering the
  same requests at the same time (macOS 27.3 arm64, `minimal-headless-activemq`, replayed TTS; `greta-core` of
  `e9fc54a2`, release build, draws seeded with 1797956054185168000). Captured by
  `rust/crates/greta-core/scripts/capture_stage3.py`, one row per request written by `check_stage3.py --tsv`: start of
  the audio on each core's clock (s; `nan` for a laugh), face frames sent for the request, problems. The captures
  themselves are not kept in the repository.
- `java-stage3-timing-2026-12-22.tsv`, `rust-stage3-timing-2026-12-22.tsv`: the audio and the feedback of the same
  requests, written by the same script (columns of 2026-12-21), judged by `check_stage1.py`.
- `stage4-java-2026-12-22.tsv`: what the Java core does with cancels and with `replace`, `append`, HALT and OVERLAP: 29
  scenarios on one running Greta (macOS 27.3 arm64, `minimal-headless-activemq`, replayed TTS), one run each, for
  `contracts/cancel-and-composition.md`. One row per message sent, per audio and feedback message received, and per
  request and stream of frames (number of frames, first and last): scenario, seconds since the first request, event,
  request, Greta's clock (s; for an audio message its `start at`). Written by a temporary script; the frames are not
  kept.
- `stage4-2026-12-22.tsv`: the stage-4 acceptance run, 3 passes of 28 of these scenarios (all but `an id with stop`,
  which the Rust core refuses), both cores answering the same messages at the same time (macOS 27.3 arm64,
  `minimal-headless-activemq`, replayed TTS; `greta-core` of `e4e39c7b`, release build, draws seeded with
  1797963020804005000). Captured by `rust/crates/greta-core/scripts/capture_stage4.py`, one row per scenario played
  written by `check_stage4.py --tsv`: the feedback of each core in order, the longest time from a cancel to its rest
  pose (ms; empty without one), problems. The captures themselves are not kept in the repository.
- `broker-activemq-2026-12-22.tsv`: what Greta's embedded ActiveMQ 5.15.10 answers to a STOMP client, for
  `contracts/stomp-broker.md` (macOS 27.3 arm64, Corretto 8u514, `minimal-headless-activemq`, replayed TTS). Written by
  `rust/crates/greta-bus/scripts/probe_broker.py --greta`: scenario, case, answer (frames on one line, ids and times
  masked). Lines that begin with `~` are measurements, the others are meant to be the same on every run.
- `broker-rust-2026-12-22.tsv`: the same questions to the Rust broker alone (`greta-bus/examples/broker.rs`, release
  build, macOS 27.3 arm64). The last two lines, those of `--greta`, are from `greta-core` alone. The differences and
  their rules are in the same contract.
- `step8-2026-12-22.tsv`: the acceptance of step 8 on the FML of the repository: 185 different documents of
  `bin/Examples` and `tests/fml`, one pass, both cores answering the same requests at the same time with the same
  made-up voice (`rust/crates/greta-core/examples/made_up_voice.rs`; macOS 27.3 arm64, `minimal-headless-activemq`;
  `greta-core` release build of `3cff7533`, draws seeded with 1797972168025565000, and for the 9 documents that it
  refused (002, 130, 132, 133, 135, 136, 138, 139, 141) of `96bf6d9c`, 1797973013079553000). Captured by
  `capture_stage3.py --folder`. Per document: its first path and how many copies there are; the feedback of each core;
  bytes of Java's audio, and whether the core's are the same; `end - start` of each core (ms); body and face frames of
  Java that some draw of the port gives (the face from the 4th on), and how many values these have, all of them equal.
  Empty: no frame to compare.
- `step9-lena-2026-12-23.tsv`: LENA instead of Camille: one pass of the 16 FML, both cores answering the same requests at
  the same time (macOS 27.3 arm64, `minimal-headless-activemq` with `Common/Data/characters/Lena.ini` as its character,
  replayed TTS; `greta-core` release build of `96bf6d9c`, draws seeded with 1797983289103702000). Captured by
  `capture_stage3.py`, compared by `tests/live_draws.rs` and `tests/live_faces.rs` with `GRETA_CHARACTER`. Columns of
  `step8-2026-12-22.tsv`, and how many values are 1 off.
- `step9-stage3-2026-12-23.tsv`, `step9-stage4-2026-12-23.tsv`: the checks of stages 3 and 4 again at the end of step 9,
  with every way in off: 5 passes of the 16 FML and 3 passes of the 28 scenarios, both cores answering the same messages
  at the same time (macOS 27.3 arm64, `minimal-headless-activemq`, replayed TTS; `greta-core` release build of
  `86c44c5b`, draws seeded with 1797990339226326000 and 1797990886089889000). Columns of `stage3-2026-12-22.tsv` and
  `stage4-2026-12-22.tsv`.
