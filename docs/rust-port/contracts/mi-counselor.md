# Contract: MI Counselor RL (the agent's answers)

Status: reviewed (2026-12-23, by the maintainer; every proposal accepted)
Source: `auxiliary/LLM/src/greta/auxiliary/llm/MICounselorRL.java` (`C` below; class
`greta.auxiliary.llm.MICounselorRL`), `LLMFrame.java` (`L`) and `Server.java` beside it; Modular module
`bin/Modular.xml:1148`, connector `IntentionEmitterToIntentionPerformer` (`:1599`).
The program: `bin/Common/Data/LLM/MICounselorRL/MICounselorIncrementalDA.py` (`P`), stays Python.
Used by supported configs: MODIFF_VQ.

## Role

Sends what the user said to a script that asks a language model, and lets the agent say the answer **sentence by
sentence, while the rest is still being written**.

## Inputs

| From | Mechanism | Format |
|---|---|---|
| DeepGram | `setRequestTextandSend(text)` (`C:766-800`) | the user's sentence |
| the user | window: Start, Stop, Send, and the settings below | |
| the script | **its standard output**, read as UTF-8 (`C:489-567`) | lines, below |

| Line (first match, `C:500-564`) | Java does |
|---|---|
| contains `STOP` | plays `bin/fml_endSentence.xml`, `append`; the answer is complete |
| contains `START:` | removes it; plays the rest as a sentence, **`replace`** |
| longer than one character | plays it as a sentence, **`append`** |

The script prints `START:` before the first sentence of an answer (`P:523-530`), the others as they are, and `STOP`
at the end (`P:640`). The opening and closing texts come without `START:` (`P:359-389`).

## Outputs

| To | Mechanism | Format |
|---|---|---|
| Behavior Planner | `performIntentions(intentions, id, mode, signals)` | `fml-with-bml.md`; ids `fml_mistral_midSentence` and, at the end, `fml_endSentence`, each with a number |
| the script | TCP; Greta **listens** on 4000 (`C:448-463`), ISO-8859-1 | one line per request, below |

    model#SEP#language#SEP#condition#SEP#type#SEP#theme#SEP#text#SEP#system prompt

(`C:643`). The text is the user's sentence, or `LAUNCHCONV` (Start, `C:690`) or `STOPCONV` (Stop, `C:726`). A character
that ISO-8859-1 does not have becomes `?`.

**The document of a sentence** (`L:138-182`): one `<speech>` with a `<tm>` before each word (cut at each space) and one
after the last, and one boundary `LL` over all of it. No emotion and no gesture: what the body does comes from the
Planner's choices for a boundary. `fml_endSentence.xml` is a speech without words and a boundary of 0.1 s.

**While an answer is being written, a new sentence of the user is dropped** (`C:769-775`), and Start and Send do
nothing (`C:615-620`, `C:679-684`). Stop does not wait (`C:720-754`).

## Parameters

| Name | Values, the first is the default (`C:163-339`) |
|---|---|
| address, port | `localhost`, 4000 |
| model | `Online`, `Local`; with `Local` this script prints `"error` and ends, since `ask` gives nothing back (`P:390-391`, `P:726`): Java says "error" and gets no answer any more |
| theme | `Drinking`, `Smoking`, `Sport` |
| type (of the user) | `Resistant`, `Hesitant`, `Open` |
| condition | `Baseline`, `RL` |
| system prompt | empty |
| MeaningMiner | off (`core/Util/src/greta/core/util/CharacterManager.java:133`) |

The script needs a key in `api_key.txt`, not in the repository, or a model on the machine. **What the user says goes to
the service**, and is written to `logs/` beside the script (`P:649-663`). Its ports 5555, 5556 and 50202 (`P:688-690`)
are for other programs; Greta does not use them.

## Timing and threads

One thread reads the script. Each sentence and the end mark is played on **a thread of its own** (`C:504-561`), the
synthesis included, without a lock.

