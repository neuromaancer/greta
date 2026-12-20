# greta-tts fixtures

The real traffic between `AzureTTS.java` and its Python worker during a whole Greta run (readiness check, then the 16
FML of `tests/fml/`), recorded by `record.py` through `tee_worker.sh`; how and where: `meta.json`. **Never edit them
by hand**: record again with the script and say why in the commit message.

- `requests.bin`: every byte Java wrote to the worker's stdin (17 `synth` requests).
- `responses.txt`: every line the worker answered (`replaying TTS from …`, `ready`, events, `done`).

The only processing: the checkout's absolute path, printed by the worker, is replaced by `<repo>`. The answers come
from `tests/tts/`, which the tests read directly. Protocol: `docs/rust-port/contracts/azuretts-worker.md`.
