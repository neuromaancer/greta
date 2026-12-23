# Contract: CereProc

Status: written and ported on 2026-12-23 (step 4); the maintainer's review is open
Source: `auxiliary/TTS/CereProc/src/greta/auxiliary/tts/cereproc/CereProcTTS.java` (class
`greta.auxiliary.tts.cereproc.CereProcTTS`) and `CereProcConstants.java`; jar `bin/Common/Lib/Internal/CereProc.jar`;
Modular lib `greta_cereproc`, module `CereProc` (`bin/Modular.xml:496-497`, `:1310-1314`)
Used by supported configs: `Greta/Advanced/20260731- Greta - Expé Joel_MODIFF_VQ.xml` (and 50 that are not supported)

Line numbers without a file are those of `CereProcTTS.java`.

## Role

The other voice of Greta, beside AzureTTS: local, without a network. The Planner's Temporizer has a speech spoken when
it schedules it (contract `azuretts.md`, "Role"); this module gives it its audio, its phonemes and the times of its
markers, through CereProc's own library.

## What there is of CereProc

| What | Where | Notes |
|---|---|---|
| The library | `bin/Common/Lib/External/cereproc/Win32/`, `Win64/`: `cerevoice_eng.dll`; the folders `macOS`, `Linux32`, `Linux64` are empty | tracked since before the port |
| Its Java side | `bin/Common/Lib/External/cereproc/cerevoice_eng.jar` (`com.cereproc.cerevoice_eng`, made by SWIG) | tracked |
| Voices and licences | `bin/Common/Data/CereProc/<language>-<Name>/` | **never committed** (`.gitignore`); `cerevoice_<Name>_48k_standard.voice`, `…_24k_cerewave.voice`, `<Name>.lic`, and a key and certificates that this module does not use |

- **The DLLs export 136 functions `Java_com_cereproc_cerevoice_1eng_cerevoice_1engJNI_…` and none of the C interface**
  (`CPRCEN_…`); there is no C header in the repository or in the package of 2026-12-23 (`objdump -p`, `nm` on both).
- So this module runs on Windows only, as long as nobody adds the libraries of the other systems.
- The licences of the package end on 2027-01-10 (their field `EXP`).

## Inputs

| From | Mechanism | Type | Notes |
|---|---|---|---|
| Behavior Planner, through `Speech.schedule` | `setSpeech`, `compute(true, true, true)` (`:314`, `:341`) | `Speech` | |
| `bin/Greta.ini:88-89` | read once (`CereProcConstants.java:89-90`) | `CEREPROC_DEPENDENCIES_PATH`, `CEREPROC_VOICES_PATH`, after the folder Greta runs in (`bin/`) | |
| The character's ini, else `default.ini` | `CharacterManager.getValueString` (`:207-208`, `:871-874`) | `CEREPROC_LANG`, `CEREPROC_VOICE`: `fr-FR` and `Suzanne` for Camille | |

## Outputs

| To | Mechanism | Type | Notes |
|---|---|---|---|
| The `Speech` being scheduled | `getAudio()`, `getPhonemes()` | below | |
| Furhat topics | ActiveMQ, `localhost:61616` hard-coded (`:301-302`, `:701-718`) | text and audio | out of scope, as for AzureTTS (plan, Q15) |

## The library: what is called, and when

`System.load` of `<dependencies>/Win64/cerevoice_eng.dll` (`Win32`, `macOS/libcerevoice_eng.dylib`,
`Linux64/libcerevoice_eng.so`, `Linux32`; `:112-177`). Then, by the names of the JNI class:

1. `CPRCEN_engine_new()`.
2. `CPRCEN_engine_load_voice(engine, voice file, "", 0, licence file, "", "", "")`: 0 for no (`CPRC_VOICE_LOAD` is 0,
   asked of the jar). The files are `<voices><language>-<Name>/cerevoice_<Name>_48k_standard.voice` and `<Name>.lic`
   beside it (`:841-866`): never the neural voice.
3. `CPRCEN_engine_open_default_channel(engine)`: 0 for no.
4. `CPRCEN_channel_get_voice_info(engine, channel, key)` for `SAMPLE_RATE`, `LANGUAGE_CODE_ISO`, `COUNTRY_CODE_ISO`;
   the last two joined with `-` are the language of the phoneme table (`:804-810`).
5. For each speech: `CPRCEN_engine_clear_callback(engine, channel)`, then `CPRCEN_engine_channel_speak(engine,
   channel, ssml, length of the SSML in UTF-8, 1)`, whose result holds the transcription and the audio until the next
   one.
6. `CPRC_abuf_trans_sz`, and for each item `CPRC_abuf_get_trans`, `_trans_type` (0 phone, 1 word, 2 mark, 3 error),
   `_trans_start`, `_trans_end` (seconds, `float`), `_trans_name` (`:752-785`).
