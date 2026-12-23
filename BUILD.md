# Compiling and running Greta (without NetBeans)

Tested on Windows 11 and on Linux (WSL2, Ubuntu 26.04); checked on every pull request by the CI (Windows and Linux, see below).

## Tools

| Tool | Version | Notes |
|---|---|---|
| JDK | **8** (Temurin 1.8.0_x) | Required. A more recent Java is refused by `build-all.xml`. |
| Ant | 1.10+ | Standalone Ant, or the one bundled with NetBeans (`NetBeans-25\netbeans\extide\ant\bin\ant.bat`). |
| Unity | **2020.3.5f1** (via Unity Hub) | Only for the `minimal-visual` config. |
| uv | 0.5+ | Python client and tests (`clients/python/`, `tests/`), and the AzureTTS worker. Installs Python itself. Must be on the `PATH`. |

The NetBeans `CopyLibs` task is provided in `tools/ant/`: NetBeans itself is not needed.

## Environment variables

- **`JAVA_HOME`** → the JDK 8, e.g. `C:\Program Files\Eclipse Adoptium\jdk-8.0.514.1-hotspot`. Used by Ant and by `run.bat`/`run.sh`.

## Compiling

```
ant -f build-all.xml          # compiles everything (≈ 40 s), jars → bin/ and bin/Common/Lib/Internal/
ant -f build-all.xml clean    # deletes classes and jars
```

The jars produced are **ignored by git**: a fresh clone contains none, so compile before the first launch. A full build gives `bin/Modular.jar`, 39 jars in `bin/Common/Lib/Internal/` and 2 in `bin/Player/Lib/Internal/`.

## Supported configs and module inventory

`tests/supported_configs.txt` lists the configs the repository keeps working: the 4 minimal configs and `20260731- Greta - Expé Joel_MODIFF_VQ.xml`. Modules no supported config needs were archived in the `attic` branch (phase 4): list and recovery in `docs/attic.md`.

```
uv run pytest tests/test_configs.py                        # after compiling, no Greta needed
uv run python tools/module_inventory.py                    # every source module: supported configs and modules that need it
uv run python tools/module_inventory.py OgrePlayer         # one module, in detail
```

`tests/test_configs.py` checks that every module and connector of the supported configs is declared in `bin/Modular.xml`, that its jars and their dependencies exist, and that each class is in its jar (as Modular does at startup).

**Removing a module**: `ant -f build-all.xml clean` **before** `git rm`, otherwise its old jar stays on disk (ignored by git) and the local build still works while a fresh clone does not. Then remove it from `bin/Modular.xml`, `application/Modular/nbproject/project.properties` and `project.xml`, recompile, run `tests/test_configs.py` and the reference tests.

## Running

```
run minimal-visual        # Windows (run.bat)
./run.sh minimal-headless # Linux / Git Bash
run "Configurations/Greta/Basics/Greta - Basic configuration - AzureTTS.xml"
run                       # lists the aliases
```

The aliases match `bin/Configurations/Minimal/<alias>.xml`:

| Config | Contents | Prerequisites |
|---|---|---|
| `minimal-visual` | FML → Planner → Realizer → AzureTTS → **Unity** (Thrift) | Azure, Unity running |
| `minimal-headless` | Same pipeline, no renderer; **Frame Recorder** writes `bin/output/headless/` (`faps.tsv`, `baps.tsv`, `audio_*.wav`). Blinking disabled. | Azure |
| `minimal-headless-activemq` | `minimal-headless` + embedded ActiveMQ broker: driven from Python (`clients/python`). Used by the reference tests. | Azure |
| `minimal-visual-activemq` | `minimal-visual` + the same ActiveMQ modules: play FML from Python and watch them in Unity. | Azure, Unity running |

The `-activemq` configs and `minimal-headless` load Camille with OAC = 1 (`Configurations/Minimal/deterministic.ini`), so the Planner does not draw which modalities to use.

Send an FML: in the **FML File Reader** window (preloaded with `Examples/DemoEN/1-Welcome.xml`), click **Send**.

## Greta without Java (`greta-core`)

