---
name: java-to-rust-port
description: Port one Greta Java module to Rust under rust/ following its reviewed contract - test-first from captured messages, run side by side with the Java module over the ActiveMQ/STOMP boundary, compare with the golden references, and switch only when the outputs match. A port commit never changes behaviour. Use this whenever you implement a Rust replacement for a Java module, add or change a crate under rust/crates, wire a Rust module into a Greta config, or compare Rust output with Java output - but only once docs/rust-port/plan.md is approved by the user.
---

# Java → Rust port of one module

The port is module by module so that Greta keeps working at every commit: the Rust module joins the running
system through the broker, proves it produces what the Java module produces, and only then takes its place.

## Preconditions (stop and ask if one is missing)

1. `docs/rust-port/plan.md` is approved by the user, and this module is next in its order.
2. `docs/rust-port/contracts/<module>.md` exists and is reviewed (`module-contract`).
3. The behaviour is observable: the contract's "Observed by" names the golden streams that cover it. If nothing
   in `tests/golden/` covers it, say so and agree with the user how it will be checked before writing code.

Work on the `rust-port` branch only; no other branch, no push, unless the user asks.

## Steps

1. **Fixtures.** Record real input and output messages of the Java module for a few `tests/fml/` files (Python
   client, replayed TTS) and keep the small ones under the crate's `tests/fixtures/`. Never edit them by hand.
2. **Tests first** (`test-driven-development`): parsing and encoding of every message in the contract, then the
   module's behaviour on the fixtures. Watch each test fail before writing the code.
3. **Dependencies**: before adding any crate, check its current version and maintenance with `cargo search
   <name>` and its docs.rs page; write the version you found, never one from memory. Note the check in the
   commit message.
4. **Implement** in the crate named by the plan. Keep the Java behaviour, including its known bugs: fixing one is a
   separate, later commit that changes Java and Rust (or the switched config) together, with the user's go-ahead.
5. **Side by side.** Run Greta (`greta-build-test`) and the Rust module together on the bus as the plan's
   "Side-by-side" section describes (the Rust module publishes where it does not disturb Greta's consumers),
   capture both, and compare them with `tests/reference.py` and the unchanged `tests/tolerances.toml`.
6. **Golden.** With the Rust module in place of the Java one, the 16 reference tests pass on Linux and Windows
   against the unchanged `tests/golden/`. Any difference: `systematic-debugging`, and `golden-rules` before
   touching anything under `tests/`.
7. **Switch** in its own commit: the config change that replaces the Java module, nothing else. The Java module
   stays in the repository until the user decides to archive it (`docs/attic.md` procedure).

## Commits

- Small, one concern each, in a series for this module: contract → fixtures and tests → implementation →
  side-by-side harness → switch.
- A commit either moves code or changes behaviour, never both.
- Before each commit, the gates of `CLAUDE.md`: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`,
  `cargo test`, `uv run pytest`; plus the reference tests when the commit changes what runs.
- `verification-before-completion` before saying a step is done: quote the command and its result.
