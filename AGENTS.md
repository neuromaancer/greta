# GMIT in Greta — Project Instructions

## Repository language

This is a public project. Write all repository contributions in English,
including project instructions, agent definitions, documentation, code comments,
configuration descriptions, examples, and commit messages. Translate user
feedback into English when documenting it, and label translated quotations.
Communicate with the user in their requested language; this does not change the
English-only repository policy.

## Goal and current scope

Create one facilitator and two patients in a shared Greta scene, driven by the
existing GMIT automatic simulation. Preserve basic speech, lip synchronization,
blinking, and verified gaze, head movement, and gestures. Do not enable VAP,
MODIFF, OpenFace, ASR, cameras, or advanced expression prediction in the initial
phase.

The active dialogue condition is Pure LLM only, as requested on 2026-11-09:
the LLM chooses facilitator dialogue acts and generates the corresponding
utterances after the existing fixed opening. Preserve and disclose that opening
exception; do not describe it as LLM-generated. Use `integrations.gmit.run_pure`
for new conversations and Pure bundles for behavior checks. Preserve the historical RL implementation and
private weights, but do not run RL or recommend it as the current workflow.
Offline transcript import and replay remain available. Keep new integration
logic in this Greta checkout; the private GMIT source remains read-only.
The user explicitly authorized migrating the Pure generation core into Greta
on 2026-11-09. Keep the migrated code under `integrations/gmit/pure/`, retain
its MIT notice and source provenance, and preserve dialogue scheduling,
act selection, generation, personas, stage estimation, and model configuration.
The current migration removes the external GMIT source dependency; private
local assets, if required, must be documented separately from public code.

Workspace roles:

- `greta`: development source in the personal fork; task branch
  `feat/gmit-multiparty`.
- `greta_2.1` (also called `greta2.1` by the user): the complete runtime package.
  Preserve its additional checkpoints, characters, voices, DLLs, JARs, and other
  resources.
- GMIT: the separate private dependency repository at
  `/home/abulimiti/workspace/gmit` in WSL.

The lead agent owns interfaces, directory boundaries, integration, deployment,
and final acceptance. Complete reversible work and necessary verification within
the user's current authorization. Ask only when essential information is
inaccessible, a consequential semantic choice remains unresolved, or the next
action exceeds authorization. Explain the specific reason. Do not stop at a plan.

## Workspace and version control

First read the applicable `AGENTS.md` files in each directory and inspect actual
absolute paths, Git roots, HEADs, branches, uncommitted changes, OS/shell, and
launch commands. Do not infer versions from directory names. Preserve existing
changes; never use `reset --hard` or `clean -fdx` to tidy a runtime environment.

Develop from `greta`. Check the existing local and remote
`feat/gmit-multiparty` branches; do not recreate, reset, or overwrite them.
`origin` is the personal fork `neuromaancer/greta`; `upstream` is `isir/greta`.
When updating the development baseline, fetch current remote state, synchronize
the fork's `master` with `upstream/master`, and merge it into the feature branch
while preserving published development history. Do not substitute a stale local
master for the current upstream branch.

The feature branch also contains the original Greta 2.1 Sam VAP/MODIFF
integration. Resolve overlapping code, resources, and renames by preserving
valid behavior and checking dependencies, module registrations, and graph
connections. Do not select an entire side with ours/theirs. Synchronizing source
branches does not upgrade the complete runtime package; distinguish the source
baseline from the runtime JARs actually used for acceptance.

Supply local paths, model/checkpoint locations, endpoints, and credentials through
local configuration or the environment. Use paths appropriate to each shell.
Do not treat Windows UNC paths as Linux paths or assume WSL and Windows share
the same localhost.

## Directory responsibilities

`greta` is the canonical source for this project's configuration and code changes.
Prefer `integrations/gmit/` for the general Python adapter,
`bin/Configurations/Greta/GMIT/` for new scene configurations, and
`bin/Examples/GMIT/` for synthetic behavior examples. Follow existing conventions
where necessary, but record ownership before changing locations.

