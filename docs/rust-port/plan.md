# Rust port of Greta: plan

Status: **approved** by the maintainer on 2026-12-20. The open questions of §9 are still open: each is settled
before the step that depends on it, and the answer is recorded here.
Date: 2026-12-20. Branch: `rust-port`.

## 1. Goal and fixed decisions

**The Rust port is an alternative next to the Java, not its successor (maintainer, 2026-12-23).** Whoever starts Greta
chooses one of the two. The Java modules and their configurations stay, are kept working, and nothing of them is removed
or archived because of the port. This takes the place of the goal of 2026-12-20, "remove Java as completely as
possible", which settled the choices that were open until then; those choices stand.

A headless Rust core: **FML in, FAP/BAP frames and audio out**, that does without the Java modules, ported one at a
time. These decisions are taken; this plan does not revisit them.

- **Scope.** No Swing window is ported. Python model inference stays Python (Sam VAP in TurnManagement,
  MODIFF / MODIFF_VQ). MaryTTS is out of scope.
- **Method.** Module by module. A Rust module runs next to the Java one and talks to it over the existing
  ActiveMQ/TCP boundary; it replaces the Java module only once its output matches the golden references.
- **Messages.** A STOMP client to the ActiveMQ broker (choice in §5).
- **TTS.** One trait (text or SSML in, audio and phoneme timings out). Default: local CereProc through a separate
  `-sys` crate behind a cargo feature (`bindgen` was planned; there is no C interface, see §5). Azure optional. Both
  record and replay; CI replays only. The CereProc SDK, voices and licences are proprietary: never committed, paths
  from the environment.
- **Rendering.** Godot 4.x replaces Unity, on Windows, Linux and macOS. A thin GDScript client receives frames
  over TCP or WebSocket (no godot-rust). Character assets in glTF.
- **License.** `GPL-3.0-or-later` for every Rust crate (decided 2026-12-20, §9 Q1).

Working rules (also in `CLAUDE.md`): `rust-port` branch only, user's git identity only, no AI attribution; every
dependency checked with `cargo search` and docs.rs before it is added; one module per commit series; anything not
checked is marked **unverified**.

## 2. What exists today

Facts from the repository at `ec228eb3` (sources in brackets).

**Pipeline** (`bin/Configurations/Minimal/minimal-headless-activemq.xml`): ActiveMQ Cancelable FML Receiver →
Behavior Planner → Behavior Realizer → Animation / Face / Lip Model / Audio keyframe performers → Simple AU
Performer → Lip Blender → MPEG4 Animatable, Frame Recorder and the ActiveMQ FAP, BAP, Audio and BML Callbacks
Senders. TTS: AzureTTS, whose Python worker runs under `uv run`. Inside Greta, modules are connected in-process
by Java interfaces (Modular connectors), not by the broker.

**Bus** (`EmbeddedBroker.java`, `ActiveMQBase.java`, the config, `clients/python/greta_client/`):

| What | Transport | Destination | Format |
|---|---|---|---|
| Greta modules ↔ broker | OpenWire, port **61616** | | JMS |
| External clients ↔ broker | STOMP, port **61613** (embedded ActiveMQ, `activemq-all-5.15.10.jar`) | | STOMP; the Python client uses `stomp.py` |
| FML in | | `/topic/greta.input.FML` | text, header `content-id` = request id; sent **without** `content-length` so ActiveMQ makes a JMS TextMessage (`client.py`: `auto_content_length=False`) |
| Cancel | | `/topic/greta.input.cancel` | text: request id |
| FAP frames | | `/topic/semaine.data.synthesis.lowlevel.video.FAP` | text: per frame a mask line then `frame value...` (`messages.py`, `parse_frames`) |
| BAP frames | | `/topic/BAP` | same text format |
| Audio | | `/topic/audio` | binary PCM (JMS BytesMessage); headers with spaces in their names: `start at`, `sample rate`, `sample size in bits`, `is big endian`, `channels`, `content-id` (`AudioSender.java`) |
| Feedback | | `/topic/greta.output.feedback.BML` | headers `feedback-id`, `feedback-type` (`start`/`end`/`stopped`), `feedback-time` (ms) |
| SEMAINE commands | | `/topic/semaine.data.synthesis.lowlevel.command` | text `dataInfo` / `playCommand` around every FAP and BAP message (found in capture C1; no known consumer) |
| Furhat | | `/topic/greta.furhat.SpeechText`, `/topic/greta.furhat.Audio` | published by the AzureTTS (and CereProc) module itself, hard-coded to `localhost:61616` (`AzureTTS.java:178-179`); audio as binary |

Exact formats, with captured examples: the contracts in `docs/rust-port/contracts/` (capture C1, 2026-12-20).
Frames are 40 ms (25 fps, `FRAME_S = 0.04`). Request ids must not contain `_`, whitespace, `stop` or `renew`.
Greta handles FMLs one at a time (`docs/choix-pont.md`). Unity uses Thrift instead: FAP 9700, BAP 9070, audio
9007, commands 9912 (`BUILD.md`).

**Existing Java ↔ bus cut points** (`auxiliary/ActiveMQ/.../semaine/`): FML (`FMLSender`, `FMLReceiver`,
`CancelableFMLReceiver`), **BML** (`BMLSender`, `BMLReceiver`, through `BMLTranslator`), FAP and BAP (senders and
receivers), audio (sender only), callbacks (senders and receivers). `KeyFrameSender` is an unfinished TODO with
no receiver: **there is no usable cut point between the Realizer and the keyframe performers.**

**TTS worker protocol** (`bin/Common/Data/AzureTTS/azuretts_server.py`): stdin
`synth <voice> <audio_file_name> <nbytes>\n<SSML>`, stdout `viseme <ms> <id>` / `bookmark <name> <ms>` lines then
`done` or `error <message>`. Replay files `tests/tts/<key>.{wav,events,ssml}`, key = first 16 hex digits of the
SHA-256 of the adapted SSML (voice included).

**CereProc** (`auxiliary/TTS/CereProc/`): the Java module loads `cerevoice_eng` (`.dll`, `.dylib`, `.so`) from
`CEREPROC_DEPENDENCIES_PATH`, voices from `CEREPROC_VOICES_PATH` (`bin/Greta.ini`), and uses `CPRCEN_engine_new`,
`CPRCEN_engine_load_voice`, `CPRCEN_engine_open_default_channel`, `CPRCEN_engine_channel_speak`,
`CPRC_abuf_*` (audio and its phone / word / mark transcription), `CPRCEN_engine_channel_interrupt_legacy`.

