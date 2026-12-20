---
name: greta-build-test
description: Compile Greta, start it headless with replayed TTS, and run its three test layers (unit, configs, reference) plus the Rust workspace checks, avoiding the known pitfalls of BUILD.md and docs/notes-linux.md. Use this whenever you are about to run ant, ./run.sh or run.bat, uv run pytest, cargo test/clippy/fmt, or tests/wait_greta.py; whenever Greta does not start, does not answer, or every capture is doubled; and whenever the user says "build it", "run the tests", "does it still work", even without naming a command.
---

# Build and test Greta

Greta is a Java 8 program driven from Python over an embedded ActiveMQ broker; the Rust port lives in `rust/`.
`BUILD.md` is the full reference; this skill is the short path plus the traps that cost the most time.

## Prerequisites

- **JDK 8** through `JAVA_HOME` (Temurin 8). `build-all.xml` refuses a newer Java, and `run.sh`/`run.bat` run
  Greta on whatever Java the terminal has: check `"$JAVA_HOME/bin/java" -version` says `1.8`.
- **Ant 1.10+**, **uv** on the `PATH` (a freshly installed uv is not on the `PATH` of the shell that installed
  it: `source ~/.local/bin/env` or a new terminal), and **cargo** for `rust/`.
- macOS is not covered by `BUILD.md` or the CI (Windows and Linux only): treat anything Greta-side on macOS as
  unverified and say so.

## Compile

```bash
ant -f build-all.xml            # ~40 s; jars -> bin/, bin/Common/Lib/Internal/ (ignored by git)
ant -f build-all.xml clean
```

A fresh clone has no jars: compile before the first launch or before `tests/test_configs.py`.

## The test layers

Run them in this order; each one is cheaper than the next and catches different breaks.

1. **Unit** (no Greta, no jars):
   ```bash
   uv run pytest                                  # Python client unit tests
   (cd rust && cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test)
   ```
2. **Configs** (needs the compiled jars, not a running Greta): every module and connector of
   `tests/supported_configs.txt` is declared in `bin/Modular.xml`, with its jars and classes.
   ```bash
   uv run pytest tests/test_configs.py
   ```
3. **Reference** (needs a running Greta): each `tests/fml/*.xml` is played and its FAP, BAP and audio are
   compared with `tests/golden/` under `tests/tolerances.toml`.
   ```bash
   GRETA_TTS_REPLAY=tests/tts ./run.sh minimal-headless-activemq > greta.log 2>&1 &   # Linux/macOS/Git Bash
   uv run python tests/wait_greta.py              # returns once Greta answers 01 with audio (~20 s)
   GRETA_REQUIRED=1 uv run pytest tests/          # ~2 min; without GRETA_REQUIRED a missing Greta only skips
   ```
   PowerShell: `$env:GRETA_TTS_REPLAY = "tests/tts"; .\run.bat minimal-headless-activemq`.
   With Greta running, the Rust bus checks too (ignored by a plain `cargo test`):
   ```bash
   (cd rust && cargo test -p greta-bus --test live -- --ignored --test-threads=1)
   (cd rust && cargo run -q -p greta-bus --bin greta-capture -- --out /tmp/cap ../tests/fml/*.xml)
   uv run python rust/crates/greta-bus/scripts/compare_golden.py /tmp/cap   # Rust captures vs tests/golden
   ```
   No display (SSH, CI): `xvfb-run -a ./run.sh ...`. Stop the Greta you started when you are done (by its PID).
   Or start it with the Rust launcher (verified on macOS only): it refuses to start while 61613/61616 is in use,
   reports readiness, and stops Greta cleanly on Ctrl+C or `kill <launcher pid>`:
   ```bash
   (cd rust && cargo build -q -p greta-launcher)
   GRETA_TTS_REPLAY=tests/tts rust/target/debug/greta-launcher --wait --log greta.log minimal-headless-activemq &
   ```

Before any commit on this branch, run the unit layer; run layers 2–3 too when the change can affect the
Java build or Greta's runtime behaviour. Report each layer's real result, failures by name.

## Known pitfalls

- **Only one Greta at a time.** Two Gretas both answer every FML and every capture is doubled (a WSL2 Greta
  also answers Windows, through port forwarding). Before starting one, check nothing listens on 61613:
  `lsof -nP -iTCP:61613 -sTCP:LISTEN` (Unix), `Get-NetTCPConnection -LocalPort 61613 -State Listen` (Windows).
- **Ports.** Embedded broker: OpenWire 61616 (Greta's own modules), STOMP 61613 (Python client, Rust port).
  Unity/Thrift: FAP 9700, BAP 9070, audio 9007, commands 9912. On Windows, 61613/61616 can be held by another
  program (Windows' temporary port range): the broker then fails silently and `wait_greta.py` waits forever.
- **The broker port opens before the modules are ready**: wait with `tests/wait_greta.py`, never a fixed sleep.
- **TTS.** Without `GRETA_TTS_REPLAY` Greta calls Azure (needs `bin/Common/Data/AzureTTS/SPEECH_KEY.txt`);
  without a key every sentence fails with no audio. A sentence never recorded in `tests/tts/` fails explicitly
  in replay mode: that is a missing recording, not a flaky test (see `golden-rules`).
- **Startup errors that are normal**: two XML errors in `bin/Modular.xml`, an `IniManagerFrame`
  `NullPointerException`, "Failed to load parameter" for InterruptionClicker/TurnManagementWoZ.
- **Blank Swing windows under WSLg** (L3): resize the window; harmless for tests.
- **Removing a module**: `ant -f build-all.xml clean` *before* `git rm`, or its stale jar keeps the local build
  working while a fresh clone breaks.
- **`build.xml` at the root is obsolete**: always `build-all.xml`.
- **Determinism**: two runs never give identical files (Azure samples, body noise, Planner draws). Compare with
  the reference harness and its tolerances, never byte for byte.
- **`.venv/` and `rust/target/`** are local and ignored; do not commit them.

When something here fails, switch to the `systematic-debugging` skill; before touching `tests/golden`,
`tests/tts` or `tests/tolerances.toml`, read `golden-rules`.