7. `CPRC_abuf_wav_sz` (samples), `CPRC_abuf_wav(buffer, i)` for each (`:649-679`).

**Which voice.** The character's; if she has none, or it does not load, `en-GB` `Sarah` (`:220-240`). But only the
first ever speaks: the end of `init()` calls `onCharacterChanged()` (`:181`) before the fields are set that say which
voice is loaded, so that the voice is always let go and the character's loaded once more (`:903-918`). Where that does
not work, the way back goes to the voice `null-null`: **with a voice that is missing, every speech is 0.002 s of
zeros**, whether Sarah is there or not. With an empty `CEREPROC_VOICE` the same call ends in a null pointer, and the
module is not made. Both recorded: `missing.tsv`, `unset.tsv` ("Observed by"). If neither voice loads, every later
speech is ignored: no audio, `end` = `start` as it was (`:345-348`).

## What becomes of a speech

- **SSML** (`:375-386`): that of AzureTTS (contract `azuretts.md`; rate and pitch 0.0), but **with** the XML
  declaration in front: `<?xml version="1.0" encoding="UTF-8"?>`, a line break, `<speak …>`. Nothing else is changed:
  `<mark name="…"/>` and `<prosody …>` stay. Its length is told to the engine as that of its UTF-8, while JNI gives it
  "modified UTF-8", where a character beyond U+FFFF takes 6 bytes instead of 4. This does no harm, since the
  serializer writes such characters as their numbers (`&#x1f600;`; recorded).
- **Audio** (`:645-686`): the samples, 16 bit, little endian, one channel, **without a WAV header**, at the rate of
  the voice (48 000 Hz for `_48k_standard`). No samples: 0.002 s of zeros (192 bytes at 48 kHz; `:278-280`,
  `:681-683`). Its duration is whole milliseconds, from the bytes and the rate (`Audio.java:193-198`).
- **Markers** (`:473-553`): start = its value or 0, end = start. A mark whose name begins with `cptk` or `cprc` is the
  engine's own and is skipped. Of the others the names do not count: the n-th sets the n-th marker after `start`, in
  the order of the engine, at start + the mark's start; `end` moves with the latest; more marks than markers are
  dropped. Unlike AzureTTS, the end of the audio sets nothing.
- **Phonemes** (`:554-579`): of each phone, in order, one or two of Greta's, from the table of the voice's language
  (`CereProcConstants.java:99-251`: `fr-FR` 72 phones, `en-GB` 46, `de-DE` 25; `en-US`, in any case, takes `en-GB`'s;
  the others have none, and their phones are dropped). Two share the time equally. A phone that is not in the table is
  Greta's phoneme of that very name (`E1`, `tS`), else `e`. Fewer than 3 phonemes: pauses of `0.1f` are added
  (`:632-640`).
- **Times** go through text: `float` to its decimal form, read as `double` (`:770`, `:777`, `:481-482`).
- An exception on the way is logged; the speech then has no audio (`:745-748`).

## Reactions to an interruption (not ported)

`CPRCEN_engine_channel_interrupt_legacy` cuts, or plans again, the sentence that plays, for a speech whose reaction
type is not `NONE` (`:404-446`, `:485-540`, `:595-625`, `:657-669`). Only `InterruptionManager` sets one
(`core/Interruptions/…/InterruptionManager.java`), and no supported config has a module of `greta_interruptions`
(searched 2026-12-23).

## Timing, threads, state, randomness

Synchronous, on the thread of the Planner; the library is loaded and the voice opened on the thread that builds the
modules. State: one engine, one voice, one channel; the marker counter is set back by each `setSpeech` (`:797-802`).
No random draw of its own; whether the engine always says a sentence the same way is **unverified**.

## Observed by

No golden stream: the references are recorded with Azure (plan, Q7). The port is compared with this very Java module,
both on a **pretend engine**: a library of our own with the same JNI functions and nothing of CereProc in it
(`rust/crates/greta-tts-cereproc-sys/examples/pretend_engine.rs`). It shows that both sides ask the engine the same
and make the same of what it answers; it cannot show what the real engine answers. The recordings of Java are in
`rust/crates/greta-core/tests/fixtures/cereproc/` (`record.sh`, JDK 8; two runs give the same bytes).

## Known bugs (kept)

1. Marks in the text itself (`<mark …/>` typed as text) count as markers, and shift all that follow (recorded:
   `injected`).
2. The German table has no `h` and no `j`. They become Greta's phonemes of these names, for which the lips have no
   data (`c` and `q` have none either): Java's lips would stop with a null pointer, the core refuses the request. No
   German voice is in the package, and none of the phonemes of the three tables is without lips.

## The Rust side