**Tests**: client unit tests (`uv run pytest`), config loading (`tests/test_configs.py`), and 16 reference FML
compared with `tests/golden/` under `tests/tolerances.toml` (BAP values ±3000, FAP ±150 during speech, ±1 frame,
eyes ignored, audio duration ±0.05 s). Goldens were recorded on Windows with AzureTTS; CI replays the TTS on
Windows and Linux. **macOS is not covered** by `BUILD.md` or the CI.

## 3. Module inventory and recommendation

From `uv run python tools/module_inventory.py` (run 2026-12-20). "Supported" = number of the 5 supported configs
(`tests/supported_configs.txt`) that need the project; the 4 minimal configs plus
`20260731- Greta - Expé Joel_MODIFF_VQ.xml` (below "MODIFF_VQ config"). Java line counts exclude tests.

Recommendations: **Port** (to Rust, in the step given in §6), **Keep Java** (stays as it is for now),
**Keep Python** (model inference), **Drop** (not ported; archived by the `docs/attic.md` procedure when the user
decides, independent of the port).

### 3.1 The headless core (the four minimal configs)

| Project | Supported | Java lines | Modular modules (supported configs) | Recommendation | Why |
|---|---|---|---|---|---|
| `core/MPEG4` | 5 | 4,793 | Lip Blender, MPEG4 Animatable, Frame Recorder | **Port** (types in step 1, the rest in step 7) | FAP/BAP frame types are the output format of the whole core |
| `auxiliary/ActiveMQ` | 5 | 5,386 | FML receiver, FAP/BAP/Audio/Callbacks senders, Embedded Broker | **Port** the message formats (step 1); **Keep Java** modules as the bridge | Their wire formats are the contract between Rust and Java during the whole transition; the broker question is Q4 |
| `core/Intentions` | 5 | 2,111 | (FML File Reader is Swing) | **Port** (step 6) | FML parsing, needed by the Planner. The file-reader window is not ported |
| `core/BehaviorPlanner` | 5 | 6,758 | Behavior Planner | **Port** (step 6) | FML → BML, data driven (lexicon XML); BML cut point exists |
| `core/Signals` | 5 | 18,557 | Face / Audio keyframe performers, Simple AU Performer | **Port** (step 7, BML part in step 6) | Signal model and BML translation, needed by Planner and Realizer |
| `core/BehaviorRealizer` | 5 | 6,367 | Behavior Realizer | **Port** (step 7) | BML → keyframes, TTS, callbacks. Highest risk (timing, history of the gaze bug) |
| `core/BodyAnimationPerformer` | 5 | 6,137 | Animation Keyframe Performer | **Port** (step 7) | Body keyframes → BAP |
| `core/AnimationCore` | 5 | 11,307 | (library) | **Port** what step 7 needs | Skeleton and IK used by body animation |
| `auxiliary/AnimationDynamics` | 5 | 74,988 | (library) | **Not ported** (2026-12-22) | 91 % is a copy of JOML (MIT); the body path loads none of its classes (Q13) |
| `core/LipModel` | 5 | 2,797 | Lip Model | **Port** (step 7) | Phonemes → lip FAP |
| `core/Feedbacks` | 5 | 1,747 | (Feedbacks window, MODIFF_VQ config only) | **Port** the callback logic with the Realizer (step 7); window not ported | Start/end/stopped feedback is part of the output |
| `core/Util` | 5 | 20,502 | Character Manager, Environment | **Port in parts**, inside the crates that need them | IDs, clock, ini and XML helpers; no big-bang port |
| `core/Utilx` | 5 | 9,621 | Ini Manager, Logs, Log Frame, TTS controller | **Keep Java** (Swing); the few non-GUI behaviours move into the launcher/config of the Rust core | GUI is out of scope |
| `auxiliary/TTS/AzureTTS` | 4 | 1,483 | AzureTTS | **Port** the interface: `greta-tts` trait + `greta-tts-azure`; **Keep Python** worker for Azure itself | No official Azure Speech SDK for Rust (**unverified**); the worker protocol is already a process boundary |
| `auxiliary/SocialParameters` | 5 | 787 | (compile dependency of ActiveMQ, EmotionML, Thrift) | **Keep Java**; port only if the Planner needs it (check in step 6's contract) | Not on the data path as far as checked (**unverified**) |
| `auxiliary/EmotionML` | 5 | 269 | (compile dependency of ActiveMQ) | **Keep Java**, not ported | No supported config uses its modules |
| `auxiliary/GretaFurhatInterface` | 4 | 1,811 | (compile dependency of AzureTTS, CereProc) | **Keep Java**, not ported | Furhat output is outside the headless core (Q15) |
| `auxiliary/Thrift` | 2 | 9,385 | Thrift FAP/BAP/Audio senders, Command Receiver | **Keep Java** with the Unity configs; not ported | Unity bridge only. The window in Godot (step 5) is the alternative without Unity |

### 3.2 Only the MODIFF_VQ config

All **Keep Java** (or **Keep Python** for the models) until step 9: this experiment config uses a separate broker
(`ActiveMQ Broker`), CereProc, Ogre and sensors, and is not on the headless core's path (Q6). What step 9 ported of it
stands module by module in `contracts/modiff-vq-config.md` (2026-12-23); the table below is how the configuration runs
with Java, which is unchanged.

| Project | Modules | Recommendation |
|---|---|---|
| `auxiliary/MODIFF_VQ` | MODIFF_VQ | Keep Python model, Keep Java glue |
| `auxiliary/TurnManagement` | TurnManagementModel | Keep Python (Sam VAP), Keep Java glue |
| `auxiliary/TTS/CereProc` | CereProc | **Port** as the default TTS implementation of `greta-tts` (step 4); the Java module stays |
| `auxiliary/OgrePlayer` | Ogre Player | **`greta-avatar`** and the Godot client (step 5, 2026-12-23); the Java stays |
| `core/GestureAnimation`, `auxiliary/BVHMocap` | (libraries of the config) | Keep Java |
| `auxiliary/DeepASR`, `LLM`, `MeaningMiner`, `Microphone`, `Microsaccade`, `OSC`, `OpenFaceFix`, `Incrementality` | DeepGram, MI Counselor RL, Microphone, Microsaccade, OpenFace2 reader, … | Keep Java |
| `core/Interruptions` | (compile dependency of Incrementality) | Keep Java |

### 3.3 Needed by no supported config

`tools/module_inventory.py` marks these "can be archived": `core/ListenerIntentPlanner`, `core/SubjectPlanner`,
`auxiliary/ASAP`, `auxiliary/MODIFF`, `auxiliary/SampleModule`, `auxiliary/TTS/MaryTTS`, `tools/CorrectionMesh`,
`tools/Editors`, `tools/GestureAnimationEditor`. **Drop**: not ported; archiving them is a separate decision.

## 4. Architecture of the port

```
rust/crates/greta-bus            STOMP client, message types and their text/binary codecs, capture tool
rust/crates/greta-launcher       starts Greta and the Rust modules, one instance only, readiness, clean stop
rust/crates/greta-tts            TTS trait, replay and record, worker-protocol server
rust/crates/greta-tts-cereproc-sys   calls cerevoice_eng as Java does (feature `cereproc` of greta-tts)
rust/crates/greta-tts-azure      optional Azure implementation (through the Python worker first)
renderer/godot/                  Godot 4 project: thin GDScript client, glTF character
```

Crates for the Planner and the Realizer are added when their step starts (names decided then).

**Side by side.** A Rust module under test never publishes on the destination its Java counterpart uses. It
publishes on a shadow destination (proposed: the same name prefixed with `greta.shadow.`), with the same request
id. A comparator subscribes to both and compares them with the reference harness (`tests/reference.py`) and the
unchanged `tests/tolerances.toml`. The switch to the Rust module is a separate commit that changes the config,
done only after the golden tests pass with the Rust module in place. Rust-port configs go in a new folder
(proposed: `bin/Configurations/RustPort/`), the minimal configs stay as they are.

**Message codecs.** Exactly the formats of §2. Text frames must survive round-trips byte for byte; tests use
messages captured from a running Greta, kept as fixtures.

**TTS trait** (proposal, decided in step 3's contract): input = text or SSML plus voice; output = audio (PCM and
format), timed units (phoneme or viseme with start and end), marks (bookmark name and time). Azure gives visemes,
CereProc phones: the trait carries both and the consumer maps them, as the Java modules do. Every implementation
can run in record mode (writes `<key>.wav`, `<key>.events`, `<key>.ssml`) and replay mode (reads them; an unknown
key is an error, never silence), with the same file format and key as `tests/tts/` so the existing recordings
keep working.

**CereProc `-sys` crate** (changed on 2026-12-23). bindgen on the SDK's header was planned. What there is of CereProc
has no header, and its DLLs export only the functions of the jar. So the crate loads the same file as Java when the
program starts, and calls the same functions with a small environment of its own (`contracts/cereproc.md`, "The Rust
side"). Nothing of CereProc is needed to build it. Files: where Java looks, or `CEREPROC_SDK_DIR`, `CEREPROC_VOICE`
and `CEREPROC_LICENSE`. Without the `cereproc` feature nothing of it is compiled.

**Launcher.** Replaces `run.sh`/`run.bat` and the remaining `.bat`/`cmd.exe` calls on the core's path: resolves the
config alias, checks JDK 8 and uv, refuses to start when port 61613 already listens, starts
`java -Dfile.encoding=UTF-8 -jar Modular.jar <config>` in `bin/` and the Rust modules, waits for readiness the way
`tests/wait_greta.py` does, forwards logs, stops every child on exit. The shell scripts stay.

**Renderer** (changed 2026-12-23, `contracts/godot-renderer.md`). The Godot client never speaks STOMP. A program of its
own, `greta-avatar`, subscribes to the FAP, BAP, audio and feedback topics, turns FAP and BAP into rotations, places and
sizes of the character's bones, and serves these and the sound to Godot over TCP on the same computer
(`StreamPeerTCP`), with the 40 ms frame number so Godot can buffer ~100 ms as `docs/choix-pont.md` measured. It also
converts the characters from Ogre's formats to glTF. Godot 4.8 (checked 2026-12-23).

## 5. STOMP client: `async-stomp`

Checked 2026-12-20 with `cargo search`, `cargo info`, the crates.io API, GitHub, and by reading both crates'
source (`frame.rs`/`client.rs` of async-stomp 0.7.0, `codec.rs`/`parser.rs` of iridium-stomp 0.6.0).

What Greta needs from the client, from §2: STOMP 1.2 against ActiveMQ 5.15; **text SEND frames without
`content-length`** (or the FML arrives as a BytesMessage and the Java `TextReceiver` cannot read it); binary
MESSAGE bodies read through `content-length` (audio); custom headers on SEND and all headers readable on MESSAGE,
including names with spaces (`start at`); topics; heart-beating; tokio.

| | async-stomp 0.7.0 | iridium-stomp 0.6.0 |
|---|---|---|
| License (crate) | EUPL-1.2 | MIT (the GitHub repository now shows Apache-2.0: **unverified** which applies to later versions) |
| First release / latest | 2024-10-29 / 2026-09-15 (8 versions) | 2026-01-14 / 2026-09-18 (10 versions) |
| Downloads (total / 90 days) | 42,589 / 19,049 | 825 / 284 |
| Repository | 7 contributors, 0 open issues or PRs, last push 2026-09-17 | 5 contributors (one author with 148 commits), 22 open issues or PRs, last push 2026-11-12, fixes merged after 0.6.0 (duplicate subscribe, heartbeat shutdown) not yet released |
| Text SEND without `content-length` | yes: added only when the body contains NUL, with a comment about ActiveMQ's text/binary mapping | yes: added when the body contains NUL or is not UTF-8 |
| Header names with spaces, STOMP 1.2 escapes | yes / yes | yes / yes |
| ActiveMQ coverage | `tests/activemq.rs` regression tests | none found |
| Level | low-level stream/sink of frames; reconnection is ours to write | higher level: connection, subscriptions, retry and reconnection |
| Dependencies of note | rustls, tokio-rustls, webpki-roots always compiled (TLS unused here) | tracing, thiserror; MSRV 1.88 |
| `unsafe` in `src/` | none | none |

**Choice: `async-stomp`**, behind `greta-bus`'s own small client interface so it can be swapped without touching
the modules. Reasons: it is the one tested against ActiveMQ and states the exact `content-length` rule Greta's
FML path depends on; longer release history and far wider use; no open issues. Costs: we write reconnection
ourselves (the Python client has none either), TLS dependencies we do not use, one main maintainer. The version is
re-checked when step 1 adds it.

**Condition** (accepted 2026-12-20, Q2): EUPL-1.2 in a GPL v3 program. EUPL-1.2 lists GPL v3 among its compatible licences, which as I read
it allows distributing the combined work under GPL v3; this is not legal advice and needs the user's decision
(Q2). If it is refused, iridium-stomp is the fallback, after its next release and after confirming its license.

## 6. Order of work and how each step is verified

Each step: contract first (`module-contract`), tests first (`test-driven-development`), its own commit series,
Rust gates (`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`) and `uv run pytest`
before every commit; reference tests whenever what runs changes.

| Step | Work | Java replaced | Verified by |
|---|---|---|---|
| 0 | Skills, `CLAUDE.md`, this plan, empty workspace (done in this phase) | none | `cargo build`, fmt, clippy, test; `quick_validate.py` on every skill |
| 1 | Rust CI job (fmt, clippy, test on Windows, Linux, macOS) and **`greta-bus`**: codecs for every message of §2, STOMP client, a capture tool equivalent to `clients/python` | none | Codec tests on fixtures captured from Greta (round-trip byte for byte). With Greta running: the Rust capture of the 16 FML passes the same comparison against `tests/golden/` as the Python capture (the capture format or a converter is decided in the contract) |
| 2 | **`greta-launcher`** for the test path | `run.sh`/`run.bat` on the test path (scripts kept) | CI starts Greta with the launcher on Windows and Linux; the 16 reference tests pass; a second instance is refused while 61613 listens; every child stops on exit |
| 3 | **`greta-tts`**: trait, replay and record in the `tests/tts/` format, and a worker binary speaking the AzureTTS stdin/stdout protocol | the Python worker, in replay mode only | Replay unit tests: for every entry of `tests/tts/`, same WAV bytes and events as the files. Then CI runs Greta with the Rust worker in replay mode: 16 reference tests pass with goldens and tolerances untouched. Needs a Java change to make the worker command configurable (Q3) |
| 4 | **`greta-tts-cereproc-sys`** + CereProc implementation (feature `cereproc`), record and replay. **Done 2026-12-23**, but for the check with the real engine, on Windows (`step-4-by-hand.md`) | none in CI | Builds with and without the feature; locally with the SDK: synthesis of the test sentences, phone timings compared with the Java CereProc module on the same text. CI: replay only. No CereProc golden exists yet (Q7) |
| 5 | **Godot renderer**: `greta-avatar` (converter, mapping, TCP bridge), GDScript client, glTF character (parallel track, independent of 6–7) | none: Thrift and Unity stay | Bridge unit tests on fixtures; Godot plays `tests/play.py` output on Windows, Linux, macOS (manual check, recorded); frame timing within the ~100 ms buffer |
| 6 | **Behavior Planner** (FML → BML), with the FML/intentions and signal/BML parts it needs | Behavior Planner | First a **loopback check with Java only**: Java Planner → `BMLSender` → `BMLReceiver` → Java Realizer must pass the 16 reference tests, or the BML cut point loses information and we stop (Q11). Then the Rust Planner side by side (its BML vs the Java BML on the same requests), then Rust Planner → Java Realizer passes the 16 reference tests |
| 7 | **Realizer and performers** (BML → keyframes → FAP/BAP/audio/feedback), with LipModel, body animation and the MPEG4 frame output, as one unit because no keyframe cut point exists | Behavior Realizer, keyframe performers, Lip Model, Lip Blender, Simple AU Performer, the parts of MPEG4 Animatable on the output path | Sub-steps unit-tested against fixtures recorded from Java (how to record keyframes without changing Java behaviour: Q12). Side by side on shadow topics, then the 16 reference tests with the Rust core producing every frame |
| 8 | **Headless core in Rust end to end** on the `minimal-headless-activemq` path | the remaining Java on that path (the broker per Q4) | 16 reference tests on Windows and Linux in CI, plus macOS for the Rust side; the Java configs still pass, for comparison |
| 9 | The modules of the MODIFF_VQ configuration (Q6; until 2026-12-20 this row was "Retirement", which was dropped on 2026-12-23) | none: they stay | `contracts/modiff-vq-config.md`; by hand: `step-9-by-hand.md` |

"Java replaced" names what the Rust part can stand in for in a running Greta. The Java itself stays (§1).

Order rationale: the bus and its formats come first because every later comparison runs through them; the
launcher and TTS replay make Rust part of the CI run early without touching Greta's behaviour; the Planner comes
before the Realizer because a lossless cut point (BML) already exists between them, while the Realizer has none
and must move with its performers.

## 7. Verification, in general

- **Goldens are the specification.** No step re-records `tests/golden` or `tests/tts` or loosens
  `tests/tolerances.toml` (`golden-rules`); a Rust module that needs a looser tolerance does not match yet.
- **Three layers** as in `CLAUDE.md`, plus the Rust gates; the Rust CI job runs on Windows, Linux and macOS, the
  Greta reference job on Windows and Linux as today.
- **Fixtures** are recorded from a running Greta, never written by hand, kept small, and their origin (FML,
  commit) noted next to them.
- **Side-by-side runs** report differences per stream with the same messages as `tests/test_reference.py`.

## 8. Not in this plan

Swing windows; MaryTTS; Python model inference (Sam VAP, MODIFF, MODIFF_VQ, and the scripts for speech recognition and
the language model); the MODIFF_VQ config's Ogre module (the Java side of its sensors, ASR and LLM is step 9, Q6);
archiving unused modules (§3.3), which is independent of the port.

## 9. Open questions

1. **License field**: `GPL-3.0-only` or `GPL-3.0-or-later`? Found: `LICENSE` is the GPL v3 text; the NetBeans
   header template `license-greta.txt` says "version 3 of the License, or (at your option) any later version";
   901 Java files still carry the LGPL-v3-or-later header from before the 2024 relicensing; `README.md` says
   `master` is GPL v3. **Decided 2026-12-20: `GPL-3.0-or-later`**, set in `rust/Cargo.toml` for every crate.
2. **EUPL-1.2 dependency** (`async-stomp`) in the GPL v3 program: acceptable? Otherwise iridium-stomp (§5).
   **Decided 2026-12-20: accepted**; its version is checked again when step 1 adds it.
3. **TTS boundary**: may step 3 use the AzureTTS worker's stdin/stdout protocol as the first Rust replacement
   point? It is an existing process boundary but not ActiveMQ/TCP, and it needs a small Java change (worker
   command configurable instead of fixed `uv run python azuretts_server.py`).
   **Decided 2026-12-20: yes**, including that Java change (with its contract first).
   Switch: environment variable `GRETA_TTS_WORKER`. Verification of step 3: on macOS only, `tests.yml` unchanged
   (decided 2026-12-20).
4. **Broker in the end state**: keep the Java embedded ActiveMQ as a separate process, run a standalone ActiveMQ
   Classic, or replace it (a Rust or other STOMP broker)? Until decided, the Java broker stays.
   **Direction 2026-12-20 (delegated): no Java broker in the end state** — the Rust core serves the STOMP topics
   clients use, or a non-Java broker does; designed with its own contract in step 8.
   **Decided 2026-12-22**: a small STOMP broker inside the Rust core (`contracts/stomp-broker.md`).
5. **Godot assets**: where does the glTF character come from (the Unity project `isir/gretaUnity`, Ogre meshes?),
   under which license, and who owns the FAP/BAP → blendshape and bone mapping that Unity holds today?
   **2026-12-23: characters and mapping are in this repository** (`bin/Player/Data/media`, the Java Ogre Player); the
   face is moved by bones, there are no blend shapes. **The licence of the characters is still open**, so the converted
   files are not committed. Contracts `godot-renderer.md` and `ogre-player.md` reviewed the same day; plan
   `plans/2026-12-23-godot-renderer.md`.
6. **MODIFF_VQ config**: stays on Java for the whole port, or does it have to move to the Rust core too?
   **Direction 2026-12-20 (delegated): it moves too**, after the core (step 9 of the new order); its Python models
   (MODIFF_VQ, Sam VAP) stay Python. **2026-12-23**: contracts reviewed,
   `contracts/modiff-vq-config.md` first; plan `plans/2026-12-23-rust-core-step-9.md`.
7. **CereProc as default TTS**: the goldens are Azure recordings. Making CereProc the default of the Rust core needs
   new references recorded by you (`golden-rules`). Which SDK version and platforms, and can the CI ever use it
   (licence)? **2026-12-23**: the maintainer gave the module and six voices, whose licences end on 2027-01-10; the
   library is for Windows only. CereProc is the default where its library and the voice are (`GRETA_TTS`); the goldens
   stay Azure's, and the CI speaks with a pretend engine.
8. **macOS**: Greta's Java side is not supported on macOS in `BUILD.md` or the CI (JDK 8 on Apple Silicon not
   checked: **unverified**). Should macOS be added to the Greta CI, or only to the Rust job?
   **Decided 2026-12-20 (in part):** the step-1 fixtures are recorded on the maintainer's Mac, with JDK 8 and
   Ant installed through Homebrew; whether Greta runs there is found out by doing it. The CI question stays open.
   **Result 2026-12-20:** with Amazon Corretto 8u514 (arm64, unpacked in `~/Library/Java/JavaVirtualMachines/`; the
   Homebrew JDK 8 casks are `.pkg` installers needing an admin password, and Temurin 8 is Intel-only on macOS) and
   Ant 1.10.18 from Homebrew, `build-all.xml` compiles and the 6 config tests and 16 reference tests pass
   (replayed TTS).
9. **CI**: may step 1 add a Rust job to `.github/workflows/tests.yml`?
   **Decided 2026-12-20:** a separate workflow, `.github/workflows/rust.yml`; `tests.yml` is not changed.
10. **Toolchain**: edition 2024 is used; pin a toolchain (`rust-toolchain.toml`) and an MSRV, or follow stable?
11. **BML cut point**: if the Java-only loopback (step 6) fails the reference tests, fix the Java BML translation
    first (a behaviour change, so its own decision) or port Planner and Realizer together?
    **Loopback result 2026-12-20** (macOS, `bin/Configurations/RustPort/loopback-bml-headless-activemq.xml`: Planner →
    ActiveMQ BML Sender → `greta.loopback.BML` → ActiveMQ BML Receiver → Realizer, Java only): **20/22 pass, the cut
    point is lossy.**
    - `10-rire`: "bap: no frames, reference has 2". `BMLTranslator.SignalsToBML` has no branch for `LaughSignal`:
      the laugh's BML is an empty `<bml/>` (the reader does handle `<laugh>`, `BMLTranslator.java:118`).
    - `07-emotion-tristesse`, deterministic (3/3): FAP 19–22 (eyelids) off by up to 595 against the main reference.
      `GazeSignal.toXML` (`GazeSignal.java:410-450`) writes target, origin, influence and offsets but not the gaze's
      lexicon reference nor its action units: the sadness's "look down" arrives as `offsetDirection="FRONT"`.
    - Also seen: `SignalsToBML:1057` (`!= "" || != null`, always true) sets the BML root `id` to the FML's bml id,
      null here, so the receiver falls back to `content-id` and feedback ids stay right; the receiver creates a new
      `ID`, so a cancel (by object reference) would no longer reach the Realizer (not tested).
    **Decided 2026-12-20 (maintainer): option C, port the Planner and the Realizer together** — see "Rust core"
    in section 10. The BML translation stays as it is (not fixed).
12. **Keyframe fixtures for step 7**: allow a test-only Java addition that dumps keyframes (no behaviour change),
    or rely only on end-to-end comparison?
13. **`auxiliary/AnimationDynamics`** is 74,988 Java lines: what is it (bundled third-party library?), and what is
    its license? To check before step 7. **Answered 2026-12-22**: 91 % is a copy of JOML (MIT); the body path loads none
    of its classes, so it is not ported (`contracts/animation-keyframe-performer.md`, "Size of the code").
14. **Configs**: add the Rust-port configs to `tests/supported_configs.txt` as they appear?
    **Decided 2026-12-22**: nothing to add, the core reads no Modular config (`contracts/headless-core-switch.md`).
15. **Furhat** (`GretaFurhatInterface`, needed to compile AzureTTS and CereProc): out of scope for the Rust core?
16. **Shadow destination naming** (`greta.shadow.<topic>`): fine, or another convention?

## 10. Progress

**Step 1 (bus), done 2026-12-20** (on `rust-port`, not pushed):
- Contracts of the six bus modules, reviewed (`docs/rust-port/contracts/`).
- `.github/workflows/rust.yml`; its three commands pass locally. First runs on GitHub on 2026-12-22, once
  the branch was pushed: the first two failed on Windows only, on tests that compared line ends and path separators (fixed
  in `48ff99e0`, `2e2c0745`); run 51018984284 passes on Windows and Linux.
- `greta-bus`: frame text codec, every message of the contracts, FML and cancel requests (Python client rules),
  the `async-stomp` adapter, `BusClient`, `Recording` and the `greta-capture` tool; 33 unit tests, 11 fixture tests
  on frames recorded from Greta (`crates/greta-bus/tests/fixtures/`), 2 live tests (ignored without Greta).
- Verified on macOS arm64 against `minimal-headless-activemq` (replayed TTS): the live tests pass, and the Rust
  captures of the 16 reference FML match `tests/golden/` through the unchanged `tests/reference.py` and
  `tests/tolerances.toml` (16/16; the same captures under wrong names: 0/3).
- **Not verified**: the live tests and the golden comparison on Windows and Linux (no Greta in `rust.yml`).
- Still open for later steps: whether a Rust sender must emit the SEMAINE command topic (FAP/BAP contracts, step 7).

**Step 2 (launcher), done 2026-12-20 on macOS only** (on `rust-port`, not pushed):
- Contract `contracts/run-scripts.md`, reviewed; decisions: the Java warning is kept, both broker ports are checked,
  verification on macOS only for now (`tests.yml` unchanged).
- `greta-launcher`: same resolution, messages and Java command line as `run.sh`; refuses to start while 61613 or
  61616 is in use; `--wait` (readiness of `tests/wait_greta.py`); `--log`; stops Greta with SIGTERM on Ctrl+C or
  SIGTERM. 23 unit tests, 1 live test (ignored without Greta).
- Verified on macOS arm64: usage and unknown-configuration output identical to `run.sh`'s; ready after 8 s; a second
  launcher refused; 16 reference and 6 config tests pass against the launched Greta; SIGTERM and SIGINT leave no
  process and free the port.
- **Not verified**: Windows and Linux (including whether killing Java there also ends its `uv`/Python children, and
  the two Windows unit tests of `supervise.rs`, never compiled here). `run.sh` and `run.bat` stay.

**Order changed 2026-12-20 (delegated, to remove Java sooner)**: 3 → 6 (Planner) → 7 (Realizer and performers)
→ 8 (core end to end in Rust, including what Modular does — loading a config and wiring the modules — and the broker,
Q4) → 9 (the Java modules of the MODIFF_VQ config, Q6). Steps 4 (CereProc: the module and voices came on 2026-12-23)
and 5 (Godot: the character assets were found on 2026-12-23, Q5) run in parallel once their inputs exist. Each step still starts with
its contracts and the maintainer's review.

**Step 3 (TTS worker), done 2026-12-20 on macOS only** (on `rust-port`, not pushed):
- Contracts `azuretts-worker.md` and `azuretts.md`, reviewed (choice delegated).
- Java: `GRETA_TTS_WORKER` names another worker program (`AzureTTS.java`, ~20 lines); unset, the 16 reference and 6
  config tests pass with the Python worker.
- `greta-tts`: SSML adaptation, key, protocol, `Synthesizer` trait, `Replay`, worker loop, `greta-tts-worker`
  binary; 22 unit tests, 3 tests on the real Java↔worker traffic of a whole run: the Rust worker prints exactly the
  Python worker's 688 lines and writes the same audio.
- In Greta (launcher, `GRETA_TTS_WORKER` = the Rust worker, no Python worker running): 21 of 22 tests passed, the one
  failure being `10-rire` (no `end` within 60 s); the Rust captures of the 16 FML in the same session match the golden
  references 16/16.
- That failure is **pre-existing** and intermittent: a laugh after a sentence loses its `end` in 3/10 rounds with the
  Rust worker, 3/10 with the Python worker, 6/10 with `run.sh` and the Python worker. **Root cause** (2026-12-20): a
  zero-length request registered after Greta's clock passed its start gets `dead` instead of `start`/`end`
  (`CallbackSender.java:81-95`); clients wait for `end`. **Fixed** with the maintainer's approval (commit `a9cb6125`,
  contract `behavior-realizer-callbacks.md`): a live regression test failed before and passes after; with `run.sh`,
  20/20 requests end (was 6/10 laughs lost); the 16 reference tests pass. The Rust Realizer (step 7) keeps the rule.
