# Vendored skills

Skills copied from public repositories into `.claude/skills/`, so that every clone gets the same set without
user-level plugins. They were treated as untrusted third-party content: every `SKILL.md`, reference document and
script was read in full before copying; the two HTML viewers of skill-creator (`eval-viewer/viewer.html`,
`assets/eval_review.html`) were only searched for external URLs and network calls. Nothing was run while vendoring
except `skill-creator/scripts/quick_validate.py` afterwards, on the skills of this folder. The other skills of this folder are the project's own (`greta-build-test`,
`unix-path-fix`, `module-contract`, `java-to-rust-port`, `golden-rules`).

To update one: clone its source outside the repository, read the diff of its folder since the commit below,
copy it over, re-apply the changes listed here, and update this file.

| Skill | Source | Commit copied (repository `HEAD`) | Last commit touching the skill | Copied | License |
|---|---|---|---|---|---|
| `test-driven-development` | https://github.com/obra/superpowers (`skills/test-driven-development`) | `522986dabe61efd8bee711a6ffe30df679cf6195` | `522986da` (2026-12-11) | 2026-12-20 | MIT (`LICENSE`, copied from the repository root) |
| `systematic-debugging` | https://github.com/obra/superpowers (`skills/systematic-debugging`) | `522986dabe61efd8bee711a6ffe30df679cf6195` | `522986da` (2026-12-11) | 2026-12-20 | MIT (`LICENSE`, copied from the repository root) |
| `verification-before-completion` | https://github.com/obra/superpowers (`skills/verification-before-completion`) | `522986dabe61efd8bee711a6ffe30df679cf6195` | `522986da` (2026-12-11) | 2026-12-20 | MIT (`LICENSE`, copied from the repository root) |
| `writing-plans` | https://github.com/obra/superpowers (`skills/writing-plans`) | `522986dabe61efd8bee711a6ffe30df679cf6195` | `522986da` (2026-12-11) | 2026-12-20 | MIT (`LICENSE`, copied from the repository root) |
| `skill-creator` | https://github.com/anthropics/skills (`skills/skill-creator`) | `c82f95bc9d46711013adb11f692bcd915f559ce0` | `b9e19e6f` (2026-04-20) | 2026-12-20 | Apache 2.0 (`LICENSE.txt`, shipped in the skill folder) |

The "last commit" column is the newest commit of the source repository that touches that skill's folder
(the superpowers one covers the four folders together).

## Changes made

All changes are in the files listed; every other file is byte-identical to the source commit.

### superpowers skills (plugin cross-references)

In the plugin these skills refer to each other as `superpowers:<name>`, and to superpowers skills that were not
vendored. References were renamed to the skills of this folder or removed:

- `test-driven-development/writing-good-tests.md`: `(superpowers:writing-skills)` → `(see the \`skill-creator\` skill)`
  (`writing-skills` was not vendored; `skill-creator` is this project's skill for writing and testing skills).
- `systematic-debugging/SKILL.md`: `superpowers:test-driven-development` → `test-driven-development`,
  `superpowers:verification-before-completion` → `verification-before-completion`.
- `writing-plans/SKILL.md`:
  - removed the "Context" line pointing to `superpowers:using-git-worktrees` (not vendored);
  - default plan location `docs/superpowers/plans/` → `docs/rust-port/plans/` (this project's documentation folder);
  - "during brainstorming" → "before planning" (`brainstorming` is a superpowers skill, not vendored);
  - plan header: "REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans"
    → implement task by task with `test-driven-development`, check with `verification-before-completion`
    (neither execution skill was vendored);
  - "Execution Handoff": removed the choice between the two non-vendored execution skills; kept the rule to link the
    plan, ask for review and wait for approval before implementation.

Not vendored from superpowers: its `hooks/` (a session-start hook that injects `using-superpowers`), `index.js`,
the other skills. The trigger rules those hooks provided are written in the repository's `CLAUDE.md` instead.

### skill-creator (project notes)

`skill-creator/SKILL.md`: a "Project notes (Greta)" block added under the title. The skill's instructions and scripts
are unchanged; the notes restrict how they are used here:

- `scripts/run_eval.py`, `scripts/run_loop.py`, `scripts/improve_description.py` run `claude -p` as subprocesses
  (network access and API usage; `run_eval.py` removes `CLAUDECODE` from the environment to nest inside a Claude Code
  session and writes temporary command files into `<project root>/.claude/commands/`) → only after asking the user.
- `eval-viewer/generate_review.py` in server mode runs `lsof -ti :<port>` and sends SIGTERM to whatever listens on
  that port (default 3117) before serving on `127.0.0.1`, then opens a browser → use `--static <file>` only.
- `eval-viewer/viewer.html` loads SheetJS from `cdn.sheetjs.com` and fonts from Google Fonts;
  `assets/eval_review.html` and `scripts/generate_report.py` load Google Fonts → network access when opened.
- The skill creates `<skill-name>-workspace/` next to the skill being tested → keep it outside the repository
  (`.gitignore` also ignores `.claude/skills/*-workspace/`).
- `scripts/quick_validate.py` needs PyYAML, which is not a dependency of the repository:
  `uv run --no-project --with pyyaml python -I .claude/skills/skill-creator/scripts/quick_validate.py <skill dir>`.

## Instructions found while reading and not followed

Reported to the maintainer when vendoring (2026-12-20); none was executed:

- skill-creator: run the description-optimization loop with `claude -p` (network, API usage), open HTML reports in a
  browser, start the review server (kills the process on its port), read `~/Downloads/eval_set.json`.
- systematic-debugging: `find-polluter.sh` runs `npm test` on each test file (JavaScript projects only; harmless,
  local, kept unmodified).
