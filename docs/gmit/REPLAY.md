# Pure generation and offline transcript replay

Pure LLM is the active condition from 2026-11-09: the LLM selects facilitator
dialogue acts and generates responses after the existing fixed opening.
Historical RL support is retained but
is outside the current workflow. Offline import and replay remain available.

Pure generation now runs through the standalone `integrations.gmit.pure` source
port in this Greta checkout. It retains the MIT provenance of the pinned GMIT
source revision `f2bb22d`, including the default Pure scheduler,
patient/persona path, act selection, stage estimation, and NLG flow. It has no
private GMIT runtime import, `GMIT_ROOT`, RL, Gym, Torch, policy, or checkpoint
dependency. The private GMIT repository remains read-only and is no longer
required to run a new Pure episode.

This migration does **not** remove the private curated few-shot dependency used
by the default patient flow. The required 15-pair asset lives only at the
ignored local path `integrations/gmit/local/pure-assets/patient-fewshot.json`.
The runner validates its exact count and receipt hash before contacting Ollama;
it fails closed if the asset is missing or malformed. Its contents are neither
tracked nor written to generated receipts. Generated and imported bundles also
remain under ignored local directories.

Two paths feed the same seated Greta scene:

1. A bounded Pure episode uses the migrated strict round-robin function, one
   patient pair, and the selected local Ollama model. Its completed rows are
   converted to a replay bundle.
2. Offline import converts an existing transcript to the same bundle. Import
   uses only Python's standard library; playback requires neither Ollama nor
   the GMIT Python environment.

This is generation followed by playback. It does not synchronize ongoing GMIT
decisions with live audio, and it is not a reproduction of an original research
model configuration. The original authored demo remains available separately.

## Import an existing transcript

Run from the development checkout in WSL, replacing the input with a local file:

```sh
python3 -m integrations.gmit.importer /absolute/path/to/transcript.csv \
  --session-id offline-example --title 'Imported group conversation'
```

Supported structured formats are CSV, JSON row arrays, and JSONL. Use the
`speaker` and `text` fields; Therapist, Facilitator, Patient A, and Patient B
map to the three existing avatars. Available act, stage, and source-turn
annotations are retained. Inputs containing multiple episodes require explicit
selection. The importer also supports one labelled utterance per text line.

The command prints paths for `events.jsonl`, `replay.xml`, and a local receipt.
Default output is `integrations/gmit/local/imports/<session-id>/`. Existing
output is never silently replaced; choose a new session ID for another import.
Unknown roles, model-error placeholders,
and ambiguous inputs fail instead of being rewritten or dropped.

The original utterance text lives in `events.jsonl`. Long utterances become
playback chunks of at most 160 characters linked to the original event. Concatenating those
chunks recovers the original text. Chunking changes speech segmentation, not
content or speaker order. See [the event contract](../../integrations/gmit/CONTRACT.md).

## Play the imported bundle

From Windows PowerShell, use the Windows path to the generated XML:

```powershell
& 'C:\Users\alafate abulimiti\research\workspace\greta_2.1\bin\GMIT\Start-GMIT.ps1' `
  -Replay 'C:\path\to\replay.xml'