- **Not verified**: Windows, Linux; Azure synthesis and record mode (no synthesizer in Rust yet, by design).

**Rust core (steps 6 and 7 merged, decided 2026-12-20, Q11 option C).** The BML cut point is lossy and no keyframe
cut point exists, so FML parsing, the Planner, the Realizer and the keyframe performers are ported as one unit, the
"Rust core", and validated only at the lossless boundaries: FML in; FAP, BAP, audio and feedback out. The Rust core
subscribes to the FML topic next to the Java receiver and publishes on shadow topics (`greta.shadow.<topic>`) until
it passes the 16 reference tests; the switch to it is step 8. Stages, each starting with its contracts and the
maintainer's review:
1. **Intentions, planning, timing, audio**: FML → intentions → signals → schedule, speech through `greta-tts`.
   Checked against the Java core and the goldens by audio duration and start, and feedback times.
2. **Body**: BAP frames. Checked by the BAP streams of the goldens.
3. **Face and lips**: FAP frames. Checked by the FAP streams of the goldens.
4. **Cancel and callbacks**: stop, dead/stopped, the zero-length rule (`behavior-realizer-callbacks.md`).
Stage 1's contracts were reviewed on 2026-12-20 (`fml-to-intentions.md`, `behavior-planner.md`,
`behavior-realizer-timing.md`); its acceptance is the last of them: each Rust pass within [min − 40 ms, max + 40 ms]
of at least 5 Java passes for the request duration, same audio, start within one frame of the audio.
Inside a stage, intermediate Java values may be recorded by temporary instrumentation (never committed) to localise a
mismatch; acceptance is always the unchanged reference comparison.

