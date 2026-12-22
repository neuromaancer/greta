# Contract: ActiveMQ BML Callbacks Sender

Status: reviewed (2026-12-20, by the maintainer)
Source: `auxiliary/ActiveMQ/src/greta/auxiliary/activemq/semaine/BMLCallbacksSender.java` (class
`greta.auxiliary.activemq.semaine.BMLCallbacksSender`); base classes `TextSender`, `Sender`, `WhiteBoard`. Jar
`ActiveMQ.jar`, Modular lib `greta_activemq`. Callback types produced by
`core/BehaviorRealizer/src/greta/core/behaviorrealizer/CallbackSender.java`.
Used by supported configs: `minimal-headless-activemq`, `minimal-visual-activemq`.
Wire conventions and capture C1: `activemq-embedded-broker.md`.

## Role

Tells clients when a request starts, ends or is stopped. Turn taking and every client wait (`GretaClient.wait`,
`tests/wait_greta.py`, the reference tests) depend on it.

## Inputs

| From | Mechanism | Type | Notes |
|---|---|---|---|
| Behavior Realizer | `CallbackPerformer.performCallback(callback)`; connector `addFeedbackInput` (`bin/Modular.xml:1725-1729`) | `Callback`: type, animation `ID`, time (s) | |

## Outputs

JMS `TextMessage` on topic `topic` (default `greta.output.feedback.BML`), **empty body** (`:50`; C1: 10 of 10 bodies
empty, no `content-length`). Properties (`:47-49`):

| Header | Value | C1 example |
|---|---|---|
| `feedback-type` | `callback.type()`: `start`, `end`, `stopped` seen in C1; the Realizer can also send `dead` (`CallbackSender.java:89`, `:157`), not seen | `start` |
| `feedback-id` | `callback.animId().getSource()`: the request id without the `_<n>` suffix | `cap01` |
| `feedback-time` | `(long)(callback.time() * 1000)`: Greta's clock, ms | `231421` |

C1 sequences: `cap01` start 231421 → end 235737; `cap10` (laugh) start and end both at 241351; `cap11` start 242911 →
`stopped` 243934 (cancel) → `cancel-cap11` start 243934 → end 244730.

## Parameters

| Name | Where set | Default | Effect |
|---|---|---|---|
| `host`, `port` | config; `bin/Modular.xml:1045-1046` | `localhost`, `61616` | broker |
| `topic` | config; `:1047` | `greta.output.feedback.BML` | |
| `isQueue` | config; `:1048` | `false` | |

## Timing and threads

Sent from the Realizer's callback thread as each callback happens. `start` comes with the audio message (same
`timestamp` in C1); `end` when the Realizer's last keyframe time is reached (`docs/determinisme-headless.md`, gaze bug).

## State, side effects, randomness

One shared mutable `propertiesMap` for every send (`:32`, `:47-50`). Silent loss when disconnected
(`Sender.java:98-100`): a lost `end` leaves a client waiting until its timeout.

## Observed by

Every reference test waits for `end`/`stopped` (`tests/reference.py`, `capture`: `greta.wait`); a missing `end` is a
`timeout` and fails the test (`end` is compared with the reference's). `feedback-time` values are not compared.

## Known bugs (kept by the port)

- **Fixed 2026-12-20 (commit `a9cb6125`, contract `behavior-realizer-callbacks.md`)**: a zero-length request
  could get `dead` instead of `start` and `end` (found 2026-12-20, root cause established without changing Java). A `<laugh>` produces no audio and no animation, so its request starts and ends at the same
  time. The Realizer computes that time, sends the keyframes to the performers, and only then registers the request
  (`Realizer.java:230`, `:241`). If Greta's clock has moved on in between, `CallbackSender.addAnimation` finds
  `now > end` and sends **`dead`** (`CallbackSender.java:81-95`); otherwise the request waits in the pending list and
  the callback thread sends `start` then `end`. Clients wait for `end`/`stopped` only (`greta_client`,
  `tests/reference.py`, `greta_bus::capture::Recording`), so they time out. Observed: 09 then 10, 10 rounds, the
  laugh timed out in 3/10, 3/10 and 6/10 rounds (Rust worker, Python worker, `run.sh`); recording every feedback
  message showed `dead` and nothing else for exactly the timed-out requests, sent when the laugh was realized
  (2.03 s after the previous `end`), `feedback-time` = the laugh's start. The reference `10-rire` (end `end`) fails
  when the race goes that way.

`dead` callbacks are forwarded as they are; clients ignore types other than `start`/`end`/`stopped`/`dead`
(**unverified** for clients other than `greta_client`).

## Open questions / unverified

1. When does the Realizer send `dead`? Not reached by `tests/fml/` or C1.