```

The scene uses the same table, seated avatars, voice/lip chains, and blinking as
the accepted group demo. Captions distinguish imported playback from generated
GMIT output and authored examples. Stop through the caption button and allow
cleanup to finish. The launcher restores its four existing runtime scratch
files after its child exits. It never calls a model or changes the transcript.

In NetBeans, open the development `application/Modular` project, select Windows
64-bit JDK 8, and use the **GMIT Replay Import** configuration. Its arguments are
`--gmit-replay`; Run Modular opens an XML file chooser. Choose the generated
`replay.xml`. Alternatively supply `--gmit-replay "C:\path\to\replay.xml"` in
Run arguments. Keep the complete runtime `bin` as Working Directory. The same
parent/child cleanup limitations as [the group demo](GROUP_MI.md#run-modular-from-netbeans)
apply if the IDE forcibly kills the parent process.

Add `-Dgmit.subtitles.hidden=true` to the NetBeans VM Options for a replay
without the separate caption dialog. `-Dgmit.video.burnSubtitles=true` is also
forwarded to the replay child when an IDE-owned recording route enables video.

### Matched nonverbal recordings

Set `GRETA_GMIT_INDIVIDUALISTS` to `patient-a`, `patient-b`, or both IDs
separated by a comma. A configured patient prepares to face the facilitator
after the previous utterance and keeps that target while speaking. When the
other patient speaks, a selected nod is suppressed without reallocating its
opportunity. Ordinary replay uses the existing gaze and nod rules.

For a muted, uncaptioned scenario recording, optionally set
`GRETA_GMIT_VIDEO_SOURCE_WINDOW` to a pair of spoken source turns such as
`24:33`. The interval includes all chunks of both endpoint turns. Greta
replays the whole scenario, including earlier turns and their behavior state,
while writing video frames and export cues only for the selected window.
Both modes retain their original source IDs and can use the same compatible
`-AzureReplayFrom` cache. Export the recorded window with the same presentation
gap as the full version and set lead and end hold to zero for a speech-boundary
comparison. Diagnostic opening and scheduled WAV files remain local.
For explicitly enabled asynchronous capture, `GRETA_GMIT_VIDEO_SAMPLE_INTERVAL_MS`
can increase the minimum interval between frame samples from 40 ms up to
120 ms. Compare actual capture intervals when reviewing visual continuity.
Compare nod onset relative to its utterance as well as recipient. The seeded
planner chooses a frame inside the available interval, whose length can differ
by a frame between otherwise matched replays.

## Azure Speech for patient B

Pass `-AzurePython <absolute Windows python.exe>` to `Start-GMIT.ps1` with
`-Replay` or `-GroupMI` to use `en-US-JennyNeural` for B. Use Python 3.10 or
newer and install the Azure
Speech SDK in that Python environment using the version in
`bin/Common/Data/AzureTTS/requirements.txt`. Supply `SPEECH_KEY` and
`SPEECH_REGION` together in the environment, or use the existing local
`SPEECH_KEY.txt` and `SPEECH_REGION.txt` under the runtime's
`bin/Common/Data/AzureTTS`. Set `GRETA_AZURE_CONFIG_DIR` to an absolute directory
to read those files from elsewhere.

This opt-in mode sends B's utterances to Azure Speech. Facilitator and A use
their existing CereProc engines. One synthesis returns B's 48 kHz PCM audio,
visemes, and named bookmarks. The replay uses those bookmarks for MeaningMiner
anchors and the scheduled audio for subtitles and video export. Requests and
their timing evidence are stored in the ignored run directory. A failed Azure
request stops the replay. Omit the option for fully local CereProc playback.
The NetBeans profiles use their existing local CereProc route.

For a voice pilot, `-AzureVoices 'facilitator=en-US-<Name>Neural,patient-a=en-US-<Name>Neural'`
also routes the facilitator and/or patient A to neutral en-US Azure voices
(no style, rate, pitch or volume settings). Their speech comes from
`-AzurePython`, or from `-AzureVoiceReplayFrom <absolute prior run>`, which
replays the cached `azure-f-*`/`azure-a-*` requests after an exact SSML check.
`-AzureReplayFrom` may then supply B's Jenny cache alongside `-AzurePython`.
Synthesizing the same SSML again yields the same duration but not identical
PCM bytes, so matched recordings should replay one cache. Some voices report
closing silence or bookmarks up to 50 ms after the PCM or repeat the time-zero
silence; the reader clamps closing events within 100 ms and drops that exact
duplicate, while speech timing remains strict.

## v2 window rendering (opt-in)

The v2 clip set (`RENDER_SPEC v2`, D-015) uses three opt-in switches; without
them playback is unchanged.

- `AzureScenarioSynthesis` (synthesis only, no rendering) builds each turn's
  exact playback SSML (PTB token bookmarks, as MeaningMiner sends it), calls
  Azure once per turn and caches `<cache>/<event_id>/` with its duration in
  `durations.csv`. Its output matched a recorded run byte for byte (61/61).
- `-AzureCache <dir> -AzureVoices facilitator=…,patient-a=…,patient-b=…`
  replays every actor from that cache. Each lookup is by event ID and must
  match the exact SSML; nothing is synthesized during playback.
- `-NonverbalV2` selects 15° nods over 18 frames and the D-015 listener
  gaze: an Individualist listening to the other patient turns back to the
  facilitator about 1.5 s after starting to look at the speaker and arrives at
  least 1 s before the utterance ends. Each turn's gaze and nod plan is anchored
  to its audio start frame (speaker turn after 4 frames, listeners after 5), so
  an identical turn always receives an identical plan.
- `-WarmupTurns <n>` with `GRETA_GMIT_VIDEO_SOURCE_WINDOW` plays only `n`
  warm-up turns before the window and the window itself. Nod-opportunity
  counts are first recomputed offline from the cached durations for the
  skipped turns. A full and a warm-up replay of the same window produced
  identical nods and gaze. MeaningMiner's left/right/both-hands variant is
  chosen randomly by Greta's planner and differs even between two full replays.
- D-016 addressee: `canonicalize_rows(..., addressee=True)` adds an optional
  `addressee` attribute to each replay turn, taken from the existing
  act/address/review fields: a peer act or `refers_to_other` addresses the
  other patient, and a facilitator `address` of A or B addresses that patient.
  Under `-NonverbalV2` the speaker then looks at the addressee from onset, makes
  no midpoint switch, and turns to the next speaker at the end unless that is
  the addressee. An Individualist speaker still looks only at the facilitator.
  Replays without the attribute, or runs without `-NonverbalV2`, are unchanged.
- D-016 names: under `-NonverbalV2` with the event cache, every patient name the
  facilitator says (`gmit.gaze.names`, default `patient-a=Eddy,patient-b=Laura`)
  is timed by the Azure bookmark before it. The facilitator starts turning to that
  person 0.2 s before the name (12-frame movement), makes no midpoint switch, and
  omits an end handoff closer than 0.5 s to the last name turn. A name within
  about the first second is reached by turning at the end of the previous turn.
- D-017: under `-NonverbalV2`, sessions whose ID contains C1-C3 (task + social)
  give the facilitator a fixed nod schedule while a patient speaks: one nod from
  about 2 s, two from about 5 s (at least 1.5 s apart), none in the last second.
  A random facilitator nod in such a turn is replaced but still counted, and the
  scheduled nods are not counted, so patients' nods are unchanged. C4-C6 keep
  the random rule. Nod log lines carry `rule=d017` or `rule=random`.

## Seated hand rests

All three actors start with both palms down on the table. Each actor returns
to the same individually calibrated rest after speaking. The direct return
has a four-frame finishing hold and a nominal 30-frame (1.2 s) movement. Hand,
body and table checks also apply during the return. The native replay waits
until the hands have reached rest before dispatching the next speaker. A film
edited for a 600 ms speech gap has a separate timeline.

The earlier Jenny preview used alternate crossed-wrist, inward-facing and
table/thigh rests. New recordings use the fixed tabletop pose.

## Local Pure backend

The selected model is `qwen3:4b-instruct-2507-q4_K_M`. Its non-thinking Instruct
variant avoids adding a reasoning-mode adapter. The standalone Pure port creates
separate role clients while keeping the per-patient state and strict episode
flow distinct.

The local installation uses `/home/abulimiti/.local/share/greta-gmit/` for Ollama,
its model store, and an isolated Python environment. Override `GMIT_LOCAL_ROOT`
and `OLLAMA_BIN` for another installation. Nothing is installed into GMIT or
the complete Greta resource tree, and no system service is enabled.

The verified Ollama package is version `0.40.11`, from the
[official release](https://github.com/ollama/ollama/releases/tag/v0.40.11).
Its Linux amd64 archive SHA-256 is
`7bedab90dd122661be78798e9f0edf37fccf0cccf2699d2c58ea1a3afdc04b6d`.
Follow the [manual installation procedure](https://docs.ollama.com/linux),
extracting that archive into an isolated user directory instead of system paths.

The Pure port uses only the Python standard library; `requirements-pure.txt`
records that deliberately empty dependency surface. It does not load a sentence
encoder, SAC checkpoint, training stack, or the Ollama Python SDK. A venv is
optional, but can isolate the runner on another machine:

```sh
uv venv --python python3.12 ~/.local/share/greta-gmit/venv
```

Start the local server in a separate WSL terminal:

```sh
bash integrations/gmit/start_ollama.sh
```

The script binds to WSL loopback by default, allows one loaded model and one
parallel request, and sets an 8192-token context. It runs in the foreground;
Ctrl-C stops this server. Model files remain available for the next launch.
GMIT's native Ollama route uses `http://127.0.0.1:11434`, not an OpenAI `/v1`
endpoint. This local adapter accepts only loopback HTTP hosts. Windows-hosted
or remote services require a separately reviewed network configuration.