**Rust core, stage 1 (intentions, planning, timing, audio), accepted 2026-12-21 on macOS only** (on `rust-port`;
plan `plans/2026-12-20-rust-core-stage-1.md`):
- `greta-core` reads the FML requests next to Java and publishes audio and `start`/`end` feedback on the
  `greta.shadow.` topics. Its planner makes the same signals as Java's on the 48 recorded requests, its realizer the same
  keyframe extents as Greta's own, given the same draws.
- Acceptance (5 passes of the 16 FML, both cores on the same requests, `scripts/check_stage1.py`): 80 requests, 0
  problems: same audio bytes, `end - start` in the agreed range, `start` 1 to 3 ms after the audio, `10-rire` without audio.
- With the core running, the 16 reference and 6 config tests of the Java core pass: it disturbs nothing.
- **Decided 2026-12-22 (maintainer)**: 07 has a second range, for its short variant, which both cores draw in about 9 %
  of the requests (`contracts/behavior-realizer-timing.md`, "The short variant of 07"). With the 60 passes of 07 added:
  140 requests, 0 problems.
- Refused in stage 1, with a log line: gazes with a target, coarticulated and rest gestures, gestures timed by start/end,
  the FML listed in `contracts/fml-to-intentions.md`, cancel, `replace` and `append`. None occurs in `tests/fml/`.
