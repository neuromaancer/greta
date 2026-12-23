# Contract: the MODIFF_VQ configuration without Java

Status: reviewed (2026-12-23, by the maintainer; every proposal accepted)
Replaces: `bin/Configurations/Greta/Advanced/20260731- Greta - Expé Joel_MODIFF_VQ.xml`, the fifth supported
configuration, started in `Modular.jar`. Plan: step 9 (Q6). This contract holds what concerns the whole
configuration; each module has its own, listed below.

## Role

A conversation. The user speaks and is filmed; the agent answers, and shows that it listens:

| Way | From | To |
|---|---|---|
| **Answers** | microphone → DeepGram (Python, cloud) → text → counsellor (Python, a language model) → sentences | Planner → Realizer → speech, face, body |
| **Listening face** | camera → OpenFace → its reader in Greta → MODIFF_VQ model (Python) → action units | Face Blender → Lip Blender → face |
| **Turn taking** | microphone and OpenFace → Sam VAP (Python) → `shortNod`, `continuerBC`, `turnShift`, … | example files → Planner; or the agent is silenced |

The middle of all three, Planner to frames, is what `greta-core` does since step 8. Step 9 adds the ways in.

## The modules

| Module of the configuration | Step 9 | Contract |
|---|---|---|
| Behavior Planner, Behavior Realizer, the performers, Lip Model, Lip Blender, MPEG4 Animatable | already in the core | stages 1 to 4 |
| (the way in of the turn manager and the counsellor) | **port** | `fml-with-bml.md` |
| MODIFF_VQ, Simple AU Performer (second one) | **port** | `modiff-vq.md` |
| Face Blender | **port** | `face-blender.md` |
| OpenFace2 Output Stream Reader | **port** what this configuration uses: read, pass on | `openface-reader.md` |
| TurnManagementModel | **port** | `turn-management-model.md` |
| DeepGram, Microphone, Feedbacks (for DeepGram only) | **port** | `deepgram.md` |
| MI Counselor RL | **port**, without MeaningMiner (off by default) | `mi-counselor.md` |
| Microsaccade; Body Head Noise | port the first, last of all; not the second | `idle-movements.md` |
| CereProc | step 4; until then the speech of step 8: Azure's worker or recordings | – |
| Ogre Player, Environment | not ported: step 5 (Godot) shows the agent | – |
| BML File Reader | not ported: `greta_client` sends files | – |
| NVBG_MM_Controller, Rest_Pose_Setter | not ported: windows with switches that are off at the start (`core/Utilx/src/greta/core/utilx/gui/NVBG_MM_Controller.java:33-52`) | – |
| ActiveMQ Broker (61616) | not ported: nothing in this configuration is connected to it; the core has its STOMP broker | – |
| Ini Manager, Character Manager, Logs, Log Frame, TTS | options and output of the core, as in step 8 | `headless-core-switch.md` |

The Python programs stay as they are: DeepGram.py, MICounselorIncrementalDA.py, RealTimePipeVQ.py,
RealTimeGreta.py, mic_server.py.

**Until step 5 nobody shows the agent of this configuration without Java.** The frames and the sound are on the STOMP
topics, as for the other clients.

## Everything is off when it starts

In Java each way in waits for a click: "Enable" (DeepGram, counsellor, MODIFF_VQ), "Perform" (MODIFF_VQ, OpenFace),
one box per action unit, "SamVap", "enable" (Microsaccade). Only the turn manager and the microphone start their
Python program at once. The written order of the clicks for MODIFF_VQ is in
`bin/Common/Data/MODIFFVQ/Modiff_vq_interface_runing_steps.txt`.

## The ports

| Port | Listens | Connects | Contract |
|---|---|---|---|
| 4000 | Greta | counsellor | `mi-counselor.md` |
| 4040 | Greta | DeepGram.py | `deepgram.md` |
| 5000 (ZeroMQ) | OpenFace | Greta | `openface-reader.md` |
| 5561 | Greta | RealTimePipeVQ.py | `modiff-vq.md` |
| 5960, 5961 | Greta | RealTimeGreta.py | `turn-management-model.md` |
| 5963 | RealTimePipeVQ.py **and** RealTimeGreta.py | Greta | `openface-reader.md` |
| 9000 | mic_server.py | DeepGram.py (Sam VAP opens the microphone itself, `RealTimeGreta.py:531-583`) | `deepgram.md` |
| 50202, 5555, 5556 | counsellor | RealTimePipeVQ.py (50202) | not Greta's |

**Two programs want port 5963, and Greta connects once.** Only one of them can listen there, so MODIFF_VQ and Sam VAP
cannot both get the camera's features as they are started today. Both programs take another port as an argument
(`RealTimePipeVQ.py:598`, `--greta_in_port`; `RealTimeGreta.py:1537`, `--openface_port`), but Java has nothing to
connect to a second one (`OpenFaceOutputStreamReader.java:985-988`).

On macOS, port 5000 is taken by the system's AirPlay receiver (seen on this Mac with `lsof`). OpenFace on another
machine or port has to be possible.

## The character

