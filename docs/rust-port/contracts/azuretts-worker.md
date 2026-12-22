# Contract: AzureTTS Python worker (`azuretts_server.py`)

Status: reviewed (2026-12-20; the maintainer delegated the choice, see plan §1)
Source: `bin/Common/Data/AzureTTS/azuretts_server.py` (uv project `bin/Common/Data/AzureTTS/pyproject.toml`). Not a
Modular module: a process of the `AzureTTS` module (contract `azuretts.md`). What `greta-tts` replaces in step 3.
Observation O3: 2026-12-20, macOS 27.3 arm64, commit `bdfdb4e8`, the worker driven over stdin/stdout exactly as
`AzureTTS.java` drives it, `GRETA_TTS_REPLAY=tests/tts`.

## Role

Turns one SSML sentence at a time into a WAV file and its timed events (visemes, bookmarks), keeping the Azure
connection open between sentences; or, for the tests, replays recorded answers.

## Process

Started by `AzureTTS.java` as `uv run --project . python -u azuretts_server.py` in `bin/Common/Data/AzureTTS/`,
environment inherited plus `PYTHONIOENCODING=utf-8`, stderr merged into stdout (`AzureTTS.java:468`, `:477-482`).
Exits with code 0 when its stdin is closed (`azuretts_server.py:123-125`; O3).

## Inputs

| From | Mechanism | Format | Notes |
|---|---|---|---|
| AzureTTS.java | stdin, one request at a time | header line `synth <voice> <audio file name> <nbytes>\n`, then `nbytes` bytes of UTF-8 SSML (`:126-131`) | header split on whitespace: exactly 4 parts, else `error bad request` |
| Environment | `GRETA_TTS_REPLAY` | folder | relative paths against the repository root (`:48-53`); replay mode, no Azure |
| Environment | `GRETA_TTS_RECORD` | folder | ignored when `GRETA_TTS_REPLAY` is set (`:112`); Azure mode that also saves each answer |
| Disk | `SPEECH_KEY.txt`, `SPEECH_REGION.txt` next to the script | text | Azure mode only (`:86-87`) |

## Processing of one request

1. Body decoded as UTF-8 and `strip()`ped, then adapted (`adapt_ssml`, `:78-81`), in this order:
   `<mark name` → `<bookmark mark`; every match of the regular expression `(<prosody ).+?(>)` (non-greedy, `.` not
   matching a newline) → `<voice name="<voice>">`; `</prosody>` → `</voice>`.
2. The adapted SSML is written to `python_log.txt` (overwritten each time, `:132-134`).
3. Audio path: the script's folder + the **file name part** of the requested name (`:135`).
4. Key: the first 16 hexadecimal digits of the SHA-256 of the adapted SSML in UTF-8 (`:56-57`).
5. Replay: if `<store>/<key>.wav` is missing → error (below); else every line of `<key>.events` is written to stdout
   in file order, then `<key>.wav` is copied to the audio path (`:67-75`). Azure: `speak_ssml_async`; events come from
   the SDK as they happen; the audio bytes are written as returned (`:90-93`, `:99-106`). Record: after a success,
   `<key>.wav`, `<key>.events` (events in order) and `<key>.ssml` (adapted SSML + `\n`) are saved (`:60-64`).

## Outputs

Stdout, one line each (`emit`, `:36-39`):

| When | Line | O3 example |
|---|---|---|
| start, replay | `replaying TTS from <absolute store>` | `replaying TTS from /…/greta/tests/tts` |
| start, record | `recording TTS into <absolute store>` | not observed (needs an Azure key) |
| start | `ready` | after 0.2 s in replay mode |
| event | `viseme <offset ms, 2 decimals> <id>` | `viseme 50.00 0` |
| event | `bookmark <name> <offset ms, 2 decimals>` (name **before** offset, unlike visemes) | `bookmark tm1 50.00` |
| request ok | `done` | after 28 event lines for the first recording |
| request failed | `error <message, newlines replaced by spaces>` (`:149`) | `error replay: no recording 447c19a2e3ca7862 in /…/tests/tts for: I am glad, I have …` |
| bad header | `error bad request: <Python repr of the header bytes>` (`:128`) | `error bad request: b'hello\n'` |

