# Contract: the headless path without Java

Status: reviewed (2026-12-22, by the maintainer; every proposal accepted)
Replaces: Greta started with `bin/Configurations/Minimal/minimal-headless-activemq.xml`, that is `Modular.jar`, its
modules and the JVM. Plan: step 8. The broker has its own contract, `stomp-broker.md`.

## Role

One program, `greta-core`, answers FML with audio, body and face frames and feedback on the topics that clients use
today. No Java is started. A client does not see the difference, apart from what is listed here.

## Where the port stands

**The Rust core passes the 16 reference tests** (2026-12-22, macOS, 106.68 s): `tests/test_reference.py` as it is, with
the client listening to the `greta.shadow.` topics of the core next to a running Java Greta, whose broker it used.
Goldens and tolerances unchanged.

What each module of the configuration does, and who did it in Rust before step 8 (now: "Result" below):

| Module of the config | In Rust | Left for step 8 |
|---|---|---|
| Behavior Planner, Behavior Realizer, Animation and Face Keyframe Performers, Simple AU Performer, Lip Model, Lip Blender, Audio Keyframe Performer | `greta-core`, stages 1 to 4 | FML that it refuses (below) |
| ActiveMQ Cancelable FML Receiver; FAP, BAP, Audio and BML Callbacks Senders | `greta-bus` and `greta-core` | publish on the real topics |
| ActiveMQ Embedded Broker | – | `stomp-broker.md` |
| TTS, AzureTTS | replay only (`rust/crates/greta-core/src/bin/greta-core.rs:62-64` refuses to start without it) | **real speech** (below) |
| Character Manager, Ini Manager | the character file is fixed (`greta-core.rs:24`), the same as `deterministic.ini` sets | an option |
| Modular (loads the config, connects the modules) | the connections are the code | nothing: the settings that matter become options |
| MPEG4 Animatable | its part on the way of the body frames (`mpeg4-animatable-bap.md`) | nothing |
| Frame Recorder | not ported, decided 2026-12-22 (`mpeg4-animatable-bap.md`): no test reads its files | nothing |
| FML File Reader, Log Frame, Logs, Environment | windows, logs, an empty scene | nothing: `greta_client.demo` and `tests/play.py` send files; the core logs on its output |

Also sent by Java and not by the core:

- **SEMAINE commands**, two messages around each frame (`activemq-fap-sender.md`). In the repository only
  `SemaineCommandReceiver.java:37` listens to that topic, and no supported config has that module.
- **`greta.furhat.Audio` and `greta.furhat.SpeechText`** (`AzureTTSFrame.java:224-225`), for the Furhat robot (Q15).

## The program

| | `greta-core` | `greta-core --shadow` |
|---|---|---|
| Purpose | Greta without Java: **the new default** | next to a Java Greta, as until now |
| Broker | its own, port 61613 | Greta's, `--host`, `--port` |
| Publishes on | `semaine.data.synthesis.lowlevel.video.FAP`, `BAP`, `audio`, `greta.output.feedback.BML` | the same names after `greta.shadow.` |
| Reads | `greta.input.FML`, `greta.input.cancel` | the same |

Options: `--greta <checkout>` as today; `--port` and `--listen` (`stomp-broker.md`); `--character <file>`, by default
the character of this config, `Common/Data/characters/Camille_deterministic.ini`. The message formats are those of the
senders' contracts, already compared with Java's. The core's clock starts at 0 with the program.

- **Start**: loads the character, starts the speech worker if there is one, then opens the port. It says on its output
  that it is ready, and where the speech comes from. An error ends it with exit code 1 and one line of explanation.
- **Stop**: Ctrl+C or SIGTERM closes the connections, ends the worker, exit code 0, after a line that says which.
- **No reconnection is needed**: the broker is in the same process. This closes the gap noted in
  `activemq-cancelable-fml-receiver.md`. In shadow mode the core still ends when Greta does.
- `greta-launcher` and `run.sh` stay as they are: they start Java. The core needs neither, having no JVM, no Java
  version and no second port to check. `tests/wait_greta.py` works with both.