- **Not verified**: the core next to a running Greta on Windows and Linux (its unit tests pass there); a real synthesizer
  (replay only; it will need its own thread).

**Rust core, stage 2 (body), accepted 2026-12-22 on macOS only** (on `rust-port`):
contracts reviewed on 2026-12-22; plan `plans/2026-12-22-rust-core-stage-2.md`, approved the same day.
Task 1 done: Java's body keyframes and frames recorded for 269 requests
(`rust/crates/greta-core/tests/fixtures/body/`), equal to the goldens where both made the same choices.
Task 2 done: vectors and quaternions (`src/math.rs`).
Task 3 done: joints and their BAP channels, skeleton, hand shapes, intervals (`src/body/`), equal to what Java reads.
Task 4 done: head and torso keyframes (`src/spine.rs`), equal to Java's for the recorded requests without a gaze, for
every head and torso that Camille's lexicon can name, and for 10 more requests with overlapping heads and turned torsos.
A torso that no library has is left out with a log line, where Java's realizer stops for good.
Task 5 done: gaze and gesture keyframes (`src/realizer.rs`, `src/gesture.rs`): every head, torso and hand keyframe of all
the recorded requests that Java answered is Java's, 13 more requests with squeezed gestures and unusual gazes included.
Task 6 done: the arm's inverse kinematics (`src/body/ik.rs`), with Java's number of loops and rotations for 80 targets, and
the rotations of head, torso and hands (`src/body/pose.rs`), whose values are compared with the frames of task 7.
Task 7 done: the BAP frames of a request (`src/body/frames.rs`): Java's numbers, channels and values for all the recorded
requests it is compared on, computed in less than 1 ms each.
Task 8 done: `greta-core` sends each frame when it is due on `greta.shadow.BAP`, in Java's message; requests that overlap
and the gaze that looks at the neck behave as in Java. Next to a running Greta, 01 gave 110 frames on both sides.
Task 9 done: acceptance next to Java (5 passes of the 16 FML, `scripts/check_stage2.py`): 80 requests, 0 problems, all
203,904 values compared equal to Java's. From Java's start, some draw of the planner gives exactly Java's frames for all
80 requests (`tests/live_draws.rs`). Stage 1's acceptance and the reference layer (52 tests) pass in the same session.
- **Decided 2026-12-22 (maintainer)**: the rule "same number of frames" became "one apart at most, counted"
  (18 requests of the run): Java alone varies by one frame from pass to pass
  (`contracts/animation-keyframe-performer.md`, known bug 1).
