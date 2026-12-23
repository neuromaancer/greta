# Contract: STOMP broker without Java

Status: reviewed (2026-12-22, by the maintainer; every proposal accepted)
Replaces, on the headless path, the ActiveMQ Embedded Broker (`activemq-embedded-broker.md`:
`auxiliary/ActiveMQ/src/greta/auxiliary/activemq/EmbeddedBroker.java`, ActiveMQ 5.15.10). Plan: step 8, Q4.
The rest of the path: `headless-core-switch.md`.

**Capture C2** (cited below): 2026-12-22, macOS 27.3 arm64, Corretto 8u514, `minimal-headless-activemq` with replayed
TTS. `rust/crates/greta-bus/scripts/probe_broker.py` questioned the broker in raw STOMP; its 155 answers are in
`../data/broker-activemq-2026-12-22.tsv`. A second run right after gave the same answers, except for the lines marked
`~`, which are times.

## Role

Clients and the core meet on one TCP port: a client sends its FML and its cancels to a topic, the core sends frames,
audio and feedback to others, and every subscriber of a topic gets each message. The broker carries no Greta logic.

## Who uses the broker, and how

| Client | Protocol | What it needs |
|---|---|---|
| Python client (`clients/python/greta_client/client.py:96-114`, `stomp.py` 9.0.0), so also `tests/` and the measuring scripts | STOMP 1.1. Seen on the wire: `STOMP` with `accept-version:1.1` and no `host`; `SUBSCRIBE` with `ack:auto`, `id` 0 to 3 and no receipt; `SEND` without `content-length`; `DISCONNECT` with a `receipt` | 4 topics to read, 2 to write |
| `greta-bus`, so `greta-core`, `greta-capture` and `greta-launcher --wait` (`rust/crates/greta-bus/src/client.rs:48-100`, `async-stomp` 0.7.0) | STOMP 1.2. Seen on the wire: `CONNECT` with `accept-version:1.2`, `host:localhost`; `SUBSCRIBE` with `id` and no `ack`, and since 2026-12-23 a `receipt`, for which it waits before it counts as connected; `content-length` on audio only | the same topics |
| Renderer (step 5, not written) | none: through a WebSocket bridge in `greta-bus` (plan §4, "Renderer") | |
| Greta's Java modules | OpenWire, port 61616 | only next to a Java Greta, which brings its own broker |
| Furhat application (`bin/Common/Data/GretaMimic/src/main/kotlin/furhatos/app/gretamimic/activemq/test_au_receiv.kt:6`) | OpenWire, port 61616 | outside the headless core (plan Q15) |
| NVBG (`core/Signals/src/greta/core/signals/VHMSG.java:685-695`) | OpenWire, port 61616 | off in the supported configs (`behavior-planner.md`) |

No client uses wildcards, queues, transactions, acknowledgements or heart-beats: `stomp.py` asks for none
(`StompConnection11`, `heartbeats=(0, 0)`), and neither does `greta-bus`. None reads the headers `timestamp`,
`priority` or `expires` (searched in `clients/`, `tests/` and `rust/crates/`).

## What ActiveMQ does (C2)

- **Versions**: 1.0, 1.1 and 1.2, the highest of those offered; 1.0 when none is. A missing `host` and any login are
  accepted. 1.3 alone gets an `ERROR` and the end of the connection.
- **A message** reaches every subscription of its topic, the sender's own included, with the sender's headers. Of a
  header given twice, the first counts. The sender's `message-id` and `timestamp` are replaced. `content-length` is
  there if the sender gave one, and only then; a body with a NUL needs it.
- **Header escapes** (`\c`, `\n`, `\\`) are undone and made again for 1.1 and 1.2. A 1.0 subscriber gets them undone, so
  a line break in a value cuts its frame's headers in two.
- **Nothing is kept**: a message sent before a subscription is not delivered to it.
- **Order**: 2 writers, 4,000 messages, 3 readers: each got all of them, in the same order.
- **Size**: a body of 64 MiB passes.
- **A reader that stops reading holds up nobody**: 40,000 messages of 1 kB in 2.8 s, the writer never waited more than
  25 ms, the other reader got all of them, and so did the stalled one afterwards. ActiveMQ's limit was not reached:
  **unverified** what happens there.
- **Delay** from one client to another, 600 messages of the size of a face frame: median 0.5 ms, 99 % within 1.6 ms.
- **Heart-beats** are honoured: a client that asked for 1 s gets a line break every second, and one that promised 1 s
  and stays silent is cut off after 2 s.