LENA (`bin/Common/Data/characters/Lena.ini`), voice Suzanne, `fr-FR`. Against `Camille_deterministic.ini` of step 8:
another skeleton for the inverse kinematics (`camille_skeleton.xml`), `ASPECT = lena`, no `REST_POSE` and no
deterministic baseline.

**The core's values are Java's with LENA too** (2026-12-23). Greta with a copy of `minimal-headless-activemq` whose
`CAMILLE` names `Lena.ini`, beside it `greta-core --shadow --character Common/Data/characters/Lena.ini`, the 16
documents of `tests/fml` once: the same feedback and the same bytes of audio, `end - start` at most 27 ms apart, and for
some draw all of Java's body frames (49,512 values) and face frames from the 4th on (47,407 values), none 1 off. Per
document in `../data/step9-lena-2026-12-23.tsv`. The check tells the characters apart: with Camille's data no draw gives
Java's body frames of 5 of the 16. Not covered by this pass: the gesture of 04. LENA has the default baseline, which
leaves items out by chance (`OAC` 0.4 to 0.95), and it was left out in Java; in 02, 08, 09 and 10 there is none to
compare with Camille either.

The language is not LENA's: `CharacterManager.language` is `EN` until someone picks another one in the Ini Manager's
window (`core/Util/src/greta/core/util/CharacterManager.java:138`, `LanguageIniLoader.java:58`). DeepGram, the
counsellor and the turn manager all read it.

## What was run (2026-12-22, macOS)

Programs that load Greta's own classes, and the Rust core:

| What | Result |
|---|---|
| MODIFF_VQ's window, a real TCP client, the second Simple AU Performer, Face Blender | runs here; values in `modiff-vq.md` and `face-blender.md` |
| OpenFace's frame reader and its relay to a TCP server | runs here; the line in `openface-reader.md` |
| Planner, Realizer and body performer fed as the turn manager does | runs here; `fml-with-bml.md` |
| Microsaccade with the Realizer | runs here; `idle-movements.md` |
| A counsellor's answer of three sentences and its end mark, as FML, on `greta-core` with LENA and a made-up voice | in order, without a gap; `start` and `end` only for the end mark, as Java |

Not possible on this machine: RealTimeGreta.py (its model is not in the repository), DeepGram.py and the online
counsellor (keys), Java's TurnManagementModel, DeepGram and counsellor as they are (`cmd.exe`, `.bat`, `\` in paths).
Whether RealTimePipeVQ.py runs on a Mac is **unverified**; its model files are in the repository. All of these:
`../step-9-by-hand.md`.

## What the port changes for the user (proposed)

- **One program**, `greta-core`. Each way in is off unless an option asks for it, and says on the output when its peer
  connects and leaves. The options replace the boxes; their names are settled in the task plan:

  | Asked for | Values, by default Java's |
  |---|---|
  | MODIFF_VQ | port 5561; all action units (Java: none, one box each) |
  | OpenFace | `localhost:5000`; where to pass the features on: any number of `host:port` |
  | turn manager | ports 5960 and 5961 |
  | DeepGram | port 4040; listening again by itself after each answer, or not |
  | counsellor | port 4000; theme, type, condition, system prompt |
  | language | `EN` or `FR`; proposed: that of the character's voice, so `FR` with LENA (Java: `EN` until chosen) |
  | microsaccades | off |

- **Who starts the Python programs.** The core starts the two whose output it has to read, DeepGram.py and the
  counsellor, with a command from an environment variable each, as `GRETA_TTS_WORKER` does for the speech (in the plan,
  2026-12-23: with the Python that the variable names). The three others connect by themselves, so the user starts them.
  No conda and no `.bat` in the core.
- **Buttons.** Start, stop and send of the counsellor, and listen of DeepGram, need something else than a window:
  a STOMP topic for text commands, `greta.input.conversation` (proposed), so that a client or a script can do it.
- **Reconnection**: a peer that leaves can come back. In Java most cannot.

## Order of work (proposed)

| | Part | Why there |
|---|---|---|
| a | The way in with BML (`fml-with-bml.md`) | the nods need it; checked against Java's Planner |
| b | OpenFace relay, MODIFF_VQ, Face Blender | independent of a; the namesake of the configuration |
| c | Turn manager | needs a |
| d | Counsellor, DeepGram and microphone | the largest; needs nothing of b and c |
| e | Microsaccades | small, off by default |

## How it is checked (proposed)

**No golden covers any of this**: `tests/golden` was recorded with `minimal-headless-activemq`. The 16 reference tests
must stay green, and say nothing about step 9.

1. **Fixtures from Java**, recorded by a script as in stages 2 to 4, from the programs above: AU lines → face values;
   two face streams → blended frames; OpenFace lines → relayed lines; the turn manager's files → body values. Within
   ±1 unit; the relayed lines the same numbers (Java writes some with other last digits).
2. **Fake peers** in the tests for every socket and for the two Python programs: they connect late, leave, come back,
   send broken lines.
3. **The real Python programs**, where they can run: RealTimePipeVQ.py if it runs here. The others need keys, a model
   and a microphone, so the maintainer's machine: a list of steps to go through, with what to see at each.
