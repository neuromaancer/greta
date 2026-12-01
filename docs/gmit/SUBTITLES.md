# Transcript subtitles and MP4 export

The transcript supplies the exact subtitle text. Display names are
**Facilitator**, **A**, and **B**; internal actor IDs remain unchanged.
No ASR, translation, paraphrasing, or additional model call is involved.

## Record the animated scene

To record a study clip, run the following in Windows PowerShell after deployment.
Supply the absolute paths to the replay and the Windows Python interpreter
with the Azure Speech SDK installed:

```powershell
& 'C:\Users\alafate abulimiti\research\workspace\greta_2.1\bin\GMIT\Start-GMIT.ps1' `
  -Replay 'C:\absolute\path\to\replay.xml' `
  -AzurePython 'C:\absolute\path\to\azure-venv\Scripts\python.exe' `
  -MeaningMiner -RecordVideo -Muted `
  -JavaHome 'C:\Program Files\Java\jdk1.8.0_111' `
  -StartDelaySeconds 15 -TurnGapSeconds 3 -EndHoldSeconds 10
```

`-MeaningMiner` enables the three actors' semantic gestures. Listener gaze and
seeded exclusive nods retain their current defaults; a subtitle option does not
enable gestures. `-Muted` suppresses physical speaker output during recording
while retaining synthesis, lip animation, audio scheduling and WAV output.
The finished movie includes those WAVs as audible audio. Omit `-Muted` to hear
the live run as well. Do not use the retired MODIFF launcher.

`-RecordVideo` captures the actual Ogre scene without subtitles by default. It
suppresses the separate Java caption window, so the exported study video contains
only the scene and audio. The run still exports `subtitles.srt` and
`subtitles.json` as transcript timing metadata. Add `-BurnSubtitles` when a
review copy requires captions drawn permanently into the frames. Recording still
opens Greta while it renders; it is not a headless renderer. Keep the run
directory, including its WAV, image and JSON files, until encoding finishes.
Cancellation/failure leaves partial evidence.

For an on-screen replay without a caption window, add `-HideSubtitles`. This
does not remove transcript timing metadata or affect speech scheduling.

Add `-FullHD` to `-RecordVideo` to render the scene at
1920 × 1080 directly from the Ogre camera. Without it, the default recording
size is 920 × 576. Full HD writes uncompressed RGB (binary PPM) frames to
keep compression off the playback thread. Each frame uses about 6.2 MB.
Allow up to 9.4 GB per minute captured at 25 fps, plus diagnostics. The
ordinary recorder uses PNG. Both produce an H.264/AAC MP4 with the same export
command. `-BurnSubtitles` controls whether the recorded pixels include captions.

For a controlled comparison against an earlier Jenny recording, use
`-AzureReplayFrom <absolute prior run directory>` in place of `-AzurePython`.
This reuses patient B's recorded WAV, visemes and bookmarks after checking
the complete generated SSML for each B turn against the saved input.
A changed utterance or bookmark sequence stops the replay. The other two
voices use their regular CereProc synthesis paths.

For study stimuli and observer pilots, select one of these two Jenny paths for
patient B on every recording. A plain replay uses the local CereProc voice for
B. Confirm the Jenny synthesis or cache log for each B utterance and check its
visemes and bookmarks before selecting the final clip on the audio timeline.

Without `-RecordVideo`, ordinary `-Replay`/`-GroupMI` uses a separate owned
desktop subtitle overlay and still exports SRT/JSON. That overlay is not part of
Ogre's image. Use movie recording for embedded subtitles. Import other transcript
formats first as described in [REPLAY.md](REPLAY.md).

## Encode the MP4

The launcher prints a unique runtime run directory. After it exits successfully,
use that directory in a WSL terminal:

```sh
cd '/mnt/c/Users/alafate abulimiti/research/workspace/greta'
PYTHONDONTWRITEBYTECODE=1 python3 -m integrations.gmit.export_video \
  --run-dir '/mnt/c/Users/alafate abulimiti/research/workspace/greta_2.1/bin/GMIT/local/replay-YYYYMMDD-HHMMSS-mmm' \
  --ffmpeg /home/linuxbrew/.linuxbrew/bin/ffmpeg \
  --ffprobe /home/linuxbrew/.linuxbrew/bin/ffprobe