Use `greta_2.1` for execution. Deploy only explicitly listed new configurations,
examples, or designated build artifacts. Do not synchronize all of `bin`, copy
entire resource trees, or overwrite original configurations. Record each
source-to-runtime mapping on first deployment. Back up existing artifacts before
replacement and retain a recovery method. After source changes, verify the JARs
actually loaded by the runtime.

GMIT remains read-only. The authorized Pure-core migration may copy the
necessary MIT-licensed generation code and generic prompt templates into Greta,
with license, hashes, and provenance retained. This exception does not authorize
publishing real transcripts, study data, credentials, checkpoints, or private
few-shot records. Keep necessary private assets in ignored local storage and
record their role explicitly. Preserve GMIT's existing `AGENTS.md` and
research-service boundaries. Do not modify the `gmit_eval` service for this demo.
If a core observer hook is necessary, explain the smallest change and its
justification, then follow the user's authorized scope.

The lead agent normally owns runtime writes, GUI, audio, ports, and deployment.
It may explicitly hand one runtime integration session to a worker, which must
return control afterward. Multiple agents must not control the same running
instance. Routine ownership handoffs do not require additional user approval.

## Launch, deployment, and local artifacts

The three-character entry point is
`bin/Configurations/Greta/GMIT/GMIT - 3 characters - CereProc.xml`. Run
`bin/GMIT/Start-GMIT.ps1` from the complete runtime package. A normal launch opens
the scene for manual dispatch through the four numbered readers; `-Smoke` runs
the bounded synthetic F -> A -> B -> F sequence. `-GroupMI` plays the authored
13-turn red-meat-reduction group MI example, with a table, seated characters,
captions, and slower observation defaults. `-GroupMI -Preview` checks the layout
without speech. Its script is `bin/Examples/GMIT/group-mi-red-meat.xml`; stage and act
labels are author annotations. See `docs/gmit/GROUP_MI.md` for its contract and
evidence. Commands and optional
observation delays are documented in `docs/gmit/PROJECT.md`. Do not describe this
synthetic smoke test as a real GMIT simulation.

`-Replay <absolute replay.xml>` plays an imported or generated transcript in the
same seated scene without calling a model. The NetBeans `GMIT Replay Import`
profile uses `--gmit-replay [absolute replay.xml]`; omitting the path opens an XML
file chooser. Convert source CSV/JSON/JSONL with `integrations.gmit.importer`
first. Keep private bundles under ignored `integrations/gmit/local/` or
`bin/GMIT/local/`, or outside the development checkout. See `docs/gmit/REPLAY.md`.

The existing Ogre/CereProc path was verified with Windows 64-bit JDK 8. Do not
blindly inherit system `JAVA_HOME` or the JDK used to run NetBeans itself. The
launcher accepts an explicit `-JavaHome`. In NetBeans, open the development
checkout's `application/Modular` and select the `GMIT Group MI` configuration
(`--gmit-group-mi`). Configure the project's JDK, complete runtime `bin` working
directory, and Win64 DLL path separately. The XML argument remains the original
manual scene entry. See `docs/gmit/GROUP_MI.md` for settings and recovery after
force-killing the IDE parent. IDE source execution and the accepted runtime JARs come from
different builds; compilation success does not establish runtime acceptance.

`integrations/gmit/deployment.json` is the deployment allowlist. `deploy.py`
prints a plan by default and deploys only with `--apply`. Review the purpose and
source-to-runtime mapping of every allowlist change. Retain originals, SHA-256
receipts, and rollback commands for each deployment. Restore the full previous
state by rolling back this session's receipts in reverse order; do not overwrite
subsequent edits. Do not include pre-existing runtime-package changes in
development-repository commits.

Under `bin/GMIT/local/`, commit only `.gitignore`. Keep run logs, PNG/WAV captures,
compiled classes, deployment backups, and receipts local. Public documentation
should contain necessary evidence summaries and verification limits, without
private runtime data or credentials. For instruction/documentation maintenance
or Git publication alone, check syntax, links, and actual diffs; do not rerun
GUI, speech, or models solely for those changes.

