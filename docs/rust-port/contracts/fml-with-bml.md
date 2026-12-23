# Contract: FML whose BML counts too (the way in of the turn manager and the counsellor)

Status: reviewed (2026-12-23, by the maintainer; every proposal accepted)
Source: `load` in
`auxiliary/TurnManagement/src/greta/auxiliary/TurnManagement/TurnManagementModel.java:537-616` (`T` below) and
`auxiliary/LLM/src/greta/auxiliary/llm/LLMFrame.java:223-378` (`L`); the FML File Reader does the same. Planner:
`core/BehaviorPlanner/src/greta/core/behaviorplanner/Planner.java`. BML:
`core/Signals/src/greta/core/signals/BMLTranslator.java` (`B`). Used by supported configs: MODIFF_VQ (turn manager,
counsellor); the FML File Reader of the others.

## Role

An FML document has a `<bml>` part and a `<fml>` part. The ActiveMQ receivers make intentions of it, and of the `<bml>`
part they use the speech, its boundaries and its pitch accents only (`fml-to-intentions.md`). The modules above read the
`<bml>` part a second time, as **signals**, and give the Planner both: `performIntentions(intentions, id, mode,
signals)` (`T:612`, `L:369`). The Planner starts from these signals and adds those it chooses for the intentions
(`Planner.java:240-244`).

So a `<head>` in the BML moves the head on this way, and does nothing on the other. The three nods of the turn manager
are such documents: `bin/Examples/DemoEN/backchannel/woz_nod_{short,long,long_twice}.xml` have an empty `<fml>`.

## Inputs

An FML document, a mode and an id:

| | Turn manager | Counsellor |
|---|---|---|
| Document | a file of `bin/Examples` | made from a sentence (`mi-counselor.md`) |
| Mode | always `blend` (`T:533-535`) | `replace` for the first sentence, then `append` |
| Id | the file's name without `.xml` (`T:539`), and a number | `fml_mistral_midSentence`, or `fml_endSentence` (`L:230-236`), and a number |
| `reaction_type`, `reaction_duration`, `social_attitude` of the root | read (`T:598-606`) | read (`L:316-324`) |

A `composition` in the document is ignored: the mode is the module's (`T:596`, `L:314`).

**The second reading** is not of the document but of a copy of it, line by line (`T:658-684`, `L:184-210`): lines that
contain `fml`, `<?xml`, `<rest`, `<certainty`, `<emotion`, `<performative`, `<iconic`, `<deictic` or `<beat` are left
out, and a `<description>` line is added after each `<speech`. The copy is written beside the program on every request.

## What a nod gives (measured 2026-12-22)

`<head id= start= end= lexeme="NOD"/>` becomes a head signal (`B:805-848`). The Realizer takes the first movement of
the head library with that lexeme (`core/Signals/src/greta/core/repositories/SignalFiller.java:98-124`,
`HeadLibrary.java:202-213`), without a random draw: each file played twice gives the same movement.

Greta's own Planner, Realizer and body performer, character Camille:

| Document | As a receiver does | As these modules do |
|---|---|---|
| `woz_nod_short.xml` (three nods in 1 s) | no body frame | 7 head poses at 0, 0.15, 0.3, 0.45, 0.6, 0.8, 1.0 s; 26 or 27 frames; tilt 0 to 628 |
| `woz_nod_long.xml` | no body frame | 4 head poses at 0, 0.556, 0.944, 1.5 s; 38 frames; tilt 0 to 1,745 |
| `woz_nod_long_twice.xml` | no body frame | 38 frames; tilt 0 to 1,507 |
| `continuer_oui.xml`, `tests/fml/01-salutation.xml` | one speech, computed once | **two speeches `s1`, computed twice**, two sounds at the same time |

## Outputs

As for any request: frames, sound, feedback. The feedback rules are the same, by the words in the id
(`behavior-realizer-callbacks.md`): nothing is said of `midSentence`, but `fml_endSentence`, `woz_nod_short` and
`continuer_oui` do get `start` and `end`.

## Timing and threads

On the caller's thread, the synthesis included. Neither the Planner nor the Realizer has a lock on this way: two
requests of two threads run side by side, and the first one ready is the first one placed.

## State, side effects, randomness

- Files written in the program's folder on every request: `fml_to_bml_model.xml` (turn manager), `fml_to_bml.xml`,
  `fml_mistral.xml` (counsellor). Three of the kind are tracked in git (`bin/fml_to_bml_model.xml`,
  `bin/fml_to_bml_turnmgmt.xml`, `bin/fml_to_bml_woz.xml`); the port writes none.
- The Planner's random draws, as for every request (`behavior-planner.md`).

## Observed by

Nothing in `tests/golden`: the tests send FML by the receiver. Recorded from Greta's own classes, 2026-12-23
(`rust/crates/greta-core/tests/fixtures/ways/`): the three nods, what the planner hands on for each of the 15 documents
of the turn manager, and a turn shift.

## Known bugs, and what the port does (proposed)

| # | Bug | The port |
|---|---|---|
| 1 | The speech is in the document twice, as an intention and as a signal: **two syntheses**. Two sounds are placed at the same moment; Java's own player plays only one of them (`core/Util/src/greta/core/util/audio/AudioTreeNode.java:55-100`), but a client of the topics would get both | **fixed**: the speech of the BML is left out when the intentions have it |
| 2 | The copy is made by line, so what counts depends on where the lines break: a `<head>` on the line of a `<beat>` disappears | **not reproduced**: the port reads the document once and leaves out the same elements. Same result for the files these modules play (checked when recorded) |
| 3 | All requests write the same files, without a lock: two at once can read each other's | **gone**: no files |

## What the core has and lacks

`greta-core` has the head library with its lexemes and plays head signals
(`rust/crates/greta-core/src/spine.rs:587-588`). Missing: reading `<head>` from the BML, and a request that starts from
signals.

Which other BML elements are needed? The files that the turn manager plays contain, in the BML, only `<head>` or
`<speech>`; the counsellor's documents only `<speech>` with a boundary. Proposed: only `<head>`. Another element is
refused with a message, as in step 8, never ignored in silence.

## Open questions / unverified

- Do documents sent **by clients** get this way in too? The port could then play a `<head>` from `greta.input.FML`,
  which Java ignores. Proposed: no, unchanged.

## Rust core: result

`fml::parse_with_bml` and the core's own requests (`Service::{submit,play_now,silence}`), 2026-12-23, macOS:

- The nods give Java's body frames, each value within ± 1, one over the other included. The 15 documents hold the same
  heads as in Java, and each speech once.
- A nod does not wait for a sentence that is being made, as in Java, where each request has a thread of its own.
- An `end` comes when everything that plays is over: the one of a nod over a sentence comes with the one of the
  sentence, as in Java (`behavior-realizer-callbacks.md`).
- The ids have `-` for `_`, and a number: `woz-nod-short-0`. The frame messages add `_<number>` to an id, and a client
  cuts it off.
- A cancel of a client stops these requests too, but cannot name one: in Java they do not go through the receiver.