- **Errors** are `ERROR` frames with a `message` header and a Java stack trace as body. The connection goes on after
  most of them, and ends after an unknown command or a wrong `content-length`.
- **An FML sent with `content-length` is not played**, without any feedback; the same without it is. This confirms the
  rule of `client.py:103`, left unverified by C1.
- **The `NoClassDefFoundError` of C1** comes from ActiveMQ's own advisory topics: a subscription to
  `ActiveMQ.Advisory.>` gives 5 errors and no message, one to `probe.none.>` none (separate check, same session).

## Port

A small STOMP broker in Rust: a module of `greta-bus`, run inside `greta-core` on a thread of its own, so that nothing
the core does delays a message. No new dependency: `tokio`, `tokio-util` and `bytes` are already in the workspace.

Why not an existing one: the only STOMP server on crates.io, `romp` 0.5.2, was last published in April 2020 (checked on
2026-12-22). A separate ActiveMQ, Artemis or RabbitMQ would have to be installed and started next to Greta, the first
two on Java. What the clients above need is a small part of STOMP.

### Kept: what clients see

| | Rule |
|---|---|
| K1 | STOMP 1.1 and 1.2, `CONNECT` or `STOMP`; the highest version offered; `host` optional, login ignored |
| K2 | `CONNECTED` with `version`, `session`, `server` and `heart-beat:0,0` |
| K3 | A `SEND` to `/topic/<name>` gives a `MESSAGE` to each subscription of exactly this name, the sender's own included |
| K4 | The `MESSAGE` has `destination`, `subscription`, a `message-id` of its own, and the sender's other headers in their order, escaped as the version asks; of a header given twice, the first |
| K5 | `content-length` in the `MESSAGE` if and only if the `SEND` had it; the body byte for byte |
| K6 | All subscribers see the messages of a topic in one order, and those of one sender in the order sent, across topics too (a cancel never overtakes its request) |
| K7 | A `receipt` on any frame is answered with a `RECEIPT`, once the frame has had its effect |
| K8 | Nothing is stored: a subscription gets what is sent after it |
| K9 | A body of up to 64 MiB |
| K10 | A client that stops reading, or whose connection breaks, holds up nobody |

### Changed

| | ActiveMQ | Rust broker | Why |
|---|---|---|---|
| B1 | listens on all interfaces, without a password | on this machine only (`127.0.0.1` and `::1`), unless told otherwise with `--listen` | today anyone on the network can make the agent speak and hear it |
| B2 | a busy port is a line in Greta's log window; Greta runs on without a broker (`EmbeddedBroker.java:53-55`) | the core does not start, and says which port is taken | two Gretas at once double every message |
| B3 | keeps everything for a stalled client | cuts it off, with a log line, when more than 64 MiB wait for it | the memory of the core must not grow without end. The core sends 11 kB/s when idle (measured): over an hour and a half of silence |
| B4 | most errors leave the connection open | every `ERROR` ends the connection, as STOMP 1.2 demands | a client in error is noticed at once |
| B5 | the body of an `ERROR` is a Java stack trace | one sentence in `message`, no body | |
| B6 | beats when asked | answers `heart-beat:0,0` to any wish: it does not beat, and expects no beat | allowed by the protocol; nobody asks for it |
| B7 | accepts without a word what gives nothing, or something else than expected | refuses it with an `ERROR` that names it: a wildcard, a queue or a name without `/topic/`, several destinations with a comma, an `ack` other than `auto`, an `id` used twice, a header line without a colon, an undefined escape, `ACK`, `NACK`, `BEGIN`, `COMMIT`, `ABORT` | nobody uses them, and a silent difference would be hard to find |
| B8 | adds `timestamp`, `priority`, `expires` | does not | nobody reads them |

A connection must begin with `CONNECT` or `STOMP`; anything else is answered with an `ERROR` and closed, so a web page
that posts to the port gets nowhere. The command and headers of a frame may take 64 KiB.

### Dropped

- **OpenWire (61616)**: the Java modules and the Furhat application cannot use the Rust broker. A Java Greta keeps
  its own; the two do not run at the same time (both want 61613).
- **STOMP 1.0**, queues, wildcards, transactions, acknowledgements, advisories, storage.

## Parameters

