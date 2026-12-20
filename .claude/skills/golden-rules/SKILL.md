---
name: golden-rules
description: Protects Greta's reference tests. Never re-record tests/golden or tests/tts, never loosen tests/tolerances.toml or the comparison in tests/reference.py, never skip, xfail or delete a reference test to get a green run; stop and ask the user instead. Use this whenever a reference test fails, whenever you are about to edit or run anything under tests/golden, tests/tts, tests/tolerances.toml, tests/reference.py or tests/record.py, and whenever a Rust port's output differs from the golden output, even if the difference looks like noise.
---

# Golden rules

`tests/golden/` and `tests/tts/` are the only executable specification of what Greta does. The Rust port proves
itself by matching them. A reference changed to make a test pass erases exactly the evidence the test exists to
produce, and nobody notices afterwards: the run is green.

## Stop and ask before any of these

- Running `tests/record.py` (with or without `--variant`), or starting Greta with `GRETA_TTS_RECORD`.
- Adding, editing, moving or deleting anything in `tests/golden/` or `tests/tts/`.
- Raising a value in `tests/tolerances.toml`, adding a per-FML override, adding channels to `ignore`, or turning
  on `speech_only` somewhere new.
- Changing how `tests/reference.py` compares (frame shift, coverage, which streams are compared).
- Skipping, marking xfail, deselecting, or deleting a test in `tests/`, or editing `tests/fml/`.

"Ask" means: stop the work, tell the user which test failed and how (the failure text: FML, channel, frames,
gap), what you found about the cause, and what you would change and why; then wait for an explicit yes for
that change. An earlier yes for another change does not carry over.

## What to do instead

1. Read the failure: `tests/output/<name>/` holds the new capture, in the same format as `tests/golden/<name>/`.
2. Use `systematic-debugging` to find why the behaviour changed. The usual causes, from this repository's
   history: two Gretas running (doubled captures), a sentence missing from `tests/tts/`, a Planner draw
   (`docs/determinisme-headless.md`), an actual regression.
3. If the cause is a real regression, fix the code, not the reference.
4. If the new behaviour is intended (the user decided it), the user re-records by hand as `BUILD.md` describes,
   with the reason in the commit message; `meta.json` records the commit, date and machine. A random Planner
   choice gets a **variant** (`record.py <name> --variant <label>`), never a replacement of the main reference.

## For the Rust port

A Rust module matches the Java one when it passes the same `tests/test_reference.py` against the same
`tests/golden/` with the same `tests/tolerances.toml`. A port that needs a looser tolerance does not match yet.
Known differences between Java and Rust go in the module's contract (`docs/rust-port/contracts/`) as open
questions for the user, not into the tolerances.
