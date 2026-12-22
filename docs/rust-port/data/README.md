# Measurements of the Java and Rust cores, for the Rust port

- `java-stage1-timing-2026-12-20.tsv`: 5 passes of the 16 FML of `tests/fml/` on `minimal-headless-activemq` (macOS
  27.3 arm64, Corretto 8u514, replayed TTS, commit `6443561e`), by `rust/crates/greta-bus/scripts/measure_timing.py`
  (instructions in its docstring). One row per request: feedback types in order, start/end feedback times (ms,
  Greta's clock), audio `start at` and bytes. Basis of the stage-1 acceptance proposal
  (`contracts/behavior-realizer-timing.md`). Not edited by hand.
- `java-stage1-timing-2026-12-21.tsv`, `rust-stage1-timing-2026-12-21.tsv`: the stage-1 acceptance run, 5 passes of the 16
  FML, both cores answering the same requests at the same time (same Mac and configuration; `greta-core` of `d2c61ae2`,
  debug build, draws seeded with 1797891817784531000), by the same script with `--shadow-out`. Same columns, plus the
  SHA-256 of the request's audio. Judged by `rust/crates/greta-core/scripts/check_stage1.py`. In pass 2, Java drew the
  short variant of 07.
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
