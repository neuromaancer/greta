# Contract: ActiveMQ Cancelable FML Receiver

Status: reviewed (2026-12-20, by the maintainer)
Source: `auxiliary/ActiveMQ/src/greta/auxiliary/activemq/semaine/CancelableFMLReceiver.java` (class
`greta.auxiliary.activemq.semaine.CancelableFMLReceiver`), base classes `TextReceiver`, `Receiver`, `WhiteBoard`,
`ActiveMQBase` in the same package; jar `ActiveMQ.jar`, Modular lib `greta_activemq`.
Used by supported configs: `minimal-headless-activemq`, `minimal-visual-activemq`.
Wire conventions and capture C1: `activemq-embedded-broker.md`.

## Role

Greta's input from the bus: turns an FML text message into intentions for the Behavior Planner, and a cancel message
into a stop of everything that request is doing (face, body, lips, audio), followed by a return to a rest pose.

## Inputs

| From | Mechanism | Type / format | Notes |
|---|---|---|---|
| Clients | JMS topic `topic` (default `greta.input.FML`), OpenWire 61616 | `TextMessage`: one FML document | Request id = root `id` attribute, else the `content-id` property, else `"FMLReceiver"` (`:117-118`). A non-text message gives `content == null`; `parseBuffer(null)` then fails inside `Receiver.onMessage`, whose `catch` prints the stack trace (`Receiver.java:101-104`) |
| Clients | JMS topic `cancel_topic` (default `greta.input.cancel`), **its own connection** | `TextMessage`: body = request id (trimmed); if empty, the `content-id` property (`:189-196`) | Own connection so a cancel is not queued behind planning (`:55-56`, `:88`) |

C1, FML as received (STOMP view of the same message): `MESSAGE`, `destination:/topic/greta.input.FML`,
`content-id:cap10`, no `content-length`, body `<?xml version="1.0" encoding="UTF-8"?>\n<fml-apml id="cap10">…`.
Root attributes read: `id`, `composition`, `reaction_type`, `reaction_duration`, `social_attitude`; a child
`<bml id=…>` sets the BML id (`:97-115`).

## Outputs

| To | Mechanism | Type | Notes |
|---|---|---|---|
| Behavior Planner | `IntentionPerformer.performIntentions(intentions, id, mode)`; connector `IntentionEmitterToIntentionPerformer` | `FMLTranslator.FMLToIntentions(fml, cm)` and a `Mode` | `id = IDProvider.createID(requestId)`, `fmlID` = root `id` or `"fml_1"` (`:97`, `:119-120`) |
| Behavior Realizer | `CancelableSignalPerformer.cancelSignalsById(id)`, then `performSignals([rest gesture], cancelId, replace)`; connector `SignalEmitterToSignalPerformer` | | on cancel (`:152-170`) |
| MPEG4 Animatable | `performAudios([empty audio at now], cancelId, replace)`; connector `AudioEmitter To AudioPerformer` | | on cancel (`:171-178`) |

`cancelId = createID("cancel-" + requestId)` (`:160`). Feedback that results, from C1 (request `cap11`, cancelled
1.0 s after its `start`): `stopped` for `cap11`, then `start` and `end` for `cancel-cap11` (0.8 s apart, the rest-pose
blend; 20 BAP frames carry `cancel-cap11`). No `end` for `cap11`.

## Parameters

| Name | Where set | Default | Effect |
|---|---|---|---|
| `host`, `port` | config; `bin/Modular.xml:544-545` | `localhost`, `61616` | broker URL of both connections (`:200-206`) |
| `topic` | config; `:546` | `greta.input.FML` | FML topic |
| `isQueue` | config; `:547` | `false` | queue instead of topic |
| `cancel_topic` | config; `:548` | `greta.input.cancel` | cancel topic |
| `rest_pose` | config; `:549` | `rest=along` | gesture reference played on cancel; empty = none (`:162-167`) |

## Timing and threads

- **One FML at a time.** Planning runs inside the JMS listener call (`:123-129`): the next FML waits until
  `performIntentions` returns (`docs/choix-pont.md`, "Known downside"). C1: FML published → `start` feedback 48 ms
  (replayed TTS).
- A cancel during planning is deferred until planning returns, then applied (`:141-147`, `:130-132`).
- Connection: retried every 700 ms until it succeeds (`ActiveMQBase.java:130-146`); after a transport error the
  connection is rebuilt (`WhiteBoard.java:226-231`).

## State, side effects, randomness

Remembers the last 200 request ids → `ID` objects, because performers compare ids by reference (`:60`, `:70-76`).
An unknown id on the cancel topic only logs a warning (`:137-139`). No files, no randomness.

## Observed by

All 16 reference tests (every FML enters here). Cancellation is not covered by `tests/`;
`clients/python/tests/test_client.py:80-92` only checks what the client sends, against a fake connection. C1 is the
only observation of Greta's side.

## Known bugs (kept by the port)

- A request id containing `stop` or `renew`, `_` or whitespace misbehaves downstream (Realizer special cases,
  `content-id` splitting): enforced only by the Python client (`client.py`, `check_request_id`), not here.
- A non-text FML message fails with a printed stack trace and no log entry (above).

## Open questions / unverified

1. Mode attributes (`composition`, `reaction_*`, `social_attitude`) are not exercised by `tests/fml/`.
2. Cancel of a request that is still planning: code path read, not captured.

## Port

Stage 1 of the Rust core (`rust/crates/greta-core/src/service.rs`, tests `tests/service.rs`, `tests/live.rs`): same
request id rule; FML planned one at a time, in arrival order. Only `blend` is ported: a `composition` of `replace` or
`append` (exact names; Java reads anything else as `blend`, `CompositionType.interpret`) and the other root attributes
are logged and ignored. A document that is not XML, or that stage 1 cannot play, is dropped with a log line and no
feedback; Java drops the first the same way. No reconnection: the core stops when the broker closes the connection.