The MODIFF-VQ extension was retired from the active GMIT workflow at the user's
request on 2026-11-07. Do not start its worker or include the MODIFF wrapper in
replay, preview, or acceptance commands. Use `bin/GMIT/Start-GMIT.ps1` directly;
these native Windows replays require neither WSL nor a Python model worker.
Preserve the historical implementation and local checkpoints. Its earlier
facilitator-only engineering experiment is documented in `docs/gmit/MODIFF_VQ.md`.
Only a new explicit request can reauthorize its execution. Historical safeguards
remain applicable in that event: use the existing local checkpoint bundle with strict CPU
loading; do not start the legacy camera/microphone/VAP launchers. Its gaze-selected
virtual patient AU history is an unvalidated proxy for human OpenFace input.
Keep per-patient histories separate, reject stale target responses, and limit
output to facilitator eyebrow channels while preserving lips, blink, gaze,
and seated pose. Model readiness and routing do not establish perceptual or
scientific validity. Do not add patient expression fixtures to ordinary replay.

The authorized MeaningMiner extension is opt-in for all three actors; see
`docs/gmit/MEANING_MINER.md`. Preserve genuine English image-schema and
ideational-unit intentions, token time-marker references, and original text.
Use each actor's existing Planner, lexicon, Realizer, and TTS exactly once;
the MeaningMiner route replaces that turn's direct BML-reader dispatch. Do not
combine a speech intention with a second input speech signal. Preserve all
selected semantic gestures, including both hands, rather than selecting one
sorted schema or substituting an authored gesture template. SeatedScene captures
the actual arm/finger BAP output, preserves its timing, and blends back to the
actor's calibrated rest. The authorized lower-activity setting uses each genuine
ideational unit's main image schema before Planner; retain the complete raw
extraction for audit and all selected bimanual outputs afterward. Missing or
unresolvable main anchors fall back explicitly to all extracted intentions.
For matched transcript comparisons, `ideational-grounded` may admit a
word-supported candidate from the same unit or leave the unit speech-only.
The opt-in `ideational-sparse` policy also permits speech-only units when
a generic OBJECT is anchored to a formulaic phrase. Apply the same English
context rules to every actor and keep the actor's existing expressivity profile.
Use the extractor's utterance-wide source token indexes. Keep raw candidates,
admitted anchors and realized gestures distinguishable in the evidence.
This is semantic admission, not a confidence threshold. Root/legs, gaze, lips,
blink, and optional MODIFF brows retain
their existing owners; standing-body signals must not override the seated scene.
Empty semantic output means speech without an invented gesture. Preserve legacy
parser/Planner scratch files, including after an owned child timeout. Ordinary
replay leaves the extension disabled. `-Muted` runs real synthesis and animation
without physical audio; `-Preview` only checks layout and semantic extraction.
Library availability is not visual acceptance of every gesture or a collision
solver, and English-path support does not establish other-language support.