- Refused in stage 2, with an error or a log line: the branches of open question 4 of that contract. None occurs in
  `tests/fml/`.
- **Not verified**: the core next to a running Greta on Windows and Linux (its tests pass there in CI); a real
  synthesizer; reconnection to the broker, which the core does not have.

**Rust core, stage 3 (face and lips: FAP frames): contracts reviewed on 2026-12-22**, the proposed answers accepted
(`contracts/behavior-realizer-face.md`, `face-keyframe-performer.md`, `lip-model.md`, `lip-blender.md`). Plan
`plans/2026-12-22-rust-core-stage-3.md`, 9 tasks, approved the same day.
Task 1 done: what Java computes for the face and the lips (`rust/crates/greta-core/tests/fixtures/face/`): the 45 recorded
requests with audio, every face and gaze name of the lexicon, every pair of phonemes, 8 requests through the whole chain.
It explains 1,621 of the 1,630 golden frames; the 9 others hold the face of the FML before. A gaze alone, if its name has
an entry, ends up to 40 ms earlier in Java than in stage 1's timing: task 5 makes it exact.
Task 2 done: the phonemes of a sentence (`src/speech.rs`), equal to Java's for the 16 sentences of the test FML.
Task 3 done: the action units, the face library and the FAPs of each unit (`src/face/units.rs`), equal to Java's for
all 192 expressions and 384 units.
Task 4 done: the timeline of action units (`src/face/timeline.rs`), equal to Java's in 2,800 readings of 40 random
scripts, and for the face frames of 199 requests.
Task 5 done: the keyframes of the face and the eyes (`src/face/keys.rs`), equal to Java's for the recorded requests,
the 128 names of the lexicon and 11 made-up requests; names that the face library lacks are logged, one line a request.
Task 6 done: the lip frames (`src/face/lips.rs`, `src/face/coarticulation.rs`), equal to Java's: none of the 230,414 values
of the recorded sentences, of every pair of phonemes and of the default tension is off. The longest sentence, 285 frames,
takes 0.09 ms.
Task 7 done: the face frame by frame (`src/face/mod.rs`): the 764 frames of 8 requests in a row equal Java's, all
15,380 values and every request id; between requests the last frame is held, late frames leave in order, and after more
than a second the stream goes on at the clock.
Task 8 done: greta-core sends the face frames on the shadow topic, the message as Java's FAP Sender writes it; next to a
running Greta (macOS, replayed TTS) 01 gives 121 frames without a gap where Java gives 109. A sentence with a phoneme
that has no lip targets is refused as a whole.
Task 9 done: acceptance next to Java (5 passes of the 16 FML, `scripts/capture_stage3.py`, `check_stage3.py`): 80
requests, 0 problems; 13,350 Rust face frames without a gap. From Java's start, some draw of the planner explains every
face frame of Java from the 4th of a request on: 11,119 frames, 261,321 values, all equal (`tests/live_faces.rs`). The
checks of stages 1 and 2 on the same capture and the reference layer (59 tests) pass. Stage 3 is complete.
- One allowance was added to rule 3 and is counted: Java's performer left out the last key of a face in 5 of 75 requests
  (`contracts/lip-blender.md`, "Rust core, stage 3: result").
