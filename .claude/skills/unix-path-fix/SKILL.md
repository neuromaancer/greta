---
name: unix-path-fix
description: Make one Greta Java module run on Linux and macOS without changing what it does - Windows paths in string literals ("Common\\Data\\..."), user.dir + "\\...", path case mismatches, .bat scripts and cmd /c or cmd.exe calls, bare "python". One module per commit series. Use this whenever a module fails off Windows with a missing file, a file name containing backslashes, Cannot run program "cmd" or "python", or when the user asks to make a module portable, Unix-friendly or free of .bat files, even if they do not mention paths.
---

# Unix path fix (one module at a time)

Phase 1 counted 225 lines with `\\` in string literals in 51 Java files, and 77 `.bat`/`cmd.exe` lines in 30 files
(`docs/notes-linux.md`, L6–L7). Most are outside the supported configs. Fixing them module by module keeps each
change small enough to review and to prove with the tests, and keeps unrelated modules out of the blast radius.

## 1. Pick the module and check it matters

```bash
uv run python tools/module_inventory.py <Module>   # supported configs that need it, modules that need it
```

If no supported config uses it, ask the user before fixing it: unsupported modules get archived
(`docs/attic.md`), not fixed. Per `CLAUDE.md`, write or check its contract first (`module-contract`): a path fix
must leave the contract unchanged, and the contract is how you show it did.

## 2. Find every occurrence in that module

```bash
M=auxiliary/<Module>    # or core/<Module>
grep -rn '\\\\' --include=*.java "$M/src"                           # backslashes in literals (ignore regex escapes)
grep -rn -E '"cmd"|cmd\.exe|/c"|\.bat"|"python"' --include=*.java "$M/src"
grep -n '\\\\' "$M/nbproject/project.properties"                     # build paths
```

Also compare the case of every path in `nbproject/project.properties` with the real folder and jar names
(Windows ignores case, Linux does not: L1 was `Cereproc` vs `CereProc`).

## 3. Fix with the patterns already used in this repository

- Paths: build them with `java.nio.file.Paths.get("Common", "Data", "AzureTTS")` and `resolve(...)`, or
  `new File(dir, name)`; `toString()` only where an API needs a `String`. Keep them relative to `bin/`, Greta's
  working directory (`run.sh` and `run.bat` `cd` there).
- `user.dir + "\\x.xml"` → `Paths.get(System.getProperty("user.dir"), "x.xml")`.
- `new ProcessBuilder("cmd", "/c", "something.bat")` → run the real program directly. For Python:
  `new ProcessBuilder("uv", "run", "--project", ".", "python", "-u", script)` with `directory(...)` set, as
  `AzureTTS.pythonScript` does (commit `acf14556`). A `.bat` that only activated conda disappears with it.
- `"python"` → `uv run python` (Ubuntu has no `python`, and Greta's Python goes through uv only).
- `project.properties`: forward slashes, paths relative to the repository.
- Do not change behaviour while you are there: no renamed parameters, no new features, no refactor. A missing
  `null` check that crashes off Windows (L4) is part of the fix only if it is the same failure; say so.

Leave the old `.bat` files in place unless the user asks to remove them; removed ones are listed in
`docs/attic.md`.

## 4. Verify

```bash
ant -f build-all.xml && uv run pytest tests/test_configs.py
find bin -name '*\\*'        # after running the module: no file may have a backslash in its name
```

Then the reference tests (`greta-build-test`) if the module is on the `minimal-headless-activemq` path; they
must pass on Linux and Windows (CI) with the goldens untouched (`golden-rules`). For a module the tests do not
exercise, say exactly how you checked it and mark anything you could not run as unverified.

## 5. Record and commit

- Update the L6/L7 rows of `docs/notes-linux.md` with what is now fixed.
- One small commit per concern, e.g. `fix: <Module>: portable paths for <files>` and
  `fix: <Module>: start <tool> without cmd and .bat`. Run the gates in `CLAUDE.md` first.