MeaningMiner collision protection uses `bin/GMIT/HandCollision.java` to snapshot the
actual Autodesk skeleton and BAP mappers on the Ogre thread, then evaluate
immutable numeric geometry without modifying native bones during search.
Validate forward kinematics against native positions before playback. Check
opposite hand, palm, finger, and forearm proxies and sampled transitions, plus
independent torso, upper-arm, and tabletop boundaries. Derive the table from the
rendered room node; preserve captured root rotation and add external translation
exactly once. Body/table clearances must remain nonnegative, including opening
and return, independently of intentional clasp finger contact. Exclude connected
elbow pairs and only the documented proximal shoulder attachment region.
Distinguish constant scene `gesture-arm-offset` retargeting (shoulder abduction,
shoulder flexion/twisting, and elbow flexion) from per-frame correction (shoulder
abduction/flexion and elbow flexion). Keep corrective deltas within 16 degrees
and their per-frame changes within 6 degrees, including untouched sparse-seed
axes. Preserve full stock wrist/finger targets
after the 18-frame entry envelope, original raw frame numbers, and other
behavior owners. Use the configured `gesture_release_lead` for coordinated
finger release/workspace entry. The current separated rests use
`gesture_return="direct"`: a 160 ms finishing hold followed by one continuous
1.2 second nominal minimum-jerk return from the final semantic pose to the
calibrated palms-down tabletop rest. Use that rest at opening and after every
turn. Require
normal cross-hand and finger-palm air gaps at rest; keep full air gaps and the
normal per-frame projection during return. Its final zero-weight restored frame
must reach the exact base within correction rate limits and sampled-path checks,
or fail closed. If the nominal endpoint still has a bounded corrective offset,
allow at most 16 additional frames (640 ms) of release-only settling with the
raw target fixed at the exact rest. While a residual remains, every tail frame
must make safe progress;
it cannot enter the normal escape search, increase a correction, or relax a
collision threshold. Cache normal and release-only results separately and route
reprojected settling frames through the same release-only solver. The next
speaker waits for the actual exact-rest endpoint. Preserve the preceding safe corrective offset and release it by
at most one degree per joint per frame. If componentwise release is unsafe,
try a checked proportional reduction of the existing correction vector before
choosing a checked subset of its nonzero axes. Preserve the coupled direction,
strict reduction, and every endpoint and sampled-path guard; do not invent a
new correction during settling.
Refine new coarse corrections toward
the previous offset while retaining every safety check. The exact-rest frame
must satisfy the same smaller release bound, rather than hiding a final snap.
Validate actual projected return trajectories for oscillation, not only nominal
easing or static endpoints. The legacy `workspace` return remains available for contact
rests with its original 24-frame timing and 12-frame approach: join the verified
workspace before reversing the exact cached opening poses and matching clearance
weights. Do not interpolate new contact poses between those samples.
Nominal easing does not establish monotone
motion after safety projection. The calibrated contact and air-gap thresholds are
separate for finger-to-palm and the other proxies. For an already separated
rest, cap its contact threshold at the normal requested air gap rather than
requiring the entire resting hand separation during gestures. Offline checks must include exactly
the runtime's 74 arm/hand channels, including every finger pivot and twist.
Unresolved projections fail rather than silently dropping a selected
gesture. `-DisableHandSafety` isolates geometry correction; ordinary playback
still leaves MeaningMiner disabled. Capsule checks are not mesh collision proof.
Keep geometry snapshots, pose traces, and replay diagnostics under local ignored
output; never accept arbitrary serialized snapshots as runtime input.
The authorized `tabletop_contact` extension distinguishes a calibrated resting
hand from a moving gesture. For palm/finger table checks only, taper the extra
table padding from zero at the calibrated rest to the normal value when any
palm landmark moves 30 mm. Evaluate the envelope from actual candidate geometry,
including every sampled transition. Keep the physical table plane, capsule radii,
cross-hand/body guards, and full forearm/upper-arm table padding unchanged; never
permit negative physical surface clearance. This is a local support envelope,
not a general contact or mesh simulation. It requires separated direct-return
rests; default room configurations retain constant table padding.
The seat's `gesture_style` selects facilitator/reflective/engaged expressivity before
Realizer and left/right proximal gains afterward. Preserve selected gesture
references and word-marker links; style labels are not GMIT patient personas.
Human review on 2026-11-03 rejected the earlier cross-hand-only candidate; that
deployment was rolled back. The replacement adds body/table boundaries and styles.
The user accepted its final seven-turn replay on the same date, reporting no
obvious intersections and distinct actor styles; see `docs/gmit/MEANING_MINER.md`.
Keep its numeric, runtime, and human acceptance evidence distinct, and report
measured callback delays rather than claiming a 25 fps guarantee.

Meaning arm scheduling keeps a bounded 25-frame future window and refreshes it
before each diagnostic screenshot. Preserve strict same-frame, all-channel
verification after the first arm submission; do not replace missing emissions
with a held-frame fallback. Initial static pending is distinct and remains
bounded by the existing three-frame opening guard. Record screenshot cost and
queue delay separately; neither lookahead nor successful sampling proves a
continuous frame-rate guarantee.

## Agent responsibilities

Run at most two implementation workers concurrently:

- `greta_engineer`: the shared three-character scene, independent actor chains,
  Greta input, and basic behavior.
- `gmit_adapter`: the real simulation entry point, structured events, external
  adapter, and single-episode runner.