| Name | Default | Effect |
|---|---|---|
| `--port` | 61613 | STOMP port |
| `--listen` | this machine | address to listen on, e.g. `0.0.0.0` for clients on other machines |

## Timing and threads

One thread, apart from the core's. The port opens last, when the core can answer: an open port then means a ready core.
(With Java it opens before the modules are ready, `run-scripts.md`.) The core itself is a client like the others, over
the same port: what is tested is what runs, next to a Java Greta or alone.

## Observed by

Every reference test goes through it. On its own: `cargo test` with `BusClient` against the broker on the three systems
of `rust.yml`, and the probe.

## Acceptance

1. `probe_broker.py` on both brokers: the lines without `~` differ only where the tables above say so. The answers of
   the Rust broker are committed next to ActiveMQ's.
2. Delay: median and 99th percentile not above ActiveMQ's, measured in the same session.
3. The unit tests of the Python client pass unchanged, and `clients/python` is not changed.
4. The 16 reference tests (`headless-core-switch.md`).

### The Rust broker questioned (2026-12-22)

`rust/crates/greta-bus/examples/broker.rs`, release build, on the machine of C2; its answers are in
`../data/broker-rust-2026-12-22.tsv`. `probe_broker.py --against` leaves out what B5 and B8 change in every answer and
what a 1.0 client reads, and counts 57 lines that differ:

| Rule | Lines | Which |
|---|---|---|
| no STOMP 1.0 | 6 | `CONNECT` 1.0 and without `accept-version`; the 1.0 subscriptions, by destination too |
| B6 | 7 | the answer to a wished heart-beat, no beats, a silent client is not cut off |
| B7, and then B4 | 27 | an `id` twice, `ack` other than `auto`, queue, name without `/topic/`, wildcards, comma, a header without a colon, undefined escape, `ACK`, `BEGIN`; after each the connection has ended |
| B4 | 15 | an `ERROR` in both brokers, after which ActiveMQ goes on: second `CONNECT`, `SEND` or `SUBSCRIBE` without a destination, `SUBSCRIBE` without an `id`, `UNSUBSCRIBE` of nothing, `SEND` before `CONNECT` |
| first frame | 2 | `GET / HTTP/1.1` is refused at once; ActiveMQ waits for a NUL first |

Everything else is the same: all messages with their headers, receipts, order, sizes up to 64 MiB, the stalled reader.

### Result (2026-12-22)

1. The answers: above. Asked with `--greta`, the core plays an FML with `content-length` too (`start end`; Java: no
   feedback): the last two lines of the table are the core's.
2. The delay, 600 messages each time, both brokers running, in turns (ms):

   | Round | ActiveMQ median, 99 %, longest | Rust median, 99 %, longest |
   |---|---|---|
   | 1 | 0.45, 1.01, 3.48 | 0.46, 0.91, 2.33 |
   | 2 | 0.53, 1.15, 6.36 | 0.43, 0.74, 0.91 |
   | 3 | 0.48, 1.01, 5.66 | 0.38, 0.66, 1.49 |

   The 99th percentile is lower in every round, the median in two of three; in the first it is 0.01 ms higher, which is
   less than either broker differs from itself.
3. `uv run pytest`: 87 passed; `clients/python` was not changed in step 8.
4. `headless-core-switch.md`, "Result".

## Decisions (2026-12-22)

1. Listen on this machine only by default (B1)? **Yes**; `--listen` for the rest.
2. Our own broker inside the core, rather than an installed one? **Yes**, for the reasons above.
3. Drop OpenWire and STOMP 1.0? **Yes.** Whether a client outside this repository uses either, or wildcards, stays
   **unverified**.

## Unverified

ActiveMQ on Windows and Linux (C2 is from macOS); the limit where ActiveMQ stops keeping messages for a stalled client;
clients written outside this repository.

## Found later: a command right after "ready" could be lost (2026-12-23)

`greta-core` said that it was ready once it had sent its `SUBSCRIBE`s, not once the broker had done them. K8 stores
nothing, so what another client sent in between was lost. It showed in CI on Linux, in three tests that send a command
at once (run 51219099141); on macOS it never did. `BusClient::connect` now asks for a `receipt` for each subscription
and returns when it has them all (K7; ActiveMQ gives them too, `../data/broker-activemq-2026-12-22.tsv`). What comes in
the meantime is kept. Test: `connecting_waits_for_the_subscriptions` in `greta-bus/tests/broker.rs`.