**Done on 2026-12-22** (`src/bin/greta-core.rs`, `src/options.rs`; tests `tests/program.rs`, which start the program on
a free port). How to use it: `BUILD.md`, "Greta without Java". Settled there:

- A taken port is refused before anything is loaded; `--port 0` takes a free one, told in the `ready` line.
- `--host` goes with `--shadow` only, `--listen` without it only; anything else is exit code 2 and the usage.
- It can be ended while the voice still gets ready, which takes minutes when the Python worker installs its packages.

## Real speech

Without this the core speaks the recorded sentences of `tests/tts` and no other, and cannot replace Java in use.

- `GRETA_TTS_WORKER` set: the core starts the program it names, as Java does (`azuretts.md`), and speaks the worker's
  protocol (`azuretts-worker.md`) with it.
- Otherwise, `GRETA_TTS_REPLAY` set: as today, recordings read by the core itself.
- Neither: the core starts the **same Python worker as Java**, `uv run --project . python -u azuretts_server.py` in
  `bin/Common/Data/AzureTTS/`.
- A worker is started once, before the port opens; if it does not get ready (no key, no `uv`), the core says so and
  ends, where Java runs on without a voice. It is restarted once when it has died, and the sentence sent again
  (`azuretts.md`, "Worker lifecycle"). The protocol code is in `greta-tts` already, for the other side.
- **On its own thread.** Planning runs in the loop that sends the frames (`service.rs`, first comment). A replayed
  sentence takes milliseconds, a real one about 2.5 s (`docs/choix-pont.md`, planning and TTS): the frames of what plays
  would stop meanwhile. So requests are planned one at a time, in the order received, as in Java, but beside the loop.
- **A cancel acts at once**, also while a sentence is being made. Java stops what plays, and lets a request that is
  still being planned survive the cancel of another (observed, `cancel-and-composition.md`). The rule decided in stage 4
  is that a cancel stops every request sent before it. Applied here: what plays stops now; a request sent before the
  cancel that has not started never does, and gets `dead`.
- **A worker that stays silent** for 30 s is ended and restarted, and its request gets `dead`. Java waits for ever
  (`clients/python/README.md`: "keep a timeout: TTS can hang").

**Done on 2026-12-22** (`greta-tts/src/process.rs`, contract `azuretts-worker.md`, "Driven by the Rust core";
`greta-core/src/prepare.rs`, contract `cancel-and-composition.md`, "Planning beside the frames").

CereProc speaks in place of the worker since step 4, behind the same trait (`cereproc.md`, "Who speaks"). An Azure
client in Rust could do so too.

## FML that the core refuses

Every FML document of `bin/Examples` and `tests/fml` was given to the core (2026-12-22, a temporary program with a
made-up voice), and the refused ones then to the running Java Greta:

| Documents | Core | Java |
|---|---|---|
| 236 of 287 | accepted | not asked, apart from the 16 of `tests/fml` |
| 45, with `<pitchaccent>` | refused | answers them all with `end`; whether with sound was not looked at |
| 6, with a `<!DOCTYPE>` | refused | no feedback either: its XML parser looks for the DTD file, which is not where the document says, and gives nothing (checked with Greta's own parser, `DefaultXMLParser.parseBuffer`); the receiver then drops the message (`CancelableFMLReceiver.java`, `onMessage`) |

To do in step 8: **pitch accents**. In Java they become `<emphasis level="…">` in the text sent to the TTS
(`Speech.java:449-461`), and an intention of the planner (`FMLTranslator.java:87-88`). Their contract is added to
`fml-to-intentions.md` with the fixtures. Nothing else that the core refuses (`fml-to-intentions.md`,
`behavior-realizer-body.md`) was seen in the 287 documents. **That was wrong** (found 2026-12-22 in the acceptance):
the program only read the documents and planned them. Played, 9 of them were refused by the realizer, for gestures less
than 0.5 s apart; these are ported since (`behavior-realizer-body.md`, "Gestures less than 0.5 s apart").

**Done on 2026-12-22**, and corrected: the program above told only the first reason to refuse a document. Behind the
pitch accents, one of the 45 also has a `<certainty>`, and one an accent that starts at a marker that does not exist
(Java puts it at the end of the speech). Both are ported too. The core now reads the 281 documents without a
`<!DOCTYPE>` (`tests/fml.rs`, `the_examples_are_read`).

Accepted does not mean equal to Java: beyond the 16 references and the requests recorded for stages 1 to 4, nothing was
compared. Acceptance rule 3 does it.

**A request that cannot be played gets `dead`**, with the reason in the log: not XML, refused, or without its speech.
Java says nothing for a document it cannot read, and a client waits until its timeout. For a sentence that the TTS
cannot make, Java plays the request without sound; the core does not start it. Done on 2026-12-22
(`behavior-realizer-callbacks.md`, "Port").

**An FML sent with `content-length` is played.** Java drops it without a word (`stomp-broker.md`, C2); the core never
told the two apart. Found on 2026-12-22, while writing the task plan.

## Continuous integration

A new job in `rust.yml`, on Windows, Linux and macOS, without Java: build `greta-core`, start it with
`GRETA_TTS_REPLAY=tests/tts`, `tests/wait_greta.py`, then `GRETA_REQUIRED=1 uv run pytest tests/test_reference.py`. On
failure it keeps `tests/output/` and the core's log. `tests.yml` stays as it is (Q9): it goes on testing the Java Greta.

**Done on 2026-12-22**: job `reference`. The same on this Mac, with no Java running: 16 passed (106.70 s), goldens,
tolerances and `tests/` unchanged. On the Windows runner the core must be started through `cmd.exe`, as `tests.yml`
starts Greta: with `Start-Process -RedirectStandardOutput` it was killed when that step ended, without a word (seen
twice; why PowerShell or the runner does so is **unverified**).

## Going back

`./run.sh minimal-headless-activemq` starts the Java Greta as before: no Java code, configuration or script is changed
or removed in step 8. Retiring them is step 9, on your decision. Still on Java after step 8: `minimal-headless`,
`minimal-visual`, `minimal-visual-activemq` (Unity) and the MODIFF_VQ config (Q6).

`tests/supported_configs.txt` does not change: it lists Modular's files, and the core has none (this answers Q14).

## Observed by

The 16 reference tests; the acceptances of stages 1 to 4, which can be run again with `--shadow`. Nothing in `tests/`
covers a cancel, a real voice, or an FML outside `tests/fml`; the scripts under "Result" do.

## Acceptance

1. **The 16 reference tests pass on `greta-core` alone**, with no Java running, on macOS here and on Windows, Linux and
   macOS in the CI job. Goldens, tolerances and `tests/` unchanged.
2. **The Java Greta still works**: compiled, its 16 reference and 6 config tests pass on macOS.
3. **The FML of the repository**: both cores get the same made-up voice (recordings, `GRETA_TTS_REPLAY`) and the 281
   documents without a `<!DOCTYPE>`, identical copies once (185 different ones). Same feedback types; duration within
   the range agreed for stage 1. Differences in the frames are listed for you, with their cause.
4. **Speech through the worker**: the 16 references again, with the Python worker (`GRETA_TTS_WORKER`) reading the
   recordings instead of the core. That checks everything but Azure itself, which needs a key: `SPEECH_KEY.txt` is not
   on this machine.
5. **Slow speech**: with a worker that takes 3 s per sentence, no frame of the request that plays is missing or late,
   and a cancel is answered with `stopped` within 100 ms.
6. The broker's own acceptance (`stomp-broker.md`).

## Result (2026-12-22)

macOS 27.3 arm64, `greta-core` of `96bf6d9c`, release build, unless told otherwise.

| Rule | Command | Result |
|---|---|---|
| 1 | `greta-core` alone, `uv run pytest tests/test_reference.py` | macOS here: 16 passed, 106.70 s. CI, job `reference`: Windows 16 passed, 105.20 s; Linux 16 passed, 106.84 s; macOS 16 passed, 108 s of playing (213.55 s with a slow start of Python on that runner) |
| 2 | `ant -f build-all.xml`; Greta alone, `GRETA_REQUIRED=1 uv run pytest tests/` | built; 85 passed, the 16 reference and 6 config tests among them |
| 3 | `examples/made_up_voice.rs`, `capture_stage3.py --folder`, `check_examples.py`, `live_draws`, `live_faces` | 184 of 185 documents alike, one differs by a bug of Java (below) |
| 4 | `GRETA_TTS_WORKER` = a script that runs `uv run --project . python -u azuretts_server.py`, `GRETA_TTS_REPLAY=tests/tts`, no Java | 16 passed, 106.74 s; the worker ends with the core. Without any variable and without a key: exit code 1, and why |
| 5 | `scripts/measure_slow_voice.py` (3 s per sentence, 5 rounds) | face 227 frames and body 228, none missing, at most 21.0 and 18.3 ms late; `stopped` after 2.0 ms at most, `dead` after 1.8 ms |
| 6 | `stomp-broker.md`, "Result" | holds |

**Rule 3 in full** (`../data/step8-2026-12-22.tsv`). Same feedback, same audio bytes, `end − start` at most 13 ms apart.
From Java's start, some draw of the port's planner gives Java's body frames and, from the 4th of a request on, its face
frames: 397,420 and 323,989 values, all equal. In 5 documents Java's performer left out the last key of the face, the
allowance of stage 3 (`lip-blender.md`). 17 documents have no speech; 12 of them hold only a `<head>` in their BML part,
which neither core shows.

- **128, `bin/Examples/Interruptions/FML-Halt-IGA.xml`**: Java gives nothing, no feedback either; the core plays it.
  `NullPointerException` at `BodyAnimationBapBlender.java:281`: a HALT when no body frame is stored, known bug 5 of
  `cancel-and-composition.md`, which the port leaves out on purpose.
- The capture found one fault of the core: 9 documents were refused for gestures less than 0.5 s apart. Ported since
  (`behavior-realizer-body.md`), and captured again: alike.

**Stages 1 to 4 again**, both cores side by side (`--shadow`, `tests/tts`), the core just started for each capture:

| Check | Capture | Result |
|---|---|---|
| `check_stage1.py` | 5 passes of the 16 FML | 80 requests, 0 problems |
| `check_stage2.py` | the same | 193,133 values, 0 problems |
| `check_stage3.py` | the same | 13,347 frames of the core, 0 problems |
| `tests/live_draws.rs` | the same | Java's body for all 80 requests, 285,204 values, all equal |
| `tests/live_faces.rs` | the same | its 3 tests pass |
| `check_stage4.py` | 3 passes of the 28 scenarios | 84 played, 0 problems |
| `tests/live_compositions.rs` | the same | Java 348,647 values, the core 384,938, all equal |

`live_compositions.rs` failed at first: it expected every request of the core to start, and did not know that a cancel
now gives `dead` to a request that is still being prepared (decision 3). It takes that now, only with a `dead` and
without a frame; a capture without that `dead` is still refused. Java's race of known bug 10 came once, as in stage 4.

## Decisions (2026-12-22)

1. Real speech in step 8, through the existing Python worker? **Yes.** Otherwise the core stays limited to recorded
   sentences until CereProc (step 4, done on 2026-12-23).
2. `dead` for a request that cannot be played? **Yes.** A difference from Java, for the better: the client learns it at
   once.
3. Does a cancel also stop requests that are still being prepared, at once, with `dead`? **Yes**, the stage-4 rule.
4. `greta-core` alone as the default, `--shadow` for the comparison? **Yes.**
5. Leave out the SEMAINE commands and the Furhat topics? **Yes.** This also answers the question left open in step 1.

## Unverified

Azure through the worker started by the core (no key here); `uv` started by the core on Windows, and whether ending it
there ends Python before its input closes; the comparison with Java on Windows and Linux; programs outside this
repository that read Greta's topics.