Use `integration_reviewer` for independent review of diffs, behavior semantics,
and evidence. It is read-only by default and does not control GUI or audio.
Project role definitions live in `.codex/agents/*.toml`; preserve existing
definitions and global rules when maintaining them. Writing a definition does
not prove that the current chat has hot-loaded it.

The lead agent maintains the shared event contract, actor mapping, task state,
and deployment manifest. Before parallel editing, assign each worker a baseline,
file scope, shared interface, and acceptance criteria. Workers must not edit the
same contract file independently or assume their workspaces are isolated.

Initial investigation may run in parallel; runtime execution is serial. If
subagents are unavailable, the lead chat performs the same responsibilities in
sequence. Do not create separate development chats for the three virtual actors.

## Three actors and basic behavior

Start by inspecting the local version of:

`bin/Configurations/Greta/Basics/Greta - 2 characters - CereProc.xml`

This reference was verified remotely, but local TTS and resources still need
inspection. Copy it into a new configuration and create three independent
CharacterManager/input/Planner/Realizer/TTS/lip/audio/animation chains connected
to one Environment. Display all three characters in that shared scene.

Module instance IDs, connection targets, logical actor IDs, avatar resource
names, and scene object IDs have different meanings. Renaming labels is
insufficient. Adjust real 3D positions, orientations, and camera framing rather
than only moving nodes in the Modular editor.

First verify synthetic facilitator -> patient A -> patient B -> facilitator
speech. Only the intended actor should speak and move its mouth each turn;
adding an actor must not affect existing actors. Reuse available models and
voices; three new voices are not a prerequisite.

P1 currently uses four speech-only BML files in `bin/Examples/GMIT/`, each sent
through its BML File Reader directly to the corresponding Realizer. The original
FML route was observed to synthesize the same speech twice through the
intentions/signals paths. Do not switch back without verification. Keep Planners
available for later behavior extensions. The facilitator, patient-a, and
patient-b map to LENA, EDDY, and LAURA at center, left, and right respectively.
Preserve independent CharacterManagers and enabled blinking.

The synthetic group MI extension uses the same scene and actor chains. Its
bounded XML script generates one speech-only BML file per turn under the local
run directory, reusing the existing actor readers. Keep the fixture explicitly
synthetic and preserve its text, unique event IDs, and actor order. Parser-only
validation must not start Modular or a model backend. The original synthetic
acceptance did not establish P2 gaze/gesture or authentic GMIT replay acceptance;
later extensions have separate evidence records.

`bin/GMIT/SeatedScene.java` adds only the room nodes from
`bin/Environments/GMIT/group-mi-room.xml` and overlays the seated legs and
configurable tabletop arm BAP pose.
Room `node` elements accept optional positive `scale` values. Chair-only vertical
scaling lowers the cushion while retaining the floor origin; do not move seated
avatars to repair chair contact because that also moves the calibrated hands.
Optional `arm-joint` children on each `seat` supply explicit arm/hand/finger BAP
angles in degrees. Keep the allowlist limited to arms and hands; root, spine,
neck, face, and eyelid channels are not valid overrides. The per-actor rest pose
owns the arm channels while enabled and is calibrated for these three avatars,
not a general hand-contact or collision solver. Current rests are close,
centered palms down for the facilitator, wider palms down for patient A, and asymmetric palms down
for patient B. `-DisableTabletopArms` also
disables the finger overrides. Inspect close-up renders after hand-pose edits.
Do not replace the active Environment root, double-apply seat coordinates to
both the Environment parent and BAP root, or let speech reset the seated legs.
Keep face/lip/blink channels independent. Preview furniture placement and actual
joint bending before audible playback; numerical pose checks alone do not prove
that a character is visibly aligned with a chair.