```

The two executable paths above are the existing local installation. Elsewhere,
install FFmpeg/FFprobe with H.264 and AAC support and supply their actual paths
or place them on `PATH`. The encoder itself uses Python's standard library.

To retain the three-person wide shot throughout a paced demo, add
`--turn-gap-ms 600 --lead-ms 1000 --end-hold-ms 2625` to the export command.
Allow at least that much recorded footage after the last utterance.
Use `--subtitle-output /absolute/path/demo.srt` for a sidecar on the same
edited timeline, in the movie's directory. The encoder uses the full native camera frame at speaker
changes. Speech keeps its recorded speed and the edit retimes silent handoffs.

The seven-turn wide demo (`replay-20261119-122204-266`) exported at
1920×1080 with six 600 ms gaps. A frame-by-frame check of the table and
chairs detected the previous speaker cutaways and found the fixed framing
throughout all 1,529 frames of this export. The seven scheduled utterance
WAVs and the subtitle cue times matched the previous sparse demo.
It creates `playback.mp4` and `video-export-receipt.json` in that run directory,
refuses to overwrite output, and checks the encoded streams before publication.
`--output /absolute/path/movie.mp4` selects another unused output filename.
Completed captures are required by default; `--allow-partial` is an explicit
diagnostic option and retains partial status in the receipt.

## Timing and evidence

`subtitles.srt` is UTF-8, with first cue at zero corresponding to the first Greta
`Audio.start` after synthesis. Later cues preserve the actual scheduled gaps.
The MP4 starts at that same origin and mixes each WAV at its scheduled offset.
Initial loading/countdown is omitted. These are Greta scheduling timestamps,
not sound-device latency measurements; no word timestamps are invented.

`subtitles.json` preserves raw original text and actor/event/source-turn/chunk
links, absolute Greta Timer bounds, relative cue bounds, and timing origin.
SRT/display whitespace is normalized; literal SRT markup is escaped. The sidecar
records `scheduled_audio_only: true` and
`physical_audio_completion_observed: false`. Both subtitle and capture status
remain partial until playback and cleanup succeed; paired finalization failure
downgrades both. A scheduled final cue alone does not establish completion.

`video-frames.json` records actual captured-frame times, dimensions, audio/WAV
mapping, and completion status. The encoder validates local paths, dimensions,
cue/audio correspondence and WAV durations. It uses the captured time gaps,
H.264/yuv420p video, AAC audio and fast-start metadata. Its 25 fps output may
duplicate frames when capture is slower. PNG readback/encoding adds overhead;
this is not a real-time 25 fps guarantee or a new collision guarantee.

The existing MeaningMiner fail-closed return limitation remains documented in
[GROUP_MI.md](GROUP_MI.md#listener-nod-visibility-2026-11-09). A successful bounded
recording does not establish repeatable completion for every transcript.

## Deployment and recovery

The current Full HD deployment contains twenty allowlisted files. In the
November 9 subtitle rollout the list grew to eighteen. Its new `bin/GMIT/ReplaySubtitles.java` and
`bin/GMIT/ReplayVideo.java`, and updated `SmokeProbe.java`/`Start-GMIT.ps1`, map to
the same relative runtime paths. Tests and NetBeans launcher source stay in
the development checkout. Existing JARs, resources, voices and checkpoints are
retained. No private output is committed.

The November 9 deployment receipts, in deployment order, are:

1. `deploy-20261109T124407890315Z/receipt.json` (subtitle helper, seventeen files).
2. `deploy-20261109T131940033814Z/receipt.json` (video helper, eighteen files).
3. `deploy-20261109T132808309776Z/receipt.json` (record-mode startup and finalization).
4. `deploy-20261109T133051063037Z/receipt.json` (capture frames during end hold).

To restore the preceding runtime state, use
`integrations/gmit/deploy.py --runtime <absolute runtime root> --rollback
<absolute receipt path>` for this session's receipts in reverse order. The tool
checks deployed hashes and preserves subsequent edits. A helper with no original
is removed only if its deployed hash still matches. Keep a matching source/IDE
launcher when using the older runtime.

## Verification

Windows JDK 8 compilation, headless subtitle/video tests and PowerShell syntax
checks passed. Tests cover first-audio origin, gaps, raw text, Unicode/markup,
caption pixels, frame cadence, backwards time, output overwrite refusal and
paired partial status on finalization failure. Encoder tests use real synthetic
PNG/WAV inputs and FFmpeg, including timing, audio level, path quoting and
concurrent output protection. Native movie acceptance is recorded separately
from these tests and scheduled callbacks.

The real migrated Pure episode's native recording
`replay-20261109-142842-574` completed four F-A-B-F turns with MeaningMiner and
hand safety enabled, four selected semantic gestures across all three actors,
four audio schedules and four subtitle cues. It recorded exclusive ten-degree
nods for the facilitator and patient A. Its `playback.mp4` contains H.264
920 x 576 video (38.960 s), AAC audio (38.964 s), and a 38.964 s container. The
encoded duration matches the Greta schedule within one output frame. Root
decoded a frame from the MP4 and confirmed the visible caption and gesture.
On 2026-11-09, the user watched this movie and confirmed that its subtitles,
audio, gestures and listener nods were all correct (translated feedback).
This acceptance applies to the recorded movie, not the later end-hold capture
follow-up or every possible transcript.

The encoder's initial real-capture check caught a short CFR output. Explicit
`fps=25` conversion now duplicates measured VFR frames correctly. The capture
contains 339 frames: measured intervals were 78 ms minimum, 115.086 ms mean,
and 1,134 ms maximum. It therefore has visible cadence limitations even though
the encoded stream is 25 fps. Recording this run used the preceding deployed
source, which holds the final image over the last one-second end hold. The
final deployment also captures end-hold frames; that small follow-up passed
compilation but has not had another native visual run. No collision or gaze
behavior was changed by this extension. The earlier failed record-mode startup
dereferenced its intentionally absent caption dialog; its null guard is fixed.

All eighteen source/runtime hashes matched in that November 9 run. Seven preserved runtime
scratch files and all sixty-seven pre-existing runtime Git-status entries were
unchanged after execution. The private GMIT worklog hash was unchanged. Movie,
PNG/WAV data, private assets and all receipts remain ignored local artifacts.
