# Contract: ActiveMQ Audio Sender

Status: reviewed (2026-12-20, by the maintainer)
Source: `auxiliary/ActiveMQ/src/greta/auxiliary/activemq/semaine/AudioSender.java` (class
`greta.auxiliary.activemq.semaine.AudioSender`); base classes `Sender`, `WhiteBoard`. Jar `ActiveMQ.jar`, Modular lib
`greta_activemq`.
Used by supported configs: `minimal-headless-activemq`.
Wire conventions and capture C1: `activemq-embedded-broker.md`.

## Role

Publishes the audio of each request (the whole utterance, once, as raw PCM) with its format and its start time on
Greta's clock, so that a client can play it in sync with the frames.

## Inputs

| From | Mechanism | Type | Notes |
|---|---|---|---|
| Behavior Realizer | `KeyframePerformer.performKeyframes(keyframes, id[, mode])`; connector `SignalEmitterToKeyFramePerformer` | keyframe list | only `AudioKeyFrame`s with a non-null audio are sent, one message each (`:70-92`); `mode` ignored (`:94-98`) |

## Outputs

JMS `BytesMessage` on topic `topic` (default `audio`): body = `akf.getBuffer()`, raw PCM (`:56-67`, `:89`). STOMP view:
`MESSAGE` **with** `content-length`. Properties (`:75-87`), C1 values (request `cap01`):

| Header | C1 value | Meaning |
|---|---|---|
| `content-id` | `cap01_401` | `ID.toString()` (no millis suffix, unlike FAP/BAP) |
| `datatype` | `AUDIO` | |
| `start at` | `231.41` | start on Greta's clock, **seconds** (double) |
| `channels` | `1` | |
| `encoding` | `PCM_SIGNED` | `AudioFormat.Encoding.toString()` |
| `frame rate` | `16000.0` | |
| `frame size` | `2` | bytes per frame |
| `sample rate` | `16000.0` | |
| `sample size in bits` | `16` | |
| `is big endian` | `false` | |

C1 bodies: 122,446 bytes (`cap01`, 3.83 s), 65,246 (`cap03`), 256,846 (`cap11`, sent whole even though it was cancelled
1 s later). No message for `cap10` (laugh: no audio, `BUILD.md`).

## Parameters

| Name | Where set | Default | Effect |
|---|---|---|---|
| `host`, `port` | config; `bin/Modular.xml:854-855` | `localhost`, `61616` | broker |
| `topic` | config; `:856` | `audio` | |
| `isQueue` | config; `:857` | `false` | |

## Timing and threads

Sent when the Realizer hands the audio keyframe to the performers, before playback: C1 audio message timestamp equals
the `start` feedback's (`cap01`: both 1797771491184), the audio's `start at` 231.41 s vs `feedback-time` 231421 ms.
Clients take frame 0 of a request at `round(start at / 0.04)` (`tests/reference.py`, `capture`).

## State, side effects, randomness

Prints `Audio Start at: <offset/40>` and `Send audio` to stdout (`:61`, `:79`). Silent loss when disconnected
(`Sender.java:98-100`). The PCM itself comes from the TTS (replayed bytes in tests).

## Observed by

`tests/golden/*/audio.json`: total duration (±0.05 s) and the start used as frame origin; the sha256 is stored but not
compared (`tests/reference.py`, `compare`). Not observed: header formatting.

## Known bugs (kept by the port)

A cancelled request's audio message is not withdrawn (playback stop is up to the consumer); stdout prints.

## Open questions / unverified

1. Can one request produce several audio keyframes (several messages)? The code allows it (`:71`); none in C1.
   The Python client sums durations over messages (`tests/reference.py`), so it supports both.

## Port

`greta_bus::messages::encode_audio` gives the captured message back, header for header and byte for byte
(`encoders_round_trip_captured_frames`). One difference for JMS consumers only: a STOMP sender's headers arrive as
String properties, where Java sets `start at`, `sample rate`... as numbers; STOMP clients see the same text. JMS converts
a String property when it is read with `getDoubleProperty`; no consumer of the supported configs reads this topic.