`bin/GMIT/ListenerGaze.java` binds each listener to the active speaker's actual
avatar head node. For these Autodesk avatars, the skull position includes bone
rotation but not the external Ogre agent-node translation: add root BAP
translation once, and subtract listener root yaw when computing local gaze.
Stock character-name gaze targets use static avatar coordinates and are not a
drop-in replacement for this seated configuration. Keep the head transition
bounded and change only cervical yaw/pitch and the four eye FAP channels after
LipBlender. Preserve jaw, lips, eyelids, seated limbs, and root placement.
Idle listeners need finite gaze-only frames because they may emit no body frames.
During replay, the speaker looks at a valid peer; for utterances of at least
3.5 seconds, the speaker switches to the other peer at the midpoint with a
28-frame smooth transition when it fits. Looking at the actual next speaker at
utterance end takes priority; reserve an 18-frame final transition and omit a
conflicting midpoint switch. Do not invent a next speaker on the last turn or
same-actor chunk continuation. Schedule listener motion from the actual Greta Audio
start timestamp plus 200 ms, rounded up to the next 25 fps frame. The configured
turn gap keeps the preceding utterance finished before the new transition.
Do not schedule from BML dispatch: TTS latency is variable. Preserve the gaze
timeline for prequeued speech frames and cover the bounded audio interval with
neck/eye-only masks so older queued frames cannot restore the previous gaze.
Gaze owns the cervical channels while enabled and composes a small listener nod
into pitch. Seeded backchannels have an 87.5% chance on turns with enough time, at most one listener
nod per turn, after the initial gaze settles and before handoff/end. A nod lasts
34 frames (1.36 seconds) with a ten-degree pitch peak and smooth onset and
return. Among eligible listeners,
prefer the smallest session-local count of scheduled nods and break ties using
the seeded random generator. The facilitator participates whenever listening;
do not force a nod or extend it beyond the available turn interval. The two
listeners may turn toward the speaker simultaneously; only nods are exclusive.
Use `-DisableListenerNods`, `-DisableListenerGaze`, or `-DisableTabletopArms` for
isolation. The NetBeans child forwards `gmit.gaze.enabled`, `gmit.gaze.head`,
`gmit.gaze.eyes`, `gmit.gaze.backchannel`, `gmit.gaze.seed`, and `gmit.pose.arms`
JVM properties.

The global IniManager loads `./Greta.ini` from the runtime working directory.
The current graph does not need an additional Ini Manager UI node: its explicit
`setDefinition` previously triggered a `languageIniLoader` null reference.
Legacy registry discovery messages do not prove that a module was instantiated.
Check actual loaded modules and behavior when changing these paths.

Use Greta Timer for probe scheduling; do not mix it with Unix wall time. Each
utterance must produce one audio callback from its intended actor, while other
actors' mouths remain inactive. Record render-texture evidence, audio-buffer
state, and human visual/audible observations separately. Keep bounded waits and
failure exits; do not automatically replay an utterance.

Enable basic behavior in layers:

1. Speech, lip synchronization, blinking, and the existing natural idle pose.
2. Listener gaze toward the active speaker using real scene-target bindings.
3. Small nods, head movements, or beat gestures using existing FML/BML and each
   actor's own lexicon.

Text input does not guarantee suitable gestures. Use small, explicit,
configurable behavior rules while preserving the original text and GMIT
decisions. Do not add emotion-inference models or an LLM that freely generates
behavior. Each behavior channel must be independently switchable so failures
can be isolated.

## Reusing the real GMIT simulation

Inspect the local `src/gmit/env/group_env.py`, `src/gmit/env/round_robin.py`,
`src/gmit/env/factory.py`, and `regenerate_round_robin.py`.

Do not treat the `services/gmit_service` human_text/human_role flow as a complete
automatic two-patient simulation. It serves human evaluation; use the full
simulation environment for this integration.

Record the floor mode explicitly:

- The legacy base environment emits the facilitator followed by one alternating
  patient.
- `FacilitatorABRoundRobinWrapper` provides an evaluation F -> A -> B mode with
  a fixed patient-turn budget, a final facilitator turn, and its own semantics.

Reuse an explicitly selected existing configuration. If a new demo has no
specified order, explicitly select the existing round-robin evaluation wrapper.
Preserve legacy behavior and document that this is not an equivalent replacement
for the training environment or reward. Do not rewrite the scheduler.

Preserve checkpoints, strict loading, sampled/greedy policy mode, context,
personas, stage estimation, and recurrent hidden/cell state. Do not reset policy
state every turn. If RL is absent or fails to load, do not silently fall back to
Pure LLM.

