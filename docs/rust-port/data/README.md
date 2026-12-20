# Measurements of the Java core, for the Rust port

- `java-stage1-timing-2026-12-20.tsv`: 5 passes of the 16 FML of `tests/fml/` on `minimal-headless-activemq` (macOS
  27.3 arm64, Corretto 8u514, replayed TTS, commit `6443561e`), by `rust/crates/greta-bus/scripts/measure_timing.py`
  (instructions in its docstring). One row per request: feedback types in order, start/end feedback times (ms,
  Greta's clock), audio `start at` and bytes. Basis of the stage-1 acceptance proposal
  (`contracts/behavior-realizer-timing.md`). Not edited by hand.