Audio file: in replay, a byte-for-byte copy of the recording (O3: identical); the recordings are WAV files with a
46-byte header (RIFF, an 18-byte `fmt ` chunk: PCM, 1 channel, 16 kHz, 16 bits; then `data`). On error, no audio file
is written (O3). `AzureTTS.java` reads the **whole file, header included**, as PCM (contract `azuretts.md`).

## Timing, state

One request at a time; Java blocks until `done`/`error`. After each Azure request the connection is reopened
(`:150-151`). No state between requests in replay mode except the store.

## Observed by

Every reference test: the audio duration (±0.05 s, header bytes included), the lips (FAP from the visemes) and the
timing of gestures (bookmarks become time markers). `tests/tts/` holds the 16 recordings (48 files).

## Known behaviour kept by the port

- Every `<prosody …>` start tag is replaced by the voice tag: the rate and pitch Greta puts there never reach Azure.
- The audio given to Greta includes the WAV header (through Java).
- A bad header is answered with a Python `repr`, and the request body (if any) is then read as the next header.

## What the Rust worker (`greta-tts`) keeps, adds, drops (for review)

**Keeps**: the stdin protocol, every output line byte for byte (startup lines, `ready`, events replayed verbatim from
the `.events` file, `done`, the two documented `error` texts: missing recording, and bad header with the Python `repr`
of its bytes), the adaptation and the key, the store format and paths (relative to the repository root), the audio
file name rule, `python_log.txt`, exit on end of stdin.

**Differs** (amended 2026-12-20, before implementation): other failures — a size that is not a number, a body that is
not UTF-8, an unreadable file — make the Python worker either crash (the size and the body are read outside its
`try`, `:130-131`) or answer `error <Python repr of the exception>`. The Rust worker answers `error <description>` and
keeps running. `AzureTTS.java` only looks at the `error` prefix (`AzureTTS.java:525-526`), and restarts a crashed worker.
Also (2026-12-20, at implementation): events are parsed and formatted again, which gives back every line of
`tests/tts/` unchanged (tested); a recording holding a line that is neither a viseme nor a bookmark would be
replayed as it is by Python and answered with `error` by Rust (none exists).

**Adds**: a Rust trait for synthesizers, so CereProc (step 4) and Azure plug in later:
`synthesize(adapted SSML, voice) -> (WAV bytes, events)`, events being visemes, bookmarks, and later phonemes;
replay and record wrap any synthesizer with the same store format.

**Drops, for this step**: Azure synthesis itself. Without `GRETA_TTS_REPLAY` the Rust worker answers every request with
an `error` line saying that no synthesizer is available yet (never silence); Greta keeps the Python worker unless told
otherwise (contract `azuretts.md`).

## Driven by the Rust core (step 8, 2026-12-22)

`greta-tts/src/process.rs` is the other end of this protocol, in place of `AzureTTS.java` (`azuretts.md`, "Worker
lifecycle"), for either worker. Same command, folder and environment, one request at a time, a worker that ends is
started again once and asked again. Different from Java:

- **Limits**: 120 s to be ready (the first start may install its packages), 30 s between two lines of an answer. Then
  the worker is ended and the sentence fails; the next one starts it again. Java waits for ever.
- **The audio file** is `output-core-<pid>.wav`, deleted once read: Java's `output0.wav` may be in use next to it.
- **Its error output** is not merged into the answers; it goes where the core's goes. Lines that are no answer are
  logged as `greta-core: worker: <line>`.
- **Ending it** ends all of its process group on Unix, since `uv` starts Python as a program of its own. On Windows only
  `uv` is ended, and Python ends when its input closes (**unverified**).
- A voice name with a space is refused: it would break the header.

Tests: `greta-tts/tests/process.rs`; the Python worker, replaying, gives the core the 17 recorded sentences unchanged
(`the_python_worker_speaks_too`, macOS).

## Open questions / unverified

1. Record mode and Azure mode were not observed (no Azure key here).
2. Does Java ever send several requests without reading the answer (pipelining)? Code read: no (`synthesize` is
   `synchronized` and reads until `done`/`error`).