Existing scripts may iterate over multiple patient pairs. The integration runner
must explicitly select one pair and one short episode. A smoke test must not
accidentally start publication-scale batch evaluation or training.

The original Pure condition entry was
`benchmark_llm.run_round_robin_episode`. Its authorized MIT-licensed port is
`integrations.gmit.pure.episode.run_round_robin_episode`. It returns a complete episode's rows;
do not describe it as a per-utterance live API or replace it with the RL wrapper.
`integrations.gmit.run_pure` imports the port locally and bounds one explicit
pair/episode; it no longer accepts `--gmit-root`. Its mandatory fifteen original
few-shot pairs stay in ignored local storage, validated before contacting the
model. A public clone requires its own authorized asset copy. Its local Ollama
configuration is an engineering configuration, not an exact research replication.
Preserve model identity, generation options, seeds, GMIT revision, and original
rows in local receipts. Offline replay must work with the model server stopped.
See `docs/gmit/PURE.md` for source provenance and the current startup path.
Transcript replay exports SRT/JSON using actual scheduled Audio timestamps and
display names Facilitator/A/B. Study recordings use `-RecordVideo` to capture
the full Ogre scene without visible subtitles. Use `-BurnSubtitles` with
`-RecordVideo` for explicitly captioned demos. Keep timing artifacts private
when distributing uncaptioned study clips. For observer-facing study clips
and their rehearsals, use Azure Speech `en-US-JennyNeural` for patient B via
`-AzurePython` or an exact SSML-matched `-AzureReplayFrom` recording. Keep
the facilitator and patient A on their existing CereProc voices. Verify B's
Jenny routing and per-utterance WAV and timing records before export. The local
`integrations.gmit.export_video` encoder produces an MP4 with scheduled WAV
audio; it refuses partial captures by default and never overwrites output.
Use `-MeaningMiner` explicitly when semantic gestures are wanted, and retain
hand safety. Use the complete seated three-person camera frame for study and
demo videos, including speaker handoffs. Preserve speech speed when editing
turn gaps. See `docs/gmit/SUBTITLES.md`; output 25 fps does not prove capture
ran at that rate. Keep movies, frames, audio and receipts ignored locally.
RL checkpoint selection requires existing development/validation evidence or an
explicitly labelled provisional canonical choice; do not call an unavailable
checkpoint validated or rank candidates using held-out outcomes.

`integrations.gmit.run_rl` runs one explicit patient pair through the existing
round-robin evaluation wrapper and Tianshou Collector. Keep recurrent policy
state, strict checkpoint loading, CPU policy/encoder inference, and the pinned
compatible GMIT revision. Its `--preflight-only` path must not contact Ollama or
reset/generate an episode. The separate `venv-rl` environment preserves Pure's
dependencies. Keep downloaded policy weights, encoder files, source rows, and
copy receipts private. See `docs/gmit/RL.md` for setup and startup.
All generated replay XML uses `floor_mode="recorded"`; the RL generation
scheduler belongs in receipt `generation_floor_mode`, not the playback field.
Validate new adapter output with `SmokeProbe --validate` before GUI playback.

## Output adaptation and execution

The minimum event contract includes `schema_version`, `session_id`, an independent
`event_id`, increasing `sequence`, `actor_id`, and original `text`. Preserve
`act`, `stage`, `source_turn`, and similar fields when available. Source turns
are not necessarily unique and must not serve directly as event IDs.

Structured rows accumulate during execution, but public `info` may expose them
only at termination. An external wrapper may read newly added rows after
reset/step. If it depends on `_da_rows` or another internal interface, pin the
compatible revision, validate fields, and document that dependency. Do not parse
Rich console output as a stable protocol.

Preserve the opening generated by reset. Queue all utterances from a step in
order, with bounded buffering and explicit advancement conditions. The first
integration is per-utterance/per-step, not token streaming. Error placeholder
text must not count as a successful simulated utterance.

Verify actor control with file readers first, then choose an existing local
transport. ActiveMQ FML/BML receivers are one option; each actor needs a correctly
bound receiver and an independent destination. Do not share one topic and assume
automatic actor routing, or use one queue that randomly distributes actors.

