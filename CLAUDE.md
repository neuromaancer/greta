# Greta: rules for Claude Code

Facts that always hold and the rules for when to use which skill. Details live in `BUILD.md`, the skills
in `.claude/skills/` and `docs/rust-port/`.

## Branch and attribution

- Work only on the `rust-port` branch. Never commit to `master`. Never push unless the user asks.
- Commit with the user's own git identity only. If `git config user.name` or `git config user.email` is empty,
  stop and ask; never set them.
- No AI attribution anywhere: no `Co-Authored-By: Claude` (or any AI) trailer, no "Generated with Claude Code"
  line, in commit messages or PR descriptions. `.claude/settings.json` turns Claude Code's attribution off;
  the `commit-msg` hook in `tools/git-hooks/` refuses such messages
  (enable once per clone: `git config core.hooksPath tools/git-hooks`).
- Code, comments, docs and commit messages are in English.

## Building and running

- JDK **8** only (`JAVA_HOME`); `build-all.xml` refuses a newer Java.
- Compile: `ant -f build-all.xml` (never the old root `build.xml`). Jars are not tracked: compile after cloning.
- Run: `./run.sh <alias>` (Linux, macOS, Git Bash) or `run <alias>` (Windows), aliases from
  `bin/Configurations/Minimal/`. Headless test config: `minimal-headless-activemq`.
- **Only one Greta at a time** (port 61613 must have a single listener), or every capture is doubled.
- Python goes through uv only (`uv add`, `uv run`), never `pip install`.

## Tests (three layers)

1. Unit: `uv run pytest`, and in `rust/`: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`.
   All four at once: `just check` (`justfile`); without `just`, the commands themselves.
2. Configs (compiled jars, no Greta): `uv run pytest tests/test_configs.py`.
3. Reference (running Greta): `GRETA_TTS_REPLAY=tests/tts ./run.sh minimal-headless-activemq`, then
   `uv run python tests/wait_greta.py` and `GRETA_REQUIRED=1 uv run pytest tests/`.

Before every commit: layer 1 in full (all four commands). Layers 2 and 3 too when the change can affect the Java
build or what Greta does.

## Working rules

- Before adding any dependency, check its current version and maintenance with `cargo search` and docs.rs (or
  PyPI for Python); never write a version from memory.
- One module per commit series; small commits; a commit never mixes moving code with changing behaviour.
- Mark anything not checked as **unverified**. Do not guess.
- Proprietary CereProc files (SDK, voices, licences) are never committed; their paths come from environment
  variables.
- No porting code until the user has approved `docs/rust-port/plan.md`.

## Skills: when to use which

Use the project skills of `.claude/skills/` by their bare names, not plugin or user-level skills with similar
names (e.g. not `agent-protocols:test-driven-development`).

| When | Skill |
|---|---|
| Before writing any implementation code (Rust, Java, Python) | `test-driven-development` |
| On any failure: test, build, runtime, unexpected output | `systematic-debugging` |
| Before saying anything is done, fixed or passing; before committing | `verification-before-completion` |
| Before touching any Java module (fix, refactor, port) | `module-contract` |
| Before touching `tests/golden`, `tests/tts`, `tests/tolerances.toml`, `tests/reference.py`, `tests/record.py`, or when a reference test fails | `golden-rules` |
| Compiling, launching Greta, running any test layer | `greta-build-test` |
| Making a Java module run off Windows (`\\` paths, `.bat`, `cmd`) | `unix-path-fix` |
| Implementing a Rust replacement for a Java module | `java-to-rust-port` |
| Writing a multi-step plan before code | `writing-plans` |
| Creating or changing a skill | `skill-creator` |

Third-party skills, their sources and local changes: `.claude/skills/VENDORED.md`.
