# Contract: DeepGram and Microphone (what the user says)

Status: reviewed (2026-12-23, by the maintainer; every proposal accepted)
Source: `auxiliary/DeepASR/src/greta/auxiliary/deepasr/DeepGramFrame.java` (`D` below; class
`greta.auxiliary.deepasr.DeepGramFrame`), `Server.java` beside it; Modular module `bin/Modular.xml:1161`, connectors
`ASRToLLM` (`:1578`) and `addFeedbackOutput` (`:1731`).
`auxiliary/Microphone/src/greta/auxiliary/Microphone/Microphone.java`; Modular module `bin/Modular.xml:1171`.
The programs: `bin/Common/Data/DeepASR/DeepGram/DeepGram.py` (`P`) and `bin/Common/Data/microphone/mic_server.py`,
stay Python.
Used by supported configs: MODIFF_VQ.

## Role

DeepGram.py sends the sound of the microphone to a speech recognition service and gives back text. This module decides
**when to listen**, and gives a finished sentence of the user to the counsellor.

## Inputs

| From | Mechanism | Format |
|---|---|---|
| DeepGram.py | **its standard output** (`D:496-572`), read as ISO-8859-1 | lines, below |
| Feedbacks | the feedback of every request (`D:242-281`) | `start`, `end`, `stopped`, with the id |
| the user | window: Enable, Listen/Stop, "Automatic Listenning" | |

| Line contains (first match, `D:519-568`) | Java does |
|---|---|
| `Speech Started` | automatic and not listening: notes that it listens |
| `Speech Final:` + text | listening, and the text passes the filter: text → counsellor, then stops listening |
| `Utterance End:` + text, or `Utterance End` | automatic and listening: stops listening; **the text goes nowhere** |
| `Is Final:` + text | shows it |
| anything else | nothing |

The script also sends each finished sentence on the socket (`P:78`); Java never reads it there.

**The filter** (`D:167-194`): not empty; nothing sent yet since it began to listen; not the same as the last sentence
sent less than 3 s ago, without accents, punctuation and capitals.

## Outputs

| To | Mechanism | Format |
|---|---|---|
| counsellor | `setRequestTextandSend(text)` (`D:536-538`) | the sentence |
| DeepGram.py | TCP; Greta **listens** on 4040, takes one client (`D:475-489`) | a line: the language (`EN` or `FR`) starts to listen, `STOP` ends it (`D:101-113`) |

The script opens the service for each start: `EN` → `en-US`, anything else → `multi` (`P:44-48`), and asks the
microphone's server for sound until `STOP`.

## When it listens

- **By hand**: "Listen" (`D:619-642`). It ends with the first sentence that is sent.
- **Automatic**: when ticked, if the agent is silent (`D:649-657`), and again after each answer: when a request ends
  or is stopped whose id, or a parent's, begins with `fml_mistral` or `fml_endSentence` (`D:75-78`, `D:264-273`). When
  such a request starts, it stops listening (`D:253-260`).

Of an answer only the end mark gets feedback: the ids of the sentences contain `midSentence`, which the Realizer never
reports (`behavior-realizer-callbacks.md`). So the agent listens again at the end of `fml_endSentence`, which is placed
after the last sentence (`mi-counselor.md`).

## Microphone

Starts and ends `mic_server.py` through a `.bat`, port 9000 (`Microphone.java:24-104`). Nothing is connected to it in
Modular. The server gives 16 kHz, 16 bits, one channel, 800 samples at each request of a client. It takes the sound
device number 1, whatever that is (`mic_server.py:166`), and listens on the address of the machine's name, not on
`localhost` (`:35-42`): **other machines of the network can reach it**, and hear.

## Parameters

| Name | Where set | Default |
|---|---|---|
| address, port | window (`D:312-323`) | `localhost`, 4040 |
| Automatic Listenning | window | off |
| language | the character manager | `EN` (`modiff-vq-config.md`) |

The script needs a key in `api_key.txt` (`P:28-30`), not in the repository, and the network. **The user's voice goes to
the service.**