Verify the broker connector and protocol. Java's default `tcp://...:61616` is not
automatically a Python STOMP endpoint. Add only a minimal bridge if existing
mechanisms are unsuitable; do not begin by building a general service platform.

Distinguish received/accepted, scheduled, and observed playback. A normal ACK or
scheduled completion callback does not prove physical audio completion. Mark
unavailable information as unknown or estimated. Make failures, timeouts,
cancellation, and resends explicit; do not blindly repeat speech.

## Local resources

The target machine has a Core Ultra 7 165H, 32 GB RAM, and an RTX 3000 Ada Laptop
GPU with 8 GB VRAM. Inspect actual drivers, GPU utilization, memory, and installed
software before making performance claims.

Three actors do not require three copies of LLM weights. Reuse GMIT's configurable
model service and its existing serial call order. Each actor retains independent
state; sharing a service does not merge histories or personas.

Prefer the existing CPU sentence encoder and try explicitly configured CPU SAC
inference to leave GPU capacity for rendering or one model service. Do not promise
smooth concurrent LLM execution based solely on 8 GB VRAM; measure weights, KV
cache, execution overhead, and rendering together.

Start with an existing accessible backend. Treat a fully local model deployment
as a separate configuration acceptance task. If the model, quantization, context,
or output limit changes, label it an engineering test configuration rather than
an exact reproduction of the original experiment.

## Milestones and evidence

- P0: verify the three directories, branches, resources, launch method, GMIT
  entry point, and model/checkpoint dependencies. Check Greta assets, the GMIT
  SAC checkpoint, sentence encoder, and LLM service separately. Greta multimodal
  weights are not GMIT policy weights.
- P1: three visible actors in one scene, independent synthetic F -> A -> B -> F
  speech, and working basic lip synchronization and blinking.
- P2: verify gaze/head/gesture with real target bindings and replay authentic
  GMIT output, checking text, actors, and order.
- P3: drive all three actors with one bounded live GMIT episode while preserving
  the existing headless execution path.
- P4: validate local LLM execution, performance, and startup convenience as needed.

Advance within the user's authorized scope without requiring fresh approval at
every milestone. Report synthetic, authentic replay, and live execution
separately. Also distinguish static existence, completed configuration, process
startup, and human visual/audible observations. The eventual goal is live
simulation; fixed dialogue is an intermediate milestone.

Maintain a concise `docs/gmit/PROJECT.md` with the factual baseline, interfaces,
actor mapping, deployment relationships, acceptance evidence, and next step.
Reuse an equivalent existing record when available. Follow GMIT's continuity
rules when work involves it, subject to the user's current scope; do not put
private content in public documentation.

Keep the root `DECISIONS.md` current when a study protocol decision is approved
or revised. Record its date, scope, rationale, and supporting references when
available. Link a superseding decision to the earlier one. Keep implementation
logs, validation results, private study inputs, and individual run outputs local.

Run only key checks that address current risks: actor/content/order preservation,
duplicates and failures, actual loaded artifacts, and isolation of basic
behavior. Do not add excessive tests for simple configuration changes or perform
an unrelated repository-wide refactor.

## Commits and pushes

The user has authorized automatic publication of completed changes: after
implementation or documentation changes pass appropriate verification, create a
focused Conventional Commit and push the task branch without asking again.
Use English messages such as `feat(scope): ...`, `fix(scope): ...`,
`docs(scope): ...`, or `chore(scope): ...`. Newly created merge commits follow
the same convention. Do not manufacture changes for read-only questions.

Inspect the actual diff before committing, stage this task's files explicitly,
and preserve unrelated unfinished work. Do not commit credentials, private GMIT
data, or local runtime output. Do not force-push or rewrite published history.
After pushing, verify the remote SHA and local status. If authentication,
conflicts, or verification block publication, report completed steps and the
specific remaining issue. A later explicit instruction not to commit or push
takes precedence. Commit/push authorization does not expand runtime deployment,
training, or live LLM scope.

Report concrete changes, rationale, commands, verification evidence, and unresolved
items to the user in their requested language.