Download the selected model once, with the same model-store setting:

```sh
OLLAMA_HOST=127.0.0.1:11434 \
  ~/.local/share/greta-gmit/ollama-v0.40.11/bin/ollama pull \
  qwen3:4b-instruct-2507-q4_K_M
```

After preflight, run one short episode from the development checkout:

```sh
PYTHONDONTWRITEBYTECODE=1 ~/.local/share/greta-gmit/venv/bin/python \
  -m integrations.gmit.run_pure \
  --patient-turns 4 --theme 'Reducing red meat' --timeout-seconds 600
```

There is no `--gmit-root` option and `GMIT_ROOT` is ignored by this port. Supply
`--fewshot-asset /absolute/private/patient-fewshot.json` only when intentionally
using a different private local asset. Set a fresh `--session-id` for another
generation; successful output is never overwritten.
The engineering defaults are seed 42, an 8192-token context, and a maximum of
256 generated tokens per model call. Python and model-call seeds are recorded;
this does not promise bitwise reproducibility across backend versions.
The existing role-specific temperatures, GMIT patient style, OPEN/RECEPTIVE
patient types, readiness disabled, and OPEN persona v2 remain explicit choices.

Four patient turns mean two A/B cycles: seven original utterances including
the existing fixed opening and final facilitator response. The other six
utterances are generated through the migrated Pure LLM calls. The port preserves
the source scheduler rather than introducing a replacement scheduler. Use the
printed replay XML with the same PowerShell or NetBeans entry above. Generation failures do not become playable
successes. There is no automatic RL fallback.