4. LENA against Java: the 16 documents of `tests/fml` on both, as in step 8. Done, see "The character".

## Result (2026-12-23)

macOS 27.3 arm64, `greta-core` release build. With all options off nothing has changed; with all on, a minute of it
holds with programs that stand for the real ones. **The real ones are still to be tried**, on a machine that has the
keys, the models and a microphone: `../step-9-by-hand.md` says how, one by one.

| Rule | Command | Result |
|---|---|---|
| The 16 reference tests on `greta-core` alone | `GRETA_REQUIRED=1 uv run pytest tests/test_reference.py` | macOS here: 16 passed in 106.81 s (`11cb3310`). CI, job `reference`: Windows 16 passed in 105.30 s, Linux in 106.84 s, macOS in 213.93 s (that runner starts Python slowly, as in step 8) |
| Java itself | Greta alone, `GRETA_REQUIRED=1 uv run pytest tests/` | 85 passed in 118.47 s, the 6 of `test_configs.py` and the 16 reference tests among them. No Java source, `Modular.xml`, configuration or script changed in step 9 |
| Both side by side, 5 passes of the 16 FML | `capture_stage3.py`, `check_stage1.py`, `check_stage3.py` | 80 requests, 0 problems; 13,347 face frames of the core, 0 problems |
| | `tests/live_draws.rs`, `tests/live_faces.rs` | Java's body for all 80 requests, 285,968 values, and its face, 247,549 values: all equal |
| | `check_stage2.py` | 204,812 values equal; **1 problem**, a laugh whose 2 frames arrive 16.9 ms apart from their beat, Java's 0.6: the open question of `cancel-and-composition.md` (Java's reach 17.1 ms too) |
| Both side by side, 3 passes of the 28 scenarios | `capture_stage4.py`, `check_stage4.py` | 84 played, 0 problems |
| | `tests/live_compositions.rs` | the core 382,652 values, Java 348,253, all equal; 1 of Java's 69 cancels does not fit (below) |
| Everything at once, a minute | `cargo test --release -p greta-core --test program everything -- --ignored` | passed, 7 times: 1,500 face and 1,455 to 1,458 body frames, at most 6.9 ms late; 35 words answered, 1,501 pictures passed on, 24 sentences; about 14 MB of memory, at most 1.1 % more after a minute than after 10 s |

Everything at once is: LENA, every option, 25 pictures of OpenFace and 25 lines of a model a second, a word of the turn
manager every 1.7 s, a question as soon as she listens, and three sentences of the counsellor for each. The test asks
that no frame of face or body is missing or doubled, that the questions are asked and the sentences spoken in order,
without an overlap, that every word gets its `start` or `dead`, in order, and that nothing unknown is said on the error
output. A nod is `dead` when an answer comes in the same millisecond.

- **The cancel of Java that did not fit**: pass 3 of "cancel 2 to 16 ms after the request". The check looks for its
  start up to 15 ms before Java told it. Java took longer that time: looking 22 ms back, its frames are equal too. The
  check stays as it was.
- A keyframe that Java's performer left out at the end of a face: 6 of 75 requests (`lip-blender.md` counts them; 5 in
  stage 3). Java's race of known bug 10 came once, as before.
- **Found on the way, by CI on Linux; this Mac never showed them**: a command sent right after `greta-core ready` could
  be lost (`stomp-broker.md`, "Found later"), and a script that was started again could be ended by the late goodbye of
  the one before it (`mi-counselor.md`). Both fixed.
- The body frame that a request loses when it starts half-way between two frames is Java's too (known bug 1 of
  `animation-keyframe-performer.md`); the test allows for it.

## Questions for the maintainer

Answered on 2026-12-23: yes to all six, as proposed.

1. **One program with an option per way in, all off by default?** Proposed: yes. The alternative, one program per
   module on the bus, needs messages that do not exist today and more to start.
2. **Order a to e**, and Body Head Noise not ported? Proposed: yes.
3. **The core starts DeepGram.py and the counsellor from environment variables; the three others are started by hand?**
   Proposed: yes.
4. **The bugs that the port fixes**, because kept they would harm a conversation. Proposed, all of them:
   - a sentence of the turn manager and of the counsellor is synthesised twice (`fml-with-bml.md`);
   - the sentences of an answer can come in the wrong order or be lost (`mi-counselor.md`);
   - with microsaccades on, appended sentences come later the longer the agent has waited (`idle-movements.md`);
   - each MODIFF_VQ frame stays registered as a request that never ends, and one bad line ends the reading for good
     (`modiff-vq.md`);
   - MODIFF_VQ and Sam VAP cannot both have the camera's features (`openface-reader.md`).

   Each contract lists the smaller ones too, with what the port does: a peer that leaves can come back, error messages
   of a script are not spoken. What is visible in the frames is kept, as before.
5. **The check without goldens**, points 1 to 4 above? Proposed: yes. Point 3 needs the maintainer's machine for
   DeepGram, the counsellor and Sam VAP.
6. **A topic for start, stop, send and listen**, instead of the buttons? Proposed: yes.