**Loading instead of linking (a change of the plan).** The plan wanted `bindgen` on the C header and the library
linked at build time. There is neither a header nor a C function to link. `greta-tts-cereproc-sys` therefore opens
**the same file as Java**, when the program starts, and calls the same functions as Java. Such a function takes an
"environment", through which it asks Java for the text of a string or a new one; the crate gives it one of its own
(`JNIEnv` of `jni-sys`), which knows these: `GetStringUTFChars`, `ReleaseStringUTFChars`, `GetStringUTFLength`,
`NewStringUTF`, and for errors `FindClass`, `ThrowNew`, `ExceptionClear`, `ExceptionOccurred`, `ExceptionCheck`,
`DeleteLocalRef`. If the library calls any other, the program ends and says which one, by its place in the table.
Consequences: no SDK, no `libclang` and nothing proprietary to build it; what works in Java works from the same
folder; the libraries for macOS and Linux, once somebody has them, go where Java wants them.

**The feature `cereproc`** stays, and is on by default in `greta-core`, since it costs nothing to build. Without it
(`--no-default-features`) nothing of the crate is compiled.

**Who speaks** (`greta-core`):

| `GRETA_TTS` | Speaks |
|---|---|
| not set | as before if `GRETA_TTS_WORKER` or `GRETA_TTS_REPLAY` is set; else CereProc if the library for this system and the voice of the character are there; else Greta's Python worker (Azure) |
| `cereproc` | CereProc; with `GRETA_TTS_REPLAY` its recordings, without the library |
| `azure` | Azure, as before |

A library or voice that is there but does not work ends the program with the reason: it never goes on to Azure, since
that would send the text to a service that was not chosen.

**Where the files are**: where Java looks; or `CEREPROC_SDK_DIR`, the folder with the library itself,
`CEREPROC_VOICE`, a `.voice` file, and `CEREPROC_LICENSE`, each instead of Java's. `CEREPROC_VOICE` is the way to a
neural voice; its sample rate comes from the engine.

**The trait.** A synthesizer says itself which SSML it wants (`Synthesizer::request`). A `Synthesis` of CereProc
begins with the event `voice <language> <rate>`; then come `phone <start> <end> <name>` and `mark <start> <name>`, in
seconds and in the engine's order. The core makes phonemes and times of them.

**Record and replay.** `GRETA_TTS_RECORD=<folder>` with CereProc writes `<key>.wav`, `.events`, `.ssml`, the names and
the kind of key of `tests/tts/`: the key is that of the voice's name, a line break and the SSML. The `.wav` holds what
Greta plays, so it has no header (`ffplay -f s16le -ar 48000 -ch_layout mono <file>`). "The voice's name" is that of
its file, `cerevoice_Suzanne_48k_standard`, so a neural voice has recordings of its own. Recordings hold the speech of
a licensed voice: not to be committed without asking.

**Different from Java:**

1. No answer from the engine for a sentence, or an exception, is an error, as with the other synthesizers: the request
   is not played. Java goes on without audio (exception), or with 0.002 s of zeros if the engine takes the missing
   answer for an empty one.
2. A voice that is missing or does not load is said, and the program does not start; Java is mute. There is no way
   back to Sarah, which does not work in Java either. A character without a voice gets that of `default.ini` (Sarah).
3. Nothing is sent to Furhat; no reaction to interruptions.
4. The voice is that of the character at the start: the core has one character.

## Result (2026-12-23, macOS arm64)

| Compared | Result |
|---|---|
| The 27 speeches of `sentences.xml` and `tests/fml/`, voice `fr-FR` | what the engine hears, times of the markers, phonemes with their durations, format, length, duration and SHA-256 of the audio: the same for the 25 that Java speaks; the 2 on which the engine throws or gives nothing are errors (difference 1) |
| The 11 of `sentences.xml`, voices `en-GB`, `en-US`, `de-DE`, `es-ES` | the same for the 9 that Java speaks, for each voice |
| Every phone of the three tables, and names that none has | in both |
| The program, `GRETA_TTS=cereproc` | FML in; audio at 48 000 Hz, frames and `end` out; the same again from its own recordings, without the library |
| Without the feature | no line of the `-sys` crate, `jni-sys` or `libloading` is compiled |
| The 14 functions | exported by both DLLs, `Win64` and `Win32`, under these names |

Found by it: the core sent emoji to Azure as they are, where Java writes their numbers. Corrected
(`tests/fixtures/ssml/emoji.xml`, contract `azuretts.md`).

## Open questions / unverified

1. **The real engine has not been run from Rust, nor from Java here**: there is only the library for Windows, and this
   port is made on a Mac. To be done on Windows, where two commands compare both sides on the real engine:
   `docs/rust-port/step-4-by-hand.md`.
2. Which functions of the environment the real library calls: assumed from how SWIG writes such libraries. A missing
   one is named when it is called.
3. The language that the engine reports for each voice (`fr-FR` expected): with any other spelling the phonemes are
   dropped, in Java too.
4. The proprietary DLLs and the jar have been in this public repository since before the port. Whether they may be is
   for the maintainer to say; nothing was changed.
