# Contract: AzureTTS (Java module, worker side)

Status: reviewed (2026-12-20; the maintainer delegated the choice, see plan §1)
Source: `auxiliary/TTS/AzureTTS/src/greta/auxiliary/tts/azuretts/AzureTTSFrame.java` (class
`greta.auxiliary.tts.azuretts.AzureTTSFrame`, the Modular object, `bin/Modular.xml:500-501`) and `AzureTTS.java` (the
engine it delegates to); jar `bin/Common/Lib/Internal/AzureTTS.jar`, Modular lib `greta_azuretts`.
Used by supported configs: the four minimal configs (`tools/module_inventory.py`).
Scope: how the module uses its worker process, because step 3 changes how that process is started. The rest of the
module (SSML generation, viseme → phoneme mapping, time markers) is unchanged and only summarised.

## Role

Greta's TTS for the minimal configs: the Behavior Planner asks it (corrected 2026-12-20: not the Realizer), when its
Temporizer schedules a speech (`Speech.schedule` → `cm.getTTS().setSpeech` and `compute`, `Speech.java:155-168`;
`Planner.java:253-255`), through the Character Manager's TTS slot
(connector `setTTS`), for the audio and phonemes of each speech; it gets them from its worker
(contract `azuretts-worker.md`).

## Inputs

| From | Mechanism | Type | Notes |
|---|---|---|---|
| Behavior Planner, through `Speech.schedule` | `TTS.setSpeech`, `compute(doTemporize, doAudio, doPhonemes)` (`AzureTTSFrame.java:254-282`) | `Speech` | delegated to `AzureTTS.compute(..., selectedVoice)` |
| Worker | its stdout | lines (contract of the worker) | |
| Disk | `bin/Common/Data/AzureTTS/output0.wav` | WAV written by the worker | name from `audio_path` + `numGeneration`, which is never incremented (`AzureTTS.java:129`, `:305`, `:457` commented out) |

## Outputs

| To | Mechanism | Type | Notes |
|---|---|---|---|
| Worker | its stdin | `synth <voice> output0.wav <nbytes>\n` + SSML (`AzureTTS.java:510-516`) | SSML = `speech.toSSML(...)` without its XML declaration (`:275-287`), printed to stdout first (`:289`) |
| The `Speech` being scheduled (later read by the Realizer) | `getAudio()`, `getPhonemes()` | `Audio`: the **whole WAV file, header included**, as PCM signed 16 kHz 16-bit mono little-endian (`:319-320`, `:649-666`); phonemes from the visemes (`:535-640`); time markers from the bookmarks (`:357-363`) | |
| Furhat topics | ActiveMQ, `localhost:61616` hard-coded (`AzureTTSFrame.java:224-225`) | | contract of the Embedded Broker, "Furhat" |

## SSML and timing of one speech (read for the Rust core, 2026-12-21)

- **SSML** (`AzureTTS.java:275-287`, `Speech.toSSML`, `Speech.java:379-470`): the JDK 8 serializer's output without
  its XML declaration, so it starts with a line break; `<speak version xml:lang xmlns xmlns:xsi xsi:schemaLocation>`
  then `<prosody pitch="0.0%" rate="0.0%">` (attributes in alphabetical order; rate and pitch are fixed at 0.0);
  every speech part except the start marker, the `end` marker included (`<mark name="end"/>`); a boundary is
  `<break time="(int)(duration·1000)ms"/>`. Text goes in with `<`, `>` turned into `#!`, `!#`; `&` is escaped,
  quotes are not; a character beyond U+FFFF (an emoji) is written as its number, `&#x1f600;`, in names too; then
  `#!`, `!#` become `<`, `>` in the whole document, so brackets in the text reach the TTS as markup. Checked with
  Greta's own classes (`rust/crates/greta-core/tests/fixtures/ssml/`) and against the 17 requests of a recorded run
  (`rust/crates/greta-tts/tests/fixtures/requests.bin`).
- **Timing** (`:266-271`, `:340-368`, `trimUnprocessedEventsBuffer` `:554-648`): start = its value or 0, end = start;
  bookmark names are ignored; the bookmarks, sorted by time with one more added at the audio's duration, set the
  markers `[start, tm…, end]` by position after `start`; extra bookmarks are dropped; end is its own bookmark or else
  the latest time set. Duration = `(long)(bytes / 32.0)` ms, WAV header included (`Audio.java:193-198`).
- **Worker error** (`:327-329`): "no audio for this speech" is logged and `compute` returns: the speech keeps no
  audio, its end equals its start and its `tm` markers no value (not observed).

## Worker lifecycle (what step 3 touches)

- **Start**: once when the module is built (`AzureTTSFrame.java:200-204`, error only logged), and again before any
  request if it is not alive (`AzureTTS.java:464-471`, `:511`). Command: `uv run --project . python -u
  azuretts_server.py` in `bin/Common/Data/AzureTTS/`, `PYTHONIOENCODING=utf-8`, stderr merged
  (`AzureTTS.java:468`, `:477-482`).
- **Request**: synchronized; reads lines until `done` (returns the event lines), `error …` (throws: "no audio for
  this speech" is logged and the speech gets no audio, `:327-329`), or end of stream (worker exited). Other lines
  are printed as `greta.auxiliary.tts.azuretts.AzureTTS: python: <line>` (`:518-532`).
- **Restart**: if a request fails because the worker died, the worker is restarted once and the request sent again
  (`:497-508`).
- **Stop**: close its stdin, then `destroy()` (`:484-495`).
- **Voice list**: `get_available_voices.py`, also through `pythonScript` (`AzureTTSFrame.java:162-189`); without a
  key it lists nothing and the default voice `en-GB-AdaMultilingualNeural` is used (`:137`, `:193-198`). Not part of
  the worker protocol; stays Python.

## Parameters

No Modular parameter for the worker. Environment read by the worker, not by Java: `GRETA_TTS_REPLAY`,
`GRETA_TTS_RECORD`.

## State, side effects, randomness

Writes nothing itself (the worker writes `output0.wav` and `python_log.txt`). No randomness in this part.

## Observed by

Every reference test (audio duration, lips, gesture timing), through the replayed worker.

## Known bugs (kept)

The WAV header is played as audio (46 bytes ≈ 1.4 ms of noise) and counted in durations; `numGeneration` is fixed
at 0; `AzureTTSConstants.DEFAULT_VOICE = "Sarah"` is unused by this path (`AzureTTSConstants.java:49`).

## Proposed change for step 3 (for review)

`AzureTTS.startServer()` starts the program named by the environment variable **`GRETA_TTS_WORKER`** when it is set and
not empty, instead of `uv run … azuretts_server.py`: no arguments, same working directory, same environment, stderr
merged, same protocol. Unset: exactly today's behaviour. Nothing else changes: `pythonScript` stays for the voice
list. About ten lines in `startServer`; verified by the 16 reference tests with the variable unset (Python worker)
and set (Rust worker).

## Open questions / unverified

1. Environment variable (proposed: like `GRETA_TTS_REPLAY`, no config change) or a Modular parameter of the
   `AzureTTS` module (visible in the config XML, needs `bin/Modular.xml` and new configs)?
   **Decided 2026-12-20: the environment variable `GRETA_TTS_WORKER`.**
2. Windows: `GRETA_TTS_WORKER` would name a `.exe`; not checked there.