## State, side effects, randomness

Whether an answer is being written. The files of `fml-with-bml.md`. Its start also starts MeaningMiner's Python server,
used or not (`C:115`).

## Observed by

Nothing in `tests/golden`. **On `greta-core`** (2026-12-22, LENA, a made-up voice), four documents built as above and
sent as a client: three sentences and the end mark play one after the other, each beginning when the one before ends;
`start` and `end` come for the end mark alone.

## Rust core: result (2026-12-23)

`ways/counsellor.rs` makes the requests and reads the lines, `ways/script.rs` starts the script and talks with it,
`fml::sentence` says a sentence (`tests/ways_counsellor.rs`, `tests/program.rs`, with `examples/fake_script.rs` for the
script). The bugs are fixed or kept as the table below proposes.

- `GRETA_COUNSELLOR` names the Python; the core starts `python -u MICounselorIncrementalDA.py <port>`. A request waits
  until the script has connected. One that has ended is started again by the next request, 5 s after its last start at
  the earliest; one that ends before it connects loses what it was asked, or it would be started for it for ever.
- `start`, `stop` and `send <text>` come on the topic `greta.input.conversation`. A request that is dropped, because an
  answer is being written, is told on the output.
- If the script ends while it writes an answer, the end mark is said all the same: DeepGram and the clients wait for it.
- The end mark has a sound of its own, the pause of its boundary, like in Java.
- `<`, `>`, `#!` and `!#` in a sentence are left out: the voice's document takes them for tags. So are control
  characters.
- A script that ends by itself is told twice, by its output and by its connection, in either order. Until 2026-12-23 a
  connection whose end came late, when the next script was running already, ended that one too, and the question was
  lost: seen once, in CI on Linux. Test: `a_late_goodbye_does_not_end_the_next_script`. The same code runs DeepGram.py.
- **Unverified**: the exchange with the script itself, which needs a key (`../step-9-by-hand.md`, 4).

## Known bugs, and what the port does (proposed)

| # | Bug (read in the code) | The port |
|---|---|---|
| 1 | The sentences are placed in the order in which their threads get there: a short one can overtake a long one, and the end mark, which has nothing to synthesise, the last sentence | **fixed**: one after the other, as they were printed. The core prepares requests in order already |
| 2 | All sentences write the same two files; two that come together can both be the second one | **gone**: no files |
| 3 | A sentence with `&` or `<` is not valid XML and is lost, with a line on the output | **fixed**: the text is not made into XML and back |
| 4 | Everything the script prints is spoken, its error messages too, such as `[MICounselorIncrementalDA] stream attempt 1 failed: …` (`P:569`) | **fixed**: lines that begin with `[MICounselorIncrementalDA]`, `DA_Server` or `Error in client connection:` (`P:221`, `P:232`, `P:290`, `P:569`, `P:720`) go to the core's output |
| 5 | `STOP` anywhere in a line ends the answer, and that line is not spoken | **fixed**: only a line that is `STOP` |
| 6 | If the script dies in an answer, "being written" stays true, and every later sentence is refused | **fixed**: false when the script ends |
| 7 | Each sentence is synthesised twice | **fixed** in `fml-with-bml.md` |
| 8 | The first sentence replaces what is still playing, the end of the answer before included | kept |

**Not ported**: the model `Local` (above; a model on the machine is a setting of the script, `LOCAL_MODE`, and goes as
`Online`); MeaningMiner (gestures from the meaning of the text; off by default, needs WordNet, a parser and
another Python server); the removal of touch gestures (`L:344-352`), which only MeaningMiner's intentions can have.

## Open questions / unverified

- The lines are read in the script, not captured: there is no key here.
- For the maintainer, outside the port: 522 files under `bin/Common/Data/LLM/MICounselorRL/logs` are tracked in git, in
  a public repository. By their names they are logs of conversations; their contents were not opened.
