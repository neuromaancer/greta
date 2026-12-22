# Contract: ActiveMQ BAP Sender

Status: reviewed (2026-12-20, by the maintainer)
Source: `auxiliary/ActiveMQ/src/greta/auxiliary/activemq/semaine/BAPSender.java` (class
`greta.auxiliary.activemq.semaine.BAPSender`), with `BapCommander.java`; base classes `TextSender`, `Sender`,
`WhiteBoard`; frame text from `core/Util/src/greta/core/util/animationparameters/AnimationParametersFrame.java`.
Jar `ActiveMQ.jar`, Modular lib `greta_activemq`.
Used by supported configs: `minimal-headless-activemq`.
Wire conventions and capture C1: `activemq-embedded-broker.md`. Same structure as `activemq-fap-sender.md`; only
the differences are detailed here.

## Role

Publishes every body frame (MPEG-4 BAP) that reaches it, as text, one message per frame, plus the two command
messages around each frame.

## Inputs

| From | Mechanism | Type | Notes |
|---|---|---|---|
| Animation Keyframe Performer | `BAPFramePerformer.performBAPFrames`; connector `BAPFrameEmitterToBAPFramePerformer` | `BAPFrame` list and the request `ID` | |

## Outputs

**1. Frames** — JMS `TextMessage` on topic `topic` (default `BAP`). Body = `"\n"` + the frames in the same text
format as the FAP Sender (`BAPSender.java:66`, `:73-79`). C1: one frame per message (223 of 223); BAP mask lines have
**295** entries (296 slots with slot 0, as `tests/golden/*/baps.npz` masks: shape `(n, 296)`). Example (C1, `cap03`):

```
\n
0 0 0 … 0 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 0 0 … (295 entries) \n
5934 -62163 -13451 38210 -8207 -31606 -105 -84341 0 0 0 -23844 0 -23844 0 63308 … \n
```

Headers as the FAP Sender (`content-id` = `requestId.toString()` + wall-clock millis, `datatype:BAP`,
`content-type:utterance`, `source:Greta`, `event:single`, `content-creation-time` wall-clock), **except `usertime`,
which is Greta's clock** in ms (`Timer.getTimeMillis()`, `BAPSender.java:82`). C1: `usertime:237371` while
`content-creation-time:1797771497134`.

**2. Commands** — as the FAP Sender's, from a `BapCommander` with the default URL and topic
`semaine.data.synthesis.lowlevel.command` (`BAPSender.java:37`, `BapCommander.java:32-36`); `dataInfo` body
`HASAUDIO 0\nHASFAP 0\nHASBAP 1\n` (`BapCommander.java:50`). C1: 223 `dataInfo`.

## Parameters

| Name | Where set | Default | Effect |
|---|---|---|---|
| `host`, `port` | config; `bin/Modular.xml:676-677` | `localhost`, `61616` | broker of the frames (not of the commands) |
| `topic` | config; `:678` | `BAP` | frame topic |
| `isQueue` | config; `:679` | `false` | |

## Timing and threads

Sent when the performer delivers the frame (25 fps). C1: frame numbers strictly consecutive within a request (no
gaps), the first one at the audio start (`cap01`: audio `start at` 231.41 s, first BAP frame 5785 = 231.40 s).
A request without speech still gets frames (`cap10`, laugh: 2 frames). After a cancel, the rest-pose blend comes with
the `cancel-<id>` request id (`cancel-cap11`: 20 frames). Asynchronous, non-persistent; ordering with the commands
not guaranteed.

## State, side effects, randomness

Shared mutable `semaineMap` (`:36`, `:56`, `:84`); silent loss when disconnected (`Sender.java:98-100`). No stdout
dump, unlike the FAP Sender. Values come from body animation, upstream of this module; on this path it draws nothing at
random (*corrected 2026-12-22*, `animation-keyframe-performer.md`).

## Observed by

`tests/golden/*/baps.npz` (16 FML): frame numbers and values (±3000, ±1 frame, ≤ 10 % of frames off per channel, frame
count ±2; `tests/tolerances.toml`). Not observed: the masks, which the goldens hold but `tests/reference.py` does not
compare (*corrected 2026-12-22*), headers other than `content-id`, the commands.

## Known bugs (kept by the port)

`usertime` uses a different clock from the FAP Sender's; the commander ignores the module's host/port; silent loss.

## Rust core, stage 2: result

`greta_bus::messages::encode_bap` writes the same headers and body; the core publishes on `greta.shadow.BAP`. Masks and
values were compared with Java's messages for 80 requests on 2026-12-22 (`animation-keyframe-performer.md`, "Rust core,
stage 2: result"). The SEMAINE commands around the frames are not sent: nothing known reads them.

## Open questions / unverified

Same two questions as the FAP Sender (consumers of the command topic; whether the Rust port must emit it).