The Rust program `greta-core` does what `minimal-headless-activemq` does, broker included, without Java: same port, same topics, same messages, so the Python client and the reference tests work with both. No JDK, no Ant, no jars; only Rust (stable, <https://rustup.rs>), and uv for real speech.

```
cargo build --release --manifest-path rust/Cargo.toml -p greta-core
GRETA_TTS_REPLAY=tests/tts rust/target/release/greta-core      # recorded sentences only (the tests)
rust/target/release/greta-core                                 # any sentence, with CereProc if it is there, else Azure (key: see "AzureTTS")
```

PowerShell: `$env:GRETA_TTS_REPLAY = "tests/tts"; rust\target\release\greta-core.exe`. It is ready when it prints `greta-core ready on 127.0.0.1:61613: …`, and says there where the speech comes from; Ctrl+C ends it.

- **Speech**: the program that `GRETA_TTS_WORKER` names, else the recordings in `GRETA_TTS_REPLAY`, else CereProc if it is there, else the same Python worker as Java (`uv run`, with the same key files), which sends the text to Azure. `GRETA_TTS=cereproc` or `GRETA_TTS=azure` asks for one of the two. If the voice cannot be had, the core says why and does not start.
- **CereProc**: a local voice, that of the character (`CEREPROC_LANG`, `CEREPROC_VOICE` in its ini file). Library and voices are where Java has them: `bin/Common/Lib/External/cereproc/` (the repository has those for Windows only) and `bin/Common/Data/CereProc/<language>-<Name>/` (voice and licence, never committed). Elsewhere: `CEREPROC_SDK_DIR` (the folder of the library), `CEREPROC_VOICE` (a `.voice` file, also a neural one), `CEREPROC_LICENSE`. `GRETA_TTS_RECORD=<folder>` keeps what it says; with `GRETA_TTS=cereproc GRETA_TTS_REPLAY=<folder>` it is said again without the library. Not yet tried with the real library: `docs/rust-port/step-4-by-hand.md`.
- **Options**: `--greta <checkout>` (default: the current folder), `--character <file>` (relative to `bin/`), `--port`, `--listen <address>`. By default only programs on this machine can connect; `--listen 0.0.0.0` opens the port to the network, without any password.
- **A conversation** (the configuration MODIFF_VQ): what listens to the user comes in by ports of its own, each closed unless an option asks for it: see below.
- **Only one Greta at a time** holds here too: a taken port is refused. `greta-core --shadow` is the exception, for comparing: it joins the broker of a Java Greta that runs, and answers on the topics after `greta.shadow.`.
- **Back to Java**: stop the core and start `./run.sh minimal-headless-activemq` as before; nothing of it has changed.
- **Not in it**: windows, Unity (`minimal-visual`), other voices than Azure's and CereProc's. To see and hear the agent: "The agent in a window", below. An FML that it cannot play is answered with `dead` at once, and the reason is in its output. All differences: `docs/rust-port/contracts/headless-core-switch.md`.

### The configuration MODIFF_VQ without Java

The Python programs of this configuration stay as they are; each option replaces a window of Java's. The core says on its output which port is open, and when a program connects and leaves. A program can leave and come back. What each part does: `docs/rust-port/contracts/modiff-vq-config.md`. To see her: "The agent in a window", below, with `--character lena`; `uv run python rust/crates/greta-core/scripts/watch_core.py` says in numbers what comes on the topics. With the real programs none of this has been tried yet: `docs/rust-port/step-9-by-hand.md` is the list to go through, one program after the other.

- **A listening face**: `greta-core --modiff-vq --character Common/Data/characters/Lena.ini`, then the model, which connects to port 5561: `python RealTimePipeVQ.py` in `bin/Common/Data/MODIFFVQ`, in the environment of `env/greta_modiff_vqvae.yml`. `--units 1,2,4` takes only these action units, like the boxes of the window; `--modiff-vq=7000` another port (the model: `--greta_out_port 7000`).
- **What the camera sees**: `--openface` reads OpenFace at `localhost:5000` (`--openface=<host:port>` for another place; on macOS the system itself holds port 5000) and passes it on to the model at `localhost:5963`. MODIFF_VQ and Sam VAP both want that port: start one of them on another one (`RealTimePipeVQ.py --greta_in_port 5964`) and name both, `--openface --pass-on localhost:5963 --pass-on localhost:5964`. OpenFace and the models can start in any order. Start the core before OpenFace if OpenFace names its columns only once.
- **Nods, "oui" and turn shifts**: `--turn-manager`, then Sam VAP: `RealTimeGreta.py` in `bin/Common/Data/TurnManagement`, with the options of `run_RealTimeGreta.bat` and a checkpoint, which is not in the repository. Start the core first: the model tries once, at the ports 5961 and 5960 of the machine's own name (`--turn-manager=<5961>,<5960>` for others, which `RealTimeGreta.py` has no option for). The core refuses other machines, so if Windows asks whether they may reach it, the answer can be no. The words are the French ones, as in Java, drawn by how often people said them if the character's `CEREPROC_LANG` is French or with `--language FR`, else all alike.
- **The counsellor's answers**: `--counsellor`, with the Python of the script's environment (`init_env.bat` in `bin/Common/Data/LLM/MICounselorRL` makes `greta_mistral`; the script needs a key in `api_key.txt`): `GRETA_COUNSELLOR=<...>/envs/greta_mistral/bin/python greta-core --counsellor`, on Windows `...\envs\greta_mistral\python.exe`. The core starts the script itself, and again when it is needed after it has ended. `--theme`, `--user-type`, `--condition` and `--system-prompt` are the boxes of the window, `--language` the language, `--counsellor=7000` another port than 4000. **What the user says goes to the language model's service, and the script writes it into its `logs/`.** The buttons of the window are texts on the topic `greta.input.conversation`: `start`, `stop`, `send <what the user says>`. From Python (`uv run python`):

  ```python
  import stomp
  bus = stomp.Connection([("localhost", 61613)])
  bus.connect(wait=True)
  bus.send("/topic/greta.input.conversation", "start")
  bus.disconnect()
  ```
- **What the user says**: `--deepgram` next to `--counsellor`, with the Python of its environment (`init_env.bat` in `bin/Common/Data/DeepASR/DeepGram` makes `greta_deepgram`; the script needs a key in `api_key.txt`): `GRETA_DEEPGRAM=<...>/envs/greta_deepgram/bin/python`. Start the microphone's server first, `mic_server.py` in `bin/Common/Data/microphone`; other machines of the network can reach it. It listens after `listen` on `greta.input.conversation`, until a sentence is finished or `stop listening`; with `--listen-automatically` at once, and again after each answer. **While it listens, the user's voice goes to DeepGram's service**; the output says when. `--deepgram=7000` is another port than 4040.
- **Small movements of the eyes**: `--microsaccades`, so that she does not stare: every 300 to 499 ms, 1 to 4 degrees. Nothing waits for them, and nothing else in her face changes. They are off by default, as in Java, where each one delays the sentences of the counsellor a little more.

## The agent in a window, without Java or Unity (`greta-avatar`, Godot)

`greta-avatar` makes the characters that a window in Godot can show from the files of the Ogre player, and tells the
window how the agent moves and what she says. The window itself is `renderer/godot`, for Godot 4.8 (standard, not .NET,
<https://godotengine.org/download>); nothing to install or to import, and the editor is not needed.

Once, for the characters you want (or `--all`: alice camille eddy emma jack john laura lena tom):

```bash
cargo run --release --manifest-path rust/Cargo.toml -p greta-avatar -- convert camille lena
```

Then three programs, each in its own terminal, in any order:

```bash
GRETA_TTS_REPLAY=tests/tts cargo run --release --manifest-path rust/Cargo.toml -p greta-core
cargo run --release --manifest-path rust/Cargo.toml -p greta-avatar -- --character camille
godot --path renderer/godot
```

and something for her to say: `uv run python tests/play.py`. Java's headless Greta can stand in for `greta-core`.

- The key B shows the whole body, and head and shoulders again.
- Nothing on the topics says who speaks: a core that was started with Lena needs `--character lena` here too.
- Ports: 61613 to the core (`--host`, `--port`), 9913 for windows (`--listen`; for the window, `-- --port <n>` after
  Godot's own options). Several windows may be open.
- `convert` writes `renderer/characters/<name>.glb` (3 to 7 MB each). They stay on this computer: git ignores them, and
  whether the characters may be passed on is not known.

When nothing moves, the line at the bottom of the window says what is missing:

| It says | Then |
|---|---|
| Waiting for greta-avatar on port 9913 | start `greta-avatar`; or it listens elsewhere: its first line names the port |
| Waiting for greta-core | `greta-avatar` runs but no frame has come: start the core; the output of `greta-avatar` says whether it found it |
| There is no ….glb | the `convert` above, with the character's name |

## AzureTTS

Greta runs the Python worker `bin/Common/Data/AzureTTS/azuretts_server.py` with `uv run`, in that folder's own uv project (`pyproject.toml`, `uv.lock`, Python 3.11; separate from the client so the Azure SDK stays out of it). No conda, no `.bat`.

1. uv on the `PATH` (`run.bat`/`run.sh` warn otherwise). On the first launch, uv creates `bin/Common/Data/AzureTTS/.venv` by itself (a few seconds).
2. Key: put it in `bin/Common/Data/AzureTTS/SPEECH_KEY.txt` (ignored by git, see `SPEECH_KEY.example.txt`). Region: `SPEECH_REGION.txt` (`westeurope`).
3. For the tests, no key is needed: the worker can replay recorded answers (see "Replayed TTS" below).

The old `.bat` files (`init_env.bat`, `run_azuretts_server.bat`…) were archived in phase 4 (`docs/attic.md`).

## Python (client and tests)

1. Install uv: `winget install astral-sh.uv` (Windows) or `curl -LsSf https://astral.sh/uv/install.sh | sh`.
2. At the repository root: `uv sync` (creates `.venv`, ≈ 3 s).
3. Python goes through uv only: `uv add <package>` for a dependency, `uv run …` to run. Never `pip install`.

Client usage: `clients/python/README.md`.

## Reference tests

Each FML of `tests/fml/` is sent to Greta; the face (FAP), body (BAP) and audio it produces are compared with `tests/golden/<name>/`.

```
$env:GRETA_TTS_REPLAY = "tests/tts"; run minimal-headless-activemq   # in another terminal; wait ≈ 20 s
uv run pytest tests/              # ≈ 2 min for the 16 FML; skipped if Greta is not running
```

- **Only one Greta at a time.** Two Gretas (e.g. one in WSL2 and one on Windows: WSL forwards its ports to Windows) both answer every FML, and every capture gets doubled. Before a run: `Get-NetTCPConnection -LocalPort 61613 -State Listen` should show a single `java`.

- On failure, the message gives the FML, the channel and the frames; the new capture is written to `tests/output/<name>/` (ignored by git).
- Tolerances: `tests/tolerances.toml` (why each value, measured noise). Eyes are not compared (random gaze in the Behavior Realizer); the face only during speech; ±1 frame.
- `uv run pytest` alone runs only the client unit tests (no Greta).
- **New references** (`uv run python tests/record.py [names]`) only by hand, when a change of behaviour is intended, with the reason in the commit message. Never to make a failing test pass without understanding why. `meta.json` records the Greta commit, date and machine.
- **Variants**: when the Behavior Planner randomly picks between several behaviours for an FML, each one gets its own reference in a subfolder of `tests/golden/<name>/`, and a capture passes if it matches any of them. `uv run python tests/record.py 07 --variant short` replays the FML until a capture matches none of the existing references, and saves only that one. Current variants: `docs/determinisme-headless.md`.
- **Replayed TTS** (`tests/tts/`): with `GRETA_TTS_REPLAY=tests/tts` set when Greta starts, the AzureTTS worker answers from recordings instead of Azure: no key, no network, identical audio on every run. A sentence that was never recorded gives an explicit error (the test fails with no audio). To record, start Greta with `GRETA_TTS_RECORD=tests/tts` (real Azure) and run `tests/record.py`: each new sentence is saved as `<hash>.wav`, `.events`, `.ssml` (hash of the SSML, voice included). Record again whenever a sentence, its marks or the voice change. PowerShell: `$env:GRETA_TTS_REPLAY = "tests/tts"` before `run`; Linux: `GRETA_TTS_REPLAY=tests/tts ./run.sh …`.
- Watch the test FML in Unity: `run minimal-visual-activemq`, then `uv run python tests/play.py`.
- `GRETA_REQUIRED=1` turns "Greta is not running" into an error instead of skipping the tests (used by the CI).

## Linux (WSL2)

1. Packages: `sudo apt install openjdk-8-jdk ant`; uv: `curl -LsSf https://astral.sh/uv/install.sh | sh`, then **open a new terminal** (or `source ~/.local/bin/env`): uv is not on the `PATH` of the shell that installed it.
2. Clone **in the Linux file system** (`~/projets/greta`), not under `/mnt/c` (slow, case and permissions wrong). To test a branch not pushed yet, add the Windows repository as a remote: `git remote add windows /mnt/c/Users/<you>/projets/greta`.
3. `ant -f build-all.xml`, then `GRETA_TTS_REPLAY=tests/tts ./run.sh minimal-headless-activemq`. For real Azure, copy `SPEECH_KEY.txt` and `SPEECH_REGION.txt` (ignored by git) into `bin/Common/Data/AzureTTS/`. No extra system package is needed by the Azure SDK.
4. Swing windows can stay blank under WSLg until resized (`docs/notes-linux.md`, L3); `_JAVA_AWT_WM_NONREPARENTING=1` may help. Without a screen (CI, SSH): `xvfb-run -a ./run.sh …`.
5. **Stop the WSL Greta when you go back to Windows** (see "Only one Greta at a time").

Status of the Linux problems found in phase 1: `docs/notes-linux.md`.

## CI (GitHub Actions)

`.github/workflows/tests.yml`, on Windows and Linux in parallel: JDK 8, uv, Ant 1.10.15 (downloaded, checksum checked), `build-all.xml`, client unit tests, `tests/test_configs.py`, Greta `minimal-headless-activemq` in replay mode (`xvfb-run` on Linux), `tests/wait_greta.py` (waits until Greta answers `01` with audio), then the 16 reference tests. No secret: TTS is replayed from `tests/tts/`. ≈ 4–5 min per system.

- Runs on every push to `master`, on every pull request to `master`, and by hand (Actions tab → tests → Run workflow; the button appears once the workflow is on `master`).
- On failure: the artifact `failure-<os>` holds `tests/output/` and Greta's log (`greta.log`).
- Checked on 2026-12-15: green on both systems; a deliberately broken beat gesture makes `04` and `11` fail on both.

`.github/workflows/rust.yml`, on Windows, Linux and macOS, checks the Rust port: format, lints and tests of `rust/`, and, in the job `reference`, the same 16 reference tests on `greta-core` alone, without Java; the job `godot` tests the agent's window on Linux, without a screen (Godot 4.8, downloaded, checksum checked). It runs on every push to `master` and `rust-port`, and on every pull request to `master`; on failure, `failure-reference-<os>` holds the captures and the core's log.

## Unity (`minimal-visual`)

1. Project: `git clone https://github.com/isir/gretaUnity` (outside this repository).
2. Unity Hub → editor **2020.3.5f1** (`unityhub://2020.3.5f1/8095aa901b9b`), no extra platform. Activate a license (free Personal license).
3. **Never** open the project with a more recent editor (Unity 6…): the conversion rewrites the project in place.
4. Open the scene `Assets/Scenes/Basic configuration` and click **Play**, then launch `run minimal-visual`.
5. Thrift ports (Greta → Unity): FAP 9700, BAP 9070, audio 9007, commands 9912. Details: `docs/evaluation-unity.md`.

## Known pitfalls

- **CopyLibs required**: some modules (TurnManagement…) compile only thanks to the `Class-Path` that CopyLibs adds to dependency jars. `build-all.xml` passes `tools/ant/…copylibstask.jar` automatically, and the library definitions Modular loads at startup (`tools/ant/nblibraries.properties`).
- **MODIFF / MODIFF_VQ** are not referenced by Modular: `build-all.xml` compiles them separately.
- **Project paths**: two `project.*` entries assumed the folder was named `greta` (fixed). Any new path in a `nbproject/project.properties` must stay relative to the repository.
- **Old `build.xml` at the root**: obsolete (incomplete module list), use `build-all.xml`.
- **`JAVA_HOME` on a recent Java**: Ant refuses to compile; `run.bat`/`run.sh` show a warning. Check the terminal you launch Greta from: a JDK 23 there runs Greta on Java 23.
- **AzureTTS without a key or without network**: the voice list stays empty and the default voice (`en-GB-AdaMultilingualNeural`) is used; each sentence then fails with an explicit error in the log (no audio). With `GRETA_TTS_REPLAY`, neither is needed.
- **Errors at every startup, not blocking** (pre-existing): two XML errors in `bin/Modular.xml` (`frame` found where `parameter` is expected; the line numbers move as the file changes), `NullPointerException` in `IniManagerFrame`, "Failed to load parameter" for InterruptionClicker/TurnManagementWoZ.
- **Broker port taken by Windows** (Windows): 61613 and 61616 lie in Windows' range of temporary ports, so another program (seen: the Settings app, even with its window closed) can hold one by chance. The embedded broker then does not start, its error goes only to Greta's log window, and `tests/wait_greta.py` waits in vain. Check with `Get-NetTCPConnection -LocalPort 61613,61616 | Select-Object LocalPort, State, OwningProcess`, stop that process, restart Greta.
- **Determinism**: two runs do not give identical files (Azure, body noise, Planner choices). See `docs/determinisme-headless.md`.
- **Laugh**: `<laugh>` produces neither audio nor animation (no laugh synthesizer in the configs; its recorded data is not in the repository). The request still ends.
- **Failed Azure request** (slow answer, network cut): that sentence has no audio and no animation. Before phase 3 the next sentence was lost too (`NullPointerException` in `Speech.getCurrentPlayingScheduledSpeech`); fixed in `fix/speech-crash-slow-azure`.
