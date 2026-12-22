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
Whether RealTimePipeVQ.py runs on a Mac is **unverified**; its model files are in the repository.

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