## Timing and threads

Opening waits for a check of the Python environment, on the window's thread (`D:448-468`). Then one thread per: accept,
read, and each start or stop.

## State, side effects, randomness

Listening or not, agent speaking or not, the last sentence and its time. Processes: a check, an installation if it is
missing, and `conda activate greta_deepgram && python -u DeepGram.py 4040`, through `cmd.exe` (`D:497-504`).

## Observed by

Nothing in `tests/golden`. A fake script in the tests that prints these lines; the real one on the maintainer's machine.

## Known bugs, and what the port does (proposed)

| # | Bug (read in the code) | The port |
|---|---|---|
| 1 | Automatic, and `Utterance End` comes without `Speech Final`: it stops listening, the agent says nothing, so nothing makes it listen again until a click | **fixed**: it goes on listening |
| 2 | The script's output is read as ISO-8859-1; on Unix Python writes UTF-8, so `é` arrives as `Ã©` | **fixed**: the core starts it with `PYTHONIOENCODING=utf-8` and reads UTF-8 |
| 3 | When the script ends, nobody is told and nothing starts it again | the core says so; listening again starts it again |
| 4 | Switching off stops the server, not the script | **fixed**: the core ends what it started |
| 5 | Interrupted while the end mark still waits (a `turnShift` in the last sentence, a cancel): it is told `dead` (`CallbackSender.java:155-165`), which DeepGram does not know (`D:253-279`). Automatic mode never listens again. Found on 2026-12-23, while the plan was written | **fixed** (proposed with the plan): `dead` counts as `stopped` |
| 6 | Checks and installs a conda environment | not reproduced: the command is the user's |
| 7 | Automatic, and a conversation begun with "Start": it stops listening only when the end mark starts, so the agent hears herself, and what she says goes to the counsellor. Found on 2026-12-23, while it was ported | **fixed**: she does not listen from the question to the end of the answer |
| 8 | `Speech Started` after `STOP` was sent: automatic mode notes that it listens, and does not send the language after the answer if that was interrupted before its end mark began | **fixed**: that line changes nothing |
| 9 | **The script's**: `main()` registers its handlers again each time it listens (`P:109-116`), and the SDK (3.3.2, `clients/live/v1/client.py:231`) only adds them. The n-th time, what was said before a pause within a sentence comes n times: `Ça va, Ça va, Ça va, l'été ?` | **not fixed**: the scripts are not changed in this step. For the maintainer: register them once, before the loop |
| 10 | **The script's**: when its connection ends it looks for the next line for ever (`P:234-250`) | the core ends it, and starts it again when it is needed |

**Not ported**: the start of the microphone's server. The user starts it, as the other programs that connect by
themselves.

## Open questions / unverified

- The lines above are read in the script, not captured from the service: there is no key here.
- For the maintainer: is the microphone meant to be reached by other machines? Proposed: the script is not changed in
  this step; it is noted here.

## Rust core: result (2026-12-23)

`greta-core --counsellor --deepgram[=4040]`, by itself with `--listen-automatically`; else with `listen` and
`stop listening` on `greta.input.conversation`. Code: `ways/deepgram.rs` (when it listens), `ways/script.rs` (the
script).

- `tests/ways_deepgram.rs`: the table of lines, the filter, the bugs above. `tests/program.rs`: a conversation that goes
  round twice, with programs that stand for both scripts.
- The real `DeepGram.py`, with a stand-in for the SDK and the microphone (2026-12-23, macOS): five rounds; the language,
  `STOP` and the accents are understood on both sides. Bug 9 was seen there.
- What the script sends on the socket has no line ends. The core drops it unread.
- After a failure (`Could not open socket`, `Failed to connect to Deepgram`) automatic mode tries again after 5 s.
- Only a sentence that goes to the counsellor is shown on the output; nothing is written to a file.
- **Unverified**: the exchange with the service itself, and with `mic_server.py` (`../step-9-by-hand.md`, 5).
