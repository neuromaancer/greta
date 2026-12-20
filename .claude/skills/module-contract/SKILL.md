---
name: module-contract
description: Write the contract of one Greta module before changing or porting it - identity, inputs, outputs, exact message formats (destination, headers, body), ports, parameters, threads and timing, side effects, randomness, and how its output is observed in the tests - every claim backed by a file:line or a captured message. Use this before touching any Java module (fix, refactor, path fix, port), before writing its Rust replacement, and whenever someone asks what a module sends, expects or does, even for a change that looks small.
---

# Module contract

A Rust replacement can only be judged "the same" against something written down. The contract is that
something: it describes what the Java module does today, bugs included, so that the port, the side-by-side run
and the reviewer all compare against one text. Write it before any code; get the user's review before porting.

## Where

`docs/rust-port/contracts/<module>.md`, one file per Modular module (kebab-case name, e.g.
`activemq-fap-sender.md`). Update it in the same commit as any change that alters the contract.

## How to gather the facts

- `uv run python tools/module_inventory.py <Folder>`: jar, `Modular.xml` libs and modules, supported configs.
- `bin/Modular.xml`: the `<module>` (class, lib, `<parameter>` defaults) and every `<connector>` naming it.
- The supported configs (`tests/supported_configs.txt`): which instances, which parameter values, which
  connections.
- The Java source: the emitter/performer interfaces it implements, what it calls on its listeners, threads it
  starts, clocks it reads (`Timer`), files and processes it opens, `Math.random()`.
- Its real traffic when it talks to the broker: subscribe with the Python client (`clients/python`) to the
  destination and record a few messages for one FML from `tests/fml/`. Captured examples beat reading code.

Every statement cites `path:line`, a config, or a captured message. What you could not confirm is written as
**unverified**, with what would confirm it. Do not guess and do not tidy: if the module does something odd,
the contract says so and lists it under known bugs.

## Template

```markdown
# Contract: <Modular module name>

Status: draft | reviewed (<date>, by <who>)
Source: `<path>` (class `<fqcn>`), jar `<jar>`; Modular lib `<id>`
Used by supported configs: <list>

## Role
One paragraph: where it sits in FML → Planner → Realizer → performers → outputs.

## Inputs
| From | Mechanism | Type / format | Notes |
(Java interface + Modular connector, or broker destination / TCP port / file.)

## Outputs
| To | Mechanism | Type / format | Notes |
For each broker or network output: transport and port, destination, every header (name, type, meaning),
body encoding, one captured example.

## Parameters
| Name | Where set | Default | Effect |

## Timing and threads
Clock (frames are 40 ms, 25 fps), when it emits relative to its input, threads, buffering, ordering guarantees,
what happens on cancel / stop / a request id containing `stop` or `renew`.

## State, side effects, randomness
Files and processes, caches kept across requests, every random draw and whether the test configs fix it.

## Observed by
Which streams of `tests/golden/` cover this module's behaviour (FAP, BAP, audio, feedback), which FML exercise
it, and what the tests cannot see.

## Known bugs (kept by the port)

## Open questions / unverified
```

## Done when

The template is filled, every line is sourced or marked unverified, the open questions are listed for the
user, and the user has reviewed it. Only then does `java-to-rust-port` start.
