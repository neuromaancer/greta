# greta-bus fixtures

Real STOMP 1.2 frames from Greta (`minimal-headless-activemq`, replayed TTS), recorded by `record.py`; how and where:
`meta.json`. **Never edit them by hand**: record again with the script (instructions in its docstring) and say why in
the commit message.

- `<kind>.stomp`: one frame as received (NUL terminator included): CONNECTED, the FML and cancel as Greta's
  receivers get them, one FAP, one BAP and one audio frame of request `fx03`, feedback (`start`/`end` of `fx03`,
  `stopped` of `fx11`, `start`/`end` of `cancel-fx11`), the three command messages.
- `request-03.stomp`: every frame of request `fx03` (`tests/fml/03-geste-pointage.xml`), from the FML to its `end`
  feedback, in arrival order, without the command topic.

The only processing: the machine's host name, which ActiveMQ writes into `message-id` and `session` headers, is
replaced by `greta-host` in header lines. Formats: `docs/rust-port/contracts/`.
