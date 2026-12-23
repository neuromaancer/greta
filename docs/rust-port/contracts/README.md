# Module contracts

One file per Greta module, written before the module is changed or ported: `<module>.md` (kebab-case of the
Modular module name, e.g. `activemq-fap-sender.md`). How to write one, and the template: the `module-contract`
skill (`.claude/skills/module-contract/SKILL.md`). Order of the modules: `../plan.md`.

## Contracts

Step 1 (bus), reviewed by the maintainer on 2026-12-20. Capture C1 is described in the broker contract.

| Module | Contract |
|---|---|
| ActiveMQ Embedded Broker | [activemq-embedded-broker.md](activemq-embedded-broker.md) (also the STOMP wire conventions) |
| ActiveMQ Cancelable FML Receiver | [activemq-cancelable-fml-receiver.md](activemq-cancelable-fml-receiver.md) |
| ActiveMQ FAP Sender | [activemq-fap-sender.md](activemq-fap-sender.md) |
| ActiveMQ BAP Sender | [activemq-bap-sender.md](activemq-bap-sender.md) |
| ActiveMQ Audio Sender | [activemq-audio-sender.md](activemq-audio-sender.md) |
| ActiveMQ BML Callbacks Sender | [activemq-bml-callbacks-sender.md](activemq-bml-callbacks-sender.md) |

Step 2 (launcher), reviewed by the maintainer on 2026-12-20:

| What | Contract |
|---|---|
| `run.sh`, `run.bat`, `tests/wait_greta.py` | [run-scripts.md](run-scripts.md) (also what `greta-launcher` keeps, adds, drops) |

Step 3 (TTS), reviewed 2026-12-20 (choice delegated by the maintainer):

| Module | Contract |
|---|---|
| AzureTTS Python worker (`azuretts_server.py`) | [azuretts-worker.md](azuretts-worker.md) (also what the Rust worker keeps, adds, drops) |
| AzureTTS (Java module, worker side) | [azuretts.md](azuretts.md) (also the proposed `GRETA_TTS_WORKER` change) |

Step 4 (CereProc) — written on 2026-12-23, the maintainer's review is open:

| Module | Contract |
|---|---|
| CereProc | [cereproc.md](cereproc.md) (also who speaks, the pretend engine, and the result) |

Fix outside the step order (2026-12-20, approved by the maintainer):

| Module | Contract |
|---|---|
| Behavior Realizer, callbacks (`CallbackSender`) | [behavior-realizer-callbacks.md](behavior-realizer-callbacks.md) (also the approved change) |

Rust core (steps 6-7 merged), stage 1 — reviewed 2026-12-20:

| Part | Contract |
|---|---|
| FML → intentions | [fml-to-intentions.md](fml-to-intentions.md) |
| Behavior Planner | [behavior-planner.md](behavior-planner.md) |
| Behavior Realizer, timing and audio | [behavior-realizer-timing.md](behavior-realizer-timing.md) (also the stage-1 acceptance) |

Rust core, stage 2 (body: BAP frames) — reviewed by the maintainer on 2026-12-22:

| Part | Contract |
|---|---|
| Behavior Realizer, body keyframes | [behavior-realizer-body.md](behavior-realizer-body.md) |
| Animation Keyframe Performer | [animation-keyframe-performer.md](animation-keyframe-performer.md) (also the evidence, what the BAP check cannot see, Q13: AnimationDynamics, and the stage-2 result) |
| MPEG4 Animatable (BAP side), the way of a frame | [mpeg4-animatable-bap.md](mpeg4-animatable-bap.md) |

Rust core, stage 3 (face and lips: FAP frames) — reviewed by the maintainer on 2026-12-22:

| Part | Contract |
|---|---|
| Behavior Realizer, face, eyes and phonemes | [behavior-realizer-face.md](behavior-realizer-face.md) |
| Face Keyframe Performer, Simple AU Performer | [face-keyframe-performer.md](face-keyframe-performer.md) |
| Lip Model | [lip-model.md](lip-model.md) |
| Lip Blender, the way of a face frame | [lip-blender.md](lip-blender.md) (also the evidence, what the FAP check cannot see, and the acceptance) |

Rust core, stage 4 (cancel, callbacks, `replace`, `append`) — reviewed by the maintainer on 2026-12-22:

| Part | Contract |
|---|---|
| What a cancel and the modes do, in every part of the core | [cancel-and-composition.md](cancel-and-composition.md) (also the evidence, what the port does with Java's bugs, the acceptance and the stage-4 result) |
| The `stopped` and `dead` feedback | [behavior-realizer-callbacks.md](behavior-realizer-callbacks.md) (brought up to date) |

Step 8 (the headless path without Java) — reviewed on 2026-12-22:

| Part | Contract |
|---|---|
| The STOMP broker that replaces ActiveMQ | [stomp-broker.md](stomp-broker.md) (also what ActiveMQ does, question by question, and who uses it) |
| `greta-core` as the whole program: start, real speech, refused FML, CI, the way back | [headless-core-switch.md](headless-core-switch.md) (also the acceptance of step 8) |

Step 9 (the MODIFF_VQ configuration without Java) — reviewed by the maintainer on 2026-12-23:

| Part | Contract |
|---|---|
| The whole: modules, ports, options, order, how it is checked, the decisions | [modiff-vq-config.md](modiff-vq-config.md) |
| FML whose BML counts too: the way in of the turn manager and the counsellor | [fml-with-bml.md](fml-with-bml.md) |
| MODIFF_VQ | [modiff-vq.md](modiff-vq.md) |
| Face Blender | [face-blender.md](face-blender.md) |
| OpenFace2 Output Stream Reader, what is used of it | [openface-reader.md](openface-reader.md) |
| TurnManagementModel (Sam VAP) | [turn-management-model.md](turn-management-model.md) |
| DeepGram and Microphone | [deepgram.md](deepgram.md) |
| MI Counselor RL | [mi-counselor.md](mi-counselor.md) |
| Microsaccade; Body Head Noise (not ported, proposed) | [idle-movements.md](idle-movements.md) |

Step 5 (the agent's picture, in Godot) — reviewed 2026-12-23:

| Part | Contract |
|---|---|
| The new renderer: parts, connection, checks, the decisions G1 to G8 | [godot-renderer.md](godot-renderer.md) |
| Ogre Player: the characters, FAP and BAP → bones | [ogre-player.md](ogre-player.md) |
