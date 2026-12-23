# Contract: TurnManagementModel (nods, "oui", and being interrupted)

Status: reviewed (2026-12-23, by the maintainer; every proposal accepted)
Source: `auxiliary/TurnManagement/src/greta/auxiliary/TurnManagement/TurnManagementModel.java` (`T` below; class
`greta.auxiliary.TurnManagement.TurnManagementModel`), `Server.java` beside it (`V`); Modular module
`bin/Modular.xml:1195`, connector `TurnManagerModelToIntentionPerformer` (`:1861`).
The model: `bin/Common/Data/TurnManagement/RealTimeGreta.py` (`P`), Sam VAP, stays Python.
Used by supported configs: MODIFF_VQ.

## Role

Sam VAP listens to the user and looks at the features of OpenFace. It decides when the agent should nod, say "oui", or
stop speaking, and sends one word for it. This module plays the document that goes with the word.

## Inputs

| From | Mechanism | Format |
|---|---|---|
| `RealTimeGreta.py` | TCP; Greta **listens** on 5961, on every address of the machine (`T:150-176`, `V:96-104`) | one word per line, UTF-8, `\r\n` (`P:1220`) |
| the same | TCP, Greta listens on 5960 (`T:146-167`) | nothing is read |

**The exchange on 5961**: the model connects to the machine's **name**, not to `localhost` (`P:1741`), first to 5960,
then to 5961, one attempt each (`P:1186-1196`); Greta answers `ok` (`T:176-177`); the model then says a line that
contains `Generator started` (`P:1236-1239`, `T:221-235`). From then on each word is answered `ok` (`T:238-257`), and
the model waits for it before it goes on (`P:1220-1221`). `nothing` is sent when there is nothing to do.

| Word | What is played (`T:389-422`) |
|---|---|
| `shortNod`, `longNod`, `longNodTwice` | `bin/Examples/DemoEN/backchannel/woz_nod_{short,long,long_twice}.xml` (`T:96-98`) |
| `continuerBC` | one of the six files of `bin/Examples/DemoFR/backchannel/verbal_backchannel/continuer` |
| `assessmentBC` | one of the six of `…/assessment` |
| `turnShift` | silence, below |
| `nothing` | nothing |
| anything else | a line on the output |

## Outputs

| To | Mechanism | Format |
|---|---|---|
| Behavior Planner | `performIntentions(intentions, id, blend, signals)` | `fml-with-bml.md` |
| Behavior Planner, for `turnShift` | `performIntentions(intentions, id, mode)` | an empty speech; mode `replace`, `HALT`, `SHORT`, `neutral`; id `TurnManagementModel_HALT` and a number (`T:490-522`) |
| the model | 5961 | `ok`; at the end `kill`, over and over, until its process has ended (`T:179-197`) |
| the model | 5960 | nothing in this configuration (below) |

**`turnShift` only counts while the agent speaks** (`T:482-486`): a sentence whose sound is playing. Then it does what
a client's `replace` with `HALT` does (`cancel-and-composition.md`).

The body stops as well, because the TTS answers the empty speech with something: `AzureTTS` with three pauses of 0.1 s
(`AzureTTS.java:410-418`), CereProc with the end of the sentence that it interrupts (`CereProcTTS.java`, read, not run).
With a speech that has no phonemes and no sound, the body performer does nothing
(`AnimationKeyframePerformer.java:152-155`) and she would go on waving (observed 2026-12-23,
`rust/crates/greta-core/tests/fixtures/ways/`). The port plays the three pauses.

**The choice of a file** (`T:294-384`): one random draw. In French, by how often the word was said in the training
data; otherwise all alike:

| continuer | Weight | assessment | Weight |
|---|---|---|---|
| oui | 953 | ah | 225 |
| ouais | 931 | super | 18 |
| ok | 516 | oh | 13 |
| tresbien | 258 | genial | 10 |
| hmm | 191 | incroyable | 4 |
| daccord | 182 | cestfou | 4 |

French means that the *language* is `FR` when the module starts (`T:279-292`), which it is not by default
(`modiff-vq-config.md`, "The character"). The files are the French ones in both cases (`T:101-104`).

## Parameters

None that work: `setHost` and `setPort` of the window do nothing (`TurnManagementFrameModel.java:236-239`), the ports
are fixed.

## Timing and threads

The model is started by a `.bat` with the module (`TurnManagementFrameModel.java:37`, `T:212-215`). One thread reads;
each word is played on a thread of its own, so the answer `ok` does not wait for the synthesis.

## State, side effects, randomness

Counters for the window. One draw per backchannel; the Planner's own draws. Files: `fml-with-bml.md`, and
`TurnManagementModel_halt_temp.xml`, written and deleted at each `turnShift`.

## Observed by

Nothing in `tests/golden`. The documents: recorded by Greta's own classes (`fml-with-bml.md`). The exchange: a fake
model in the tests.

## Rust core: result (2026-12-23)

`ways/turns.rs` knows what goes with a word, `ways/mod.rs` does it (`tests/ways_turns.rs`, `tests/program.rs`). The nods
give the frames of Java, ±1 unit. The bugs are fixed or kept as the table below proposes.

- A nod and the silence of a `turnShift` do not wait for a sentence that is being made; a "oui" does.
- `kill` is sent once, when the core ends. It does not end `RealTimeGreta.py`, which only stops sending (`P:1226-1228`).
- French is what the character's `CEREPROC_LANG` says, or `--language`. The draws come from the seed of the run, so
  that `GRETA_CORE_SEED` repeats them.
- A document that cannot be used ends the core at its start, with the file's name; Java goes on without it.
- **Unverified**: the exchange with the model itself, whose file is not in the repository (`../step-9-by-hand.md`, 3).

## Known bugs, and what the port does (proposed)

| # | Bug (read in the code) | The port |
|---|---|---|
| 1 | Port 5960 is there to tell the model that the agent speaks. Nothing calls `performFeedback` in this configuration (`T:688-705`), and the model would not use what it gets (`P:1255-1269`) | kept: the port is open, because the model will not start without it; nothing is sent |
| 2 | When the model leaves, `receiveMessage` gives nothing at once, for ever (`V:140-147`): the thread spins, and nobody can connect again | **fixed**: the core waits for the model to come back |
| 3 | A file that contains `<tm>` marks and words is spoken twice | **fixed** in `fml-with-bml.md` |
| 4 | The ports are open to the whole network, although the address is set to `localhost` (`V:96-104`) | the core listens on `localhost` and on the machine's own address, which the model needs, and takes only peers of this machine |
| 5 | After a `turnShift` the counsellor goes on: sentences that arrive later are appended and spoken | kept, see the question |

The files are drawn from a list in the order of the file system (`T:317-326`). The port sorts it by name, so that a
seed gives the same choice on every machine.

## Open questions / unverified

1. After a `turnShift`, should the rest of the counsellor's answer be dropped? Java speaks it. Proposed: as Java; the
   maintainer knows what the experiment needs.
2. The exchange was read on both sides and not run: the model's file is not in the repository.