- **Not verified**: the core next to a running Greta on Windows and Linux (its tests pass there in CI); a real
  synthesizer; overlapping requests next to a running Greta; phonemes c, h and q, which the core refuses.

**Rust core, stage 4 (cancel, callbacks, `replace`, `append`): contracts reviewed on 2026-12-22**, the proposed answers
accepted: `contracts/cancel-and-composition.md`, with `behavior-realizer-callbacks.md` brought up to date. Observed on
a running Greta, 29 scenarios (`data/stage4-java-2026-12-22.tsv`). A cancel ends every request, not only its own; the
lips go on to the end of the sentence, the arms jump, a turned head stays turned; HALT over nothing loses the request;
a cancel that comes before its request is read is lost. The port keeps Java's feedback and fixes what the character
shows. Plan `plans/2026-12-22-rust-core-stage-4.md`, 8 tasks, approved the same day.
Tasks 1 to 7 done: what Java computes for the modes and the cancel (added to `rust/crates/greta-core/tests/fixtures/`);
the start time and the feedback of each mode; the rest pose of a cancel; the body's fade, HALT and OVERLAP
(`src/body/compose.rs`); face and lips stop with their request; cancels and modes on the bus, where the core lost none
of 350 cancels sent right after their request; the Python client takes `dead` as an end.
Task 8 done: acceptance next to Java (28 scenarios, 3 passes, `scripts/capture_stage4.py`, `check_stage4.py`): 84
scenarios played, 0 problems. The feedback is Java's but for the messages that Java loses; a cancel gets its rest pose
after 11.8 ms at most (Java 26.0). For some draw of the planner Java's rule gives every body frame compared of both
cores, 734,387 values, all equal (`tests/live_compositions.rs`). The reference layer (59 tests) passes. The checks of
stages 1 to 3 ran on two captures; each check passes on one at least, and the two failures come from the checks, not
from the core (contract, "Rust core, stage 4: result"). Stage 4 is complete, and with it the Rust core (steps 6 and 7).
- **Open**: `check_stage2.py` refuses a laugh now and then, as its first of 2 frames is late by where the laugh falls in
  a frame; the rule is the maintainer's to change.
- Found on the way: in Java a cancel and another request realized at the same moment can get each other's keyframes
  (known bug 10 of the contract); the core handles one message after the other.