See [Transcript subtitles and SRT export](SUBTITLES.md) for the scheduled-audio
timing boundary, subtitle sidecar status, and the separate local MP4 export
path. Playback/export evidence does not establish physical-audio completion.

## Deployment and recovery

Only the twenty files in the deployment manifest are deployed. The Python
adapter for Azure speech is included. The Pure generator, transcript importer,
NetBeans source/configuration, and this documentation remain in `greta`.
Transcripts and run receipts are local artifacts, not deployment-manifest
entries. Preserve the complete package's existing resource files.

Use [the standard deployment tool and rollback procedure](PROJECT.md#explicit-deployment-and-recovery).
The replay launcher retains local audio/render evidence separately from source
data. Software scheduling and buffer observations do not alone prove physical
audio completion; record human observation separately.

## RL selection boundary

Read-only inspection found documented previously evaluated policy candidates,
but no suitable development-validation ranking establishing a best checkpoint.
A provisional canonical candidate and its recorded checksum are retained in a
private local selection receipt. The checkpoint was initially absent locally,
so its bytes, strict loading, and behavior were not validated during the Pure
extension.
Held-out results were not used to rank candidates. Using it with the selected
4B language model would require a new compatibility/behavior check; no RL
execution or training was performed for this extension.

The subsequent local RL integration copies the selected checkpoint and matching
encoder from cluster, checks their hashes, strictly loads the CPU policy, and
generates one bounded episode with the existing scheduler. See [RL.md](RL.md)
for its separate environment, startup commands, and current acceptance evidence.

## Historical external-adapter Pure generation and replay, 2026-10-27

This historical acceptance used the former external private-GMIT adapter. It
remains evidence for that earlier configuration, not evidence that the current
standalone source port was used.

One episode completed with OPEN/RECEPTIVE patients, the red-meat-reduction theme,
and four patient turns. The existing GMIT function returned seven utterances in
F-A-B-F-A-B-F order, including its fixed opening. The model identity was
`qwen3:4b-instruct-2507-q4_K_M`, digest
`0edcdef34593eac1aa2be9c7d06c432dcf81945adca5eca2f27662c18f168ba0`.
The stored model package is 2,497,293,803 bytes; that is not its runtime VRAM
requirement. The first measured episode, including process/import/model startup,
took 122.32 seconds. Two-second GPU samples reached 4,601 MiB total used memory,
including the desktop; Greta was not rendering concurrently with generation.
No throughput or concurrent-rendering performance claim follows from this check.

Ollama was stopped and its loopback endpoint was verified unreachable before
replay. The PowerShell replay run `replay-20261027-154008-011` exited 0 with
seven dispatches, seven scheduled intervals, and exactly seven audio callbacks:
F=3, A=2, B=2. Audio durations ranged from 4.281 to 11.541 seconds. Each actor
had 707 face samples; blinking and inactive-mouth checks passed, and all seated
pose channels remained verified. Seven WAVs and five render captures stay local.
The user confirmed (translated from Chinese): “Audio, lip movement, captions,
and speaker correspondence are all normal.”

The original rows, model/configuration identity, input/output checksums, and
generation logs remain in ignored local bundles. GMIT source and its existing
modified work log were not changed. No policy or encoder was loaded by Pure.

## Verified standalone Pure generation, 2026-11-09

The migrated runner completed local bundle `pure-migrated-20261109-01` with a
four-row bounded episode. It used the standalone `integrations.gmit.pure` path
and the required ignored 15-pair asset; `GMIT_ROOT` was deliberately nonexistent
for this run. This confirms a short Pure generation can complete without a
private GMIT runtime checkout. It does not establish broader quality,
throughput, concurrent-rendering performance, or human playback acceptance.

## Verified offline import and replay, 2026-10-27

One complete, previously generated GMIT episode was selected explicitly from a
private simulation CSV. It contains 61 original utterances: F=31, A=15, B=15.
Its condition and topic are not established by the available metadata and remain
unknown. It is not human-participant data. Exact CSV-to-event text equality and
event-to-chunk reconstruction were checked, together with actor and order
preservation. The original ending is retained; no closing utterance was added.

An initial 74-chunk replay stopped safely at chunk 16: its synthesized audio
lasted 15.283 seconds, exceeding the existing 15-second bound. The importer
default was reduced from 220 to 160 characters and the same source episode was
imported again without changing its text. The corrected bundle has 88 chunks.
Character count is a practical segmentation limit, not a guarantee of speech
duration for every voice or language; the audio-duration guard remains active.

The final source-entry run `netbeans-group-mi-20261027-154956-159` completed all
88 dispatches, audio callbacks, and scheduled intervals in the recorded order:
F=56, A=17, B=15 playback chunks. Audio durations were 1.052-11.798 seconds.
Each actor had 7,471 face samples; blinking, inactive-mouth, and seated-pose
checks passed. Eight render captures and 88 WAV files remain local. The model
server was stopped throughout import and playback. No automatic retry or
generation occurred during replay.

The user confirmed the offline path (translated from Chinese): "Offline import
playback is normal." That observation is separate from the final complete
88-chunk software trace; it does not establish human observation of every chunk
in that later run. Scheduled completion is not a physical-audio completion ACK.

Windows JDK 8 compiled and executed the changed Modular source entry with an
explicit replay path. Its class origin was the local source-check build; all
42 graph modules came from the complete runtime package. This verifies the
source-entry replay route, but not an actual NetBeans F6 action, file-chooser
interaction, or full IDE dependency rebuild. The packaged Modular JAR was not
replaced. Eight focused adapter tests passed, including private-output path
checks on NTFS case aliases and CRLF preservation through Java's XML parser.

The launcher restored its four scratch files. All seven saved runtime baseline
hashes matched afterward, and the complete runtime's 67 pre-existing Git status
entries were unchanged. All eleven allowlisted deployed files matched source
and receipt hashes. Only `bin/GMIT/SmokeProbe.java` and `bin/GMIT/Start-GMIT.ps1`
changed bytes relative to the previous deployment; each maps to the same path
under `greta_2.1`. No resource tree or runtime JAR was replaced.

The deployment receipt is
`greta_2.1/bin/GMIT/local/deploy-20261027T143257375183Z/receipt.json`.
From the development checkout, restore the previous helper versions with:

```sh
python3 integrations/gmit/deploy.py --runtime ../greta_2.1 \
  --rollback ../greta_2.1/bin/GMIT/local/deploy-20261027T143257375183Z/receipt.json
```
