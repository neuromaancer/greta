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