- **Not verified**: the core next to a running Greta on Windows and Linux (its tests pass there in CI); a real
  synthesizer; what a cancel looks like in a viewer.

**Step 8 (the headless path without Java): contracts reviewed on 2026-12-22**, every proposal accepted:
`contracts/stomp-broker.md` and `contracts/headless-core-switch.md`. The task plan,
`plans/2026-12-22-rust-core-step-8.md` (9 tasks), approved the same day. Found while writing the contracts:
- The Rust core, next to a running Greta, passes the 16 reference tests themselves (`tests/test_reference.py` on its
  shadow topics, macOS).
- What is left of Java on that path: the broker and the voice. The core speaks recorded sentences only.
- ActiveMQ's behaviour is recorded (`data/broker-activemq-2026-12-22.tsv`); the clients need a small part of it.
- Of the 287 FML documents of `bin/Examples` and `tests/fml`, the core refuses 51: 45 with pitch accents, which Java
  plays and step 8 adds, and 6 with a `<!DOCTYPE>`, which Java does not play either.

Tasks 1 to 9 done on 2026-12-22. **`greta-core` alone replaces the Java Greta on the headless path** (`BUILD.md`, "Greta
without Java"): a small STOMP broker inside it, planning beside the frames, speech through Greta's Python worker or from
recordings, `dead` at once for what cannot be played, `--shadow` for the comparison with Java. Acceptance
(`contracts/headless-core-switch.md`, "Result"):
- The 16 reference tests pass without any Java, goldens and tolerances unchanged: on this Mac, and in CI on Windows,
  Linux and macOS. They pass too with the speech from the Python worker.
- The 185 different documents of the repository, played to both cores: for 184 the same feedback and audio, and the port
  gives every body and face value of Java that was compared; the other one makes Java throw (known bug 5 of
  `contracts/cancel-and-composition.md`).
- That comparison found one gap, closed the same day: gestures less than 0.5 s apart, which 9 documents have, were
  refused until then (`contracts/behavior-realizer-body.md`).
- With a voice that takes 3 s per sentence, no frame is missing, and a cancel is answered within 2 ms.
- The Java Greta is unchanged and passes its 85 tests; the checks of stages 1 to 4 were run again and hold.
- **Not verified**: Azure itself through the core (no key here); the comparison with Java on Windows and Linux;
  programs outside this repository that read Greta's topics.
- **Still on Java**: `minimal-headless`, `minimal-visual`, `minimal-visual-activemq` (Unity) and MODIFF_VQ (Q6).

**Step 9 (the MODIFF_VQ configuration without Java): contracts reviewed on 2026-12-23**, every proposal accepted:
`contracts/modiff-vq-config.md` and the eight that it names. The task plan, `plans/2026-12-23-rust-core-step-9.md` (10
tasks), approved the same day. What Greta did there with windows is an option of `greta-core` each, off by default
(`BUILD.md`, "The configuration MODIFF_VQ without Java"): the listening face of the model, the pictures of OpenFace
passed on, the nods and the "oui" of the turn manager, the counsellor's answers, DeepGram, the microsaccades.
Tasks 1 to 10 done on 2026-12-23, but for what needs a model, a key or a microphone. Acceptance
(`contracts/modiff-vq-config.md`, "Result"):
- With every option off nothing has changed: the 16 reference tests, and the checks of the stages beside Java. Two
  remarks of those checks are explained there; neither is a fault of the core.
- With every option on and programs that stand for the real ones, a minute holds: no frame of face or body missing or
  doubled, 35 words of the turn manager answered, the sentences in order, 1 % more memory after a minute than after
  10 s.
- CI on Linux found two faults that this Mac never showed, both fixed: a command right after the start could be lost
  (since step 8), and a script that was started again could be ended by the one before it.
- The faces, the nods and the movements of the eyes are Java's, recorded from its own classes (`tests/fixtures/ways/`).
- **Left for the maintainer**: `step-9-by-hand.md`, the real programs one by one. Until then these are **unverified**:
  the exchange with OpenFace, with the MODIFF_VQ model (it needs PyTorch, which was not downloaded), with Sam VAP, with
  the counsellor's language model, with DeepGram's service and with `mic_server.py`.
- **Open**: `DeepGram.py` repeats what was said before a pause, once more in each round (`contracts/deepgram.md`, bug
  9), in Java too; a fault of the script, which step 9 does not change.
- **Still on Java**: `minimal-headless`, `minimal-visual`, `minimal-visual-activemq`. The voice of the agent of this
  configuration, and her picture: steps 4 and 5, below.

**Step 4 (CereProc), done 2026-12-23**, but for the real engine; contract `contracts/cereproc.md`. `greta-core` loads
the same library as Java and calls the same functions. There is that library for Windows only, so all of this was
checked on a pretend engine, a library of our own with the same functions:
- What Java's own module makes of 27 French speeches, and of 11 with each of four other voices, is what the core makes
  of them, wherever Java speaks them: SSML, times of the markers, phonemes, audio.
- The program speaks at the rate of the voice, records what it says, and says it again without the library.
- CI on Windows and Linux passes, and the 16 reference tests on the three systems. The Rust tests for macOS found no
  free machine at GitHub that day; they pass on the maintainer's Mac.
- **Left for the maintainer**: `step-4-by-hand.md`, on Windows (**unverified**), before the licences end on
  2027-01-10.

**Step 5 (the agent in Godot), done 2026-12-23**, on macOS; `contracts/godot-renderer.md` and `ogre-player.md`, task plan
`plans/2026-12-23-godot-renderer.md` (10 tasks). A new program, `greta-avatar`, converts the nine characters with 144
bones from the files of the Ogre player, turns FAP and BAP into bones, and tells a window in Godot 4.8 (`renderer/godot`)
over TCP; `greta-core` is not touched. How to start it: `BUILD.md`, "The agent in a window".
Acceptance (`godot-renderer.md`, "Result", with the commands):
- The bones are Java's within 1e-5. All 16 FML arrive whole and in order, and Godot holds what it is told in every
  picture; the same with Java's headless Greta in place of the core.
- Lips and voice at most 11 ms apart. Ten minutes of sentences without growth. They found a fault in the window's clock,
  now repaired.
- The 16 reference tests pass with a window connected. CI builds and tests `greta-avatar` on the three systems, and runs
  the client in Godot on Linux.
- The eyes, which Java turns by up to 70°, turn by 45° at most (the maintainer's decision, 2026-12-23).
- **Left for the maintainer**: `step-5-by-hand.md`: how she looks, Windows, Linux with a screen (**unverified**).
- **Open**: where the characters come from. Until that is known none is committed in the new form. Franck and the five
  old characters are not converted.
