# Contract: ActiveMQ Embedded Broker

Status: reviewed (2026-12-20, by the maintainer)
Source: `auxiliary/ActiveMQ/src/greta/auxiliary/activemq/EmbeddedBroker.java` (class
`greta.auxiliary.activemq.EmbeddedBroker`), jar `bin/Common/Lib/Internal/ActiveMQ.jar`; Modular lib `greta_activemq`,
which depends on `ext_activemq-all` = `bin/Common/Lib/External/activemq-all-5.15.10.jar` (`bin/Modular.xml:1255-1256`).
Used by supported configs: `minimal-headless-activemq`, `minimal-visual-activemq`.

**Capture C1** (cited by every bus contract): 2026-12-20, macOS 27.3 arm64, Corretto 8u514, commit `152924e7` (Java
identical to `ec228eb3`), `GRETA_TTS_REPLAY=tests/tts ./run.sh minimal-headless-activemq`. A stdlib-only client
spoke raw STOMP 1.2 to port 61613, subscribed to `/topic/>`, and played `tests/fml/` 01, 03, 10 and 11 (11
cancelled 1 s after its `start`), request ids `cap01`, `cap03`, `cap10`, `cap11`. 1,781 frames recorded. The raw
capture is not committed; step 1 records committed fixtures the same way.

## Role

The message hub between Greta's ActiveMQ modules (OpenWire) and external clients (STOMP): the Python client
today, the Rust modules during the port. It carries no Greta logic.

## Inputs

| From | Mechanism | Type / format | Notes |
|---|---|---|---|
| Greta modules (senders, receivers) | OpenWire TCP, port `openwire_port` | JMS | `EmbeddedBroker.java:45` binds `tcp://0.0.0.0:<port>` |
| External clients | STOMP TCP, port `stomp_port` | STOMP frames | `EmbeddedBroker.java:46-47` binds `stomp://0.0.0.0:<port>` |

## Outputs

Same two transports. What external STOMP clients see (C1 unless stated):

- `CONNECTED` to a `CONNECT` with `accept-version:1.2` and `heart-beat:0,0`: `server:ActiveMQ/${project.version}`
  (literally, unexpanded), `heart-beat:0,0`, `session:ID:<host>-<port>-<n>-<n>:<n>`, `version:1.2`. Other versions:
  capture C2 in `stomp-broker.md` (the Python client negotiates 1.1, `stomp.py` 9.0.0 `StompConnection11`).
- **Text vs binary.** A `SEND` without `content-length` reached Greta's text receivers (C1: the four FML were played).
  JMS `TextMessage`s arrive as `MESSAGE` frames **without** `content-length`; JMS `BytesMessage`s arrive **with** it
  (C1: every `/topic/audio` and `/topic/greta.furhat.Audio` frame). That a `SEND` *with* `content-length` becomes a
  `BytesMessage` (which Greta's text receivers read as `null`, `TextReceiver.java:43-45`) is ActiveMQ's documented
  mapping and the reason `clients/python/greta_client/client.py:103` sets `auto_content_length=False`; confirmed on
  2026-12-22 (C2 in `stomp-broker.md`): an FML sent with `content-length` gets no feedback.
- **Headers** of a `MESSAGE`: JMS headers `expires`, `priority`, `message-id`, `timestamp` (epoch ms), `destination`,
  `subscription`, then every JMS property of the message as a header. Order differs between destinations and is not
  meaningful. Values are Java `toString()` of the property: `16000.0` (float), `false` (boolean), `231.41` (double),
  `1797771491220` (long). Header names may contain spaces (`start at`, `sample rate`). STOMP 1.2 escaping is applied
  (`message-id:ID\cAlafates-…\c1\c1\c2\c3736`).
- Destinations are JMS topics; STOMP names them `/topic/<name>`.

## Parameters

| Name | Where set | Default | Effect |
|---|---|---|---|
| `openwire_port` | config `<parameter>`; `bin/Modular.xml:507` | `61616` | changing it restarts the broker (`EmbeddedBroker.java:74-78`) |
| `stomp_port` | config; `bin/Modular.xml:508` | `61613` | empty disables STOMP (`:46`); changing it restarts the broker (`:85-89`) |

Fixed: broker name `greta-embedded`, not persistent, no JMX, no scheduler, shutdown hook (`EmbeddedBroker.java:40-44`).

## Timing and threads

Started from the constructor (`:32-34`), synchronously: `waitUntilStarted()` (`:50`). The STOMP port opens before the
other modules are ready (`tests/wait_greta.py` docstring; C1: "broker up after 2 s", first answer with audio after
73 s on a first launch). A start failure is only logged (`:53-55`): the process keeps running without a broker.

## State, side effects, randomness

Listens on **all interfaces**, without authentication (`0.0.0.0`, `:45-47`): anyone on the network can publish FML or
read the streams. No files (non-persistent). No randomness.

## Observed by

Indirectly by every reference test (all traffic goes through it). Nothing tests it alone.

## Known bugs (kept by the port)

- **Wildcard subscriptions log `NoClassDefFoundError`.** C1's `SUBSCRIBE` to `/topic/>` produced two
  `java.lang.NoClassDefFoundError: com/thoughtworks/xstream/io/HierarchicalStreamWriter` in
  `ProtocolConverter.findTranslator` (`greta.log`), at Greta clock ≈ 230.3 s, just after the subscription and before the
  first FML. XStream is not on Greta's classpath. The connection survived and every expected message arrived. Cause,
  confirmed on 2026-12-22 (`stomp-broker.md`): ActiveMQ's advisory messages, which only a wildcard subscriber gets.
  Clients should subscribe to named topics.
- `server` header carries the unexpanded `${project.version}`.

## Open questions / unverified

1. STOMP 1.0 and 1.1 clients, heart-beats, large frames: **answered 2026-12-22**, capture C2 in `stomp-broker.md`.
2. Cause of the XStream errors: **answered 2026-12-22**, the advisories.
3. The end-state broker (Q4 of the plan): proposed in `stomp-broker.md`; this module stays with the Java Greta.
