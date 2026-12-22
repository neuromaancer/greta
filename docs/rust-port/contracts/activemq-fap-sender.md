# Contract: ActiveMQ FAP Sender

Status: reviewed (2026-12-20, by the maintainer)
Source: `auxiliary/ActiveMQ/src/greta/auxiliary/activemq/semaine/FAPSender.java` (class
`greta.auxiliary.activemq.semaine.FAPSender`), with `FapCommander.java`; base classes `TextSender`, `Sender`,
`WhiteBoard`; frame text from `core/Util/src/greta/core/util/animationparameters/AnimationParametersFrame.java`.
Jar `ActiveMQ.jar`, Modular lib `greta_activemq`.
Used by supported configs: `minimal-headless-activemq`.
Wire conventions and capture C1: `activemq-embedded-broker.md`.

## Role

Publishes every face frame (MPEG-4 FAP) that reaches it, as text, one message per frame; and, through a second
connection, two "SEMAINE" command messages around each frame.

## Inputs

| From | Mechanism | Type | Notes |
|---|---|---|---|
| Lip Blender | `FAPFramePerformer.performFAPFrame(s)`; connector `FAPFrameEmitterToFAPFramePerformer` | `FAPFrame` list and the request `ID` | single frame → list of one (`:64-69`) |

## Outputs

**1. Frames** — JMS `TextMessage` on topic `topic` (default `semaine.data.synthesis.lowlevel.video.FAP`).

Body = `"\n"` + for each frame (`FAPSender.java:76`, `:81-91`; `AnimationParametersFrame.java:113-129`):
- a mask line: for parameters `1 … N-1` of the frame, `"1 "` if set, else `"0 "`, then `"\n"`;
- a value line: the frame number, `" "`, then each set parameter's integer value followed by `" "`, then `"\n"`.

C1: always **one frame per message** (361 of 361); FAP mask lines have **69** entries (parameters 1–69, so 70 slots
with the unused slot 0, as `tests/golden/*/faps.npz` masks: shape `(n, 70)`). Example (C1, request `cap01`):

```
\n
0 0 1 1 1 1 1 1 1 1 1 1 1 0 0 1 1 0 0 0 1 1 0 0 0 0 … (69 entries) \n
5786 15 -11 -93 -27 -27 -8 -8 -90 -90 0 0 0 0 39 39 -26 -26 63 63 … \n
```

Properties (headers), C1:

| Header | Value | Source |
|---|---|---|
| `content-id` | `requestId.toString()` + `System.currentTimeMillis()`, no separator: `cap01_401` + `1797771491220` → `cap01_4011797771491220` | `:57`; `ID.toString()` = `source + "_" + number` (`core/Util/.../id/ID.java:99-101`) |
| `usertime`, `content-creation-time` | wall-clock epoch ms | `:94-95` |
| `datatype` | `FAP` | `:49` |
| `content-type` | `utterance` | `:48` |
| `source` | `Greta` | `:50` |
| `event` | `single` | `:51` |

Clients recover the request id as the part before the first `_` (`clients/python/greta_client/messages.py`,
`request_id_of`).

**2. Commands** — JMS `TextMessage`s on `semaine.data.synthesis.lowlevel.command`, from a `FapCommander` built with
the **default** URL and topic (`FAPSender.java:37`; `FapCommander.java:32-36`), whatever this module's parameters:
before the frame, body `HASAUDIO 0\nHASFAP 1\nHASBAP 0\n` with `datatype:dataInfo`; after it,
`STARTAT 0\nLIFETIME 10000\nPRIORITY 1\n` with `datatype:playCommand`; same `content-id` as the frame, wall-clock
`usertime` (`FapCommander.java:45-59`). C1: 361 `dataInfo` and, with the BAP Sender's, 584 `playCommand`. No
consumer in the supported configs (**unverified** for external tools).

## Parameters

| Name | Where set | Default | Effect |
|---|---|---|---|
| `host`, `port` | config; `bin/Modular.xml:686-687` | `localhost`, `61616` | broker of the frames (not of the commands) |
| `topic` | config; `:688` | `semaine.data.synthesis.lowlevel.video.FAP` | frame topic |
| `isQueue` | config; `:689` | `false` | |

## Timing and threads

- Sent when the Lip Blender delivers the frame, i.e. when it is played (frames are 40 ms apart, 25 fps). C1: frame
  numbers mostly consecutive, gaps of 2 in ≈ 8 % of steps (`tolerances.toml`: the Lip Blender emits on a clock tick).
- Asynchronous, non-persistent send (`WhiteBoard.java:199`, `Sender.java:52`).
- **Ordering between a frame and its commands is not guaranteed** (two connections). C1: `dataInfo`, frame,
  `playCommand` in that order for most frames, not all.
- After the speech, resting-face frames keep coming, with the **previous request's id**, until the next request
  (C1: `cap01` frames up to 5931 although its `end` came at 235.737 s ≈ frame 5893; the first frames of the capture
  carry the id of the last reference-test request).

## State, side effects, randomness

- Prints `FAP start: <n>` and the whole frame text to stdout for every message (`:83`, `:89`): most of `greta.log`.
- `semaineMap` is one shared mutable map reused for every send (`:36`, `:57`, `:96`).
- An empty frame list throws in `getFrames` (`frames.get(0)`, `:83`).
- `Sender.send` swallows every exception (`Sender.java:98-100`): a frame sent while disconnected is lost silently.

## Observed by

`tests/golden/*/faps.npz` (16 FML): frames relative to the audio start, compared during speech only, eyeballs
(FAP 23–26) ignored (`tests/tolerances.toml`). Not observed: headers other than `content-id`, the command topic,
idle frames between requests.

## Rust core, stage 3: result

`greta_bus::messages::encode_fap` writes the same headers and body; the core publishes on
`greta.shadow.semaine.data.synthesis.lowlevel.video.FAP`. Channels and values were compared with Java's messages for 75
requests on 2026-12-22 (`lip-blender.md`, "Rust core, stage 3: result"). The SEMAINE commands around the frames and the
dump on standard output are not ported.

## Known bugs (kept by the port)

The commander ignores the module's host/port; wall-clock `usertime` (the BAP Sender uses Greta's clock); the stdout
dump; silent loss when disconnected.

## Open questions / unverified

1. Does anything consume `semaine.data.synthesis.lowlevel.command` today? If not, may the Rust sender omit it?
2. Should the Rust port keep the stdout dump (log volume, timing)?
