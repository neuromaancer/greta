# Module contracts

One file per Greta module, written before the module is changed or ported: `<module>.md` (kebab-case of the
Modular module name, e.g. `activemq-fap-sender.md`). How to write one, and the template: the `module-contract`
skill (`.claude/skills/module-contract/SKILL.md`). Order of the modules: `../plan.md`.

## Contracts

Step 1 (bus), reviewed by the maintainer on 2026-12-20. Capture C1 is described in the broker contract.

| Module | Contract |
|---|---|
| ActiveMQ Embedded Broker | [activemq-embedded-broker.md](activemq-embedded-broker.md) (also the STOMP wire conventions) |
| ActiveMQ Cancelable FML Receiver | [activemq-cancelable-fml-receiver.md](activemq-cancelable-fml-receiver.md) |
| ActiveMQ FAP Sender | [activemq-fap-sender.md](activemq-fap-sender.md) |
| ActiveMQ BAP Sender | [activemq-bap-sender.md](activemq-bap-sender.md) |
| ActiveMQ Audio Sender | [activemq-audio-sender.md](activemq-audio-sender.md) |
| ActiveMQ BML Callbacks Sender | [activemq-bml-callbacks-sender.md](activemq-bml-callbacks-sender.md) |

Step 2 (launcher), reviewed by the maintainer on 2026-12-20:

| What | Contract |
|---|---|
| `run.sh`, `run.bat`, `tests/wait_greta.py` | [run-scripts.md](run-scripts.md) (also what `greta-launcher` keeps, adds, drops) |

Step 3 (TTS), reviewed 2026-12-20 (choice delegated by the maintainer):

| Module | Contract |
|---|---|
| AzureTTS Python worker (`azuretts_server.py`) | [azuretts-worker.md](azuretts-worker.md) (also what the Rust worker keeps, adds, drops) |
| AzureTTS (Java module, worker side) | [azuretts.md](azuretts.md) (also the proposed `GRETA_TTS_WORKER` change) |

Fix outside the step order (2026-12-20, approved by the maintainer):

| Module | Contract |
|---|---|
| Behavior Realizer, callbacks (`CallbackSender`) | [behavior-realizer-callbacks.md](behavior-realizer-callbacks.md) (also the approved change) |

Rust core (steps 6-7 merged), stage 1 — drafts of 2026-12-20, waiting for review:

| Part | Contract |
|---|---|
| FML → intentions | [fml-to-intentions.md](fml-to-intentions.md) |
| Behavior Planner | [behavior-planner.md](behavior-planner.md) |
| Behavior Realizer, timing and audio | [behavior-realizer-timing.md](behavior-realizer-timing.md) (also the proposed stage-1 acceptance) |
