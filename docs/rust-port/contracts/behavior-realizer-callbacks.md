# Contract: Behavior Realizer, callbacks (`CallbackSender`)

Status: written 2026-12-20 for a fix the maintainer approved in conversation ("修改 Java"); the text itself was not
reviewed separately. Scope: only how the Realizer emits `start` / `end` / `stopped` / `dead`; the full Realizer
contract comes with step 7. Line numbers brought up to date on 2026-12-22 (they were those from before the fix).
Source: `core/BehaviorRealizer/src/greta/core/behaviorrealizer/CallbackSender.java` (the Realizer extends it),
`Realizer.java`; jar `bin/Common/Lib/Internal/BehaviorRealizer.jar`.
Used by supported configs: all five (`tools/module_inventory.py`).

## Role

Tells callback performers (in the minimal ActiveMQ configs, the BML Callbacks Sender) when each request starts and
ends, from the times the Realizer computed for it.

## Inputs

| From | Mechanism | Notes |
|---|---|---|
| Realizer | `addAnimation(id, absoluteStartTime, absoluteEndTime)` | called after the keyframes were sent to the performers (`Realizer.java:230`, `:241`); end = `lastKeyFrameTime` |
| Realizer | `animStopped(id)`, `stopAllAnims()` | cancel, `replace` composition, ids containing `stop` / `renew` (`Realizer.java:220-234`) |
| Clock | `Timer.getTime()` (seconds) | read at registration and by the thread |

## Outputs

`performCallback(Callback(type, time, id))` to every callback performer, never for ids containing `backchannel`,
`rest`, `idle` or `midSentence`:

| Case | Callbacks |
|---|---|
| registered before its start | pending; the thread (`:199-281`, 1 ms loop) sends `start` once `now > start`, then `end` once `now > end` (both in the same pass for a zero-length request) |
| registered after its start, before its end | `start` at once, then `end` from the thread (`:100-116`) |
| registered after its end | **`dead`** (`:86-99`), except a zero-length request since the fix: started |
| stopped while pending | `dead` (`:155-167`); observed 2026-12-22 (an appended request cancelled before its start) |
| stopped while started | `stopped` (`:168-183`); observed 2026-12-22 |

`stopAllAnims` (`:189-197`) takes the pending requests first, then the started ones, each in the order they came. In a
pass of the thread all `start` go before all `end`: a request appended to another starts before that one ends
(observed). A cancel or a `replace` stops them all, then registers itself (`cancel-and-composition.md`).

## Known bug, and the approved change

A zero-length request (start = end: a `<laugh>`, which has no audio and no animation in these configs) is registered
after its keyframes were sent, so Greta's clock has often moved past its start, and then past its end too: it gets
`dead` instead of `start` and `end`, at random (3/10 to 6/10 rounds of `09` then `10-rire`, contract of the BML
Callbacks Sender). Clients wait for `end` and time out; the reference `10-rire` records `end`.

**Change (approved 2026-12-20):** in `addAnimation`, a request whose end is not after its start is never `dead` on
registration: it is treated as started (`start` at once, `end` from the thread's next pass), which is what happens
when the clock did not move. Requests with a real duration registered after their end still get `dead`. Nothing else
changes: no frames, no audio, no timing of other requests.

**Done** in commit `a9cb6125`. Before: the regression test failed ("round 3, 10-rire: [Dead]"); `run.sh` with
the Python worker lost 6/10 laughs. After: the test passed twice; `run.sh`, 10 rounds: 20/20 requests ended, 20 `start`,
20 `end`, no `dead`; 16 reference and 6 config tests pass.

**Checked by**: a live regression test (`rust/crates/greta-bus/tests/live.rs`, 10 rounds of `09` then `10`, every
request must get exactly `start` then `end`), failing before the change and passing after; the 16 reference tests.

## Port (step 7)

The Rust core keeps the rule as changed: a zero-length request gets `start` then `end`, never `dead` for being late.
Ported in `rust/crates/greta-core/src/callbacks.rs` (tests `tests/callbacks.rs`): the table above without its two
"stopped" rows, and the silent ids (compared with case, anywhere in the id: `forest` is silent too). Instead of a 1 ms
loop, the service sleeps until 1 ms after the next time due; the clock has whole milliseconds, as Java's
(`DefaultTimeController`), and feedback goes out once the clock is strictly past its time. Not ported in stage 1: cancel
(ignored with a log line; stage 4, `cancel-and-composition.md`), and ids containing `stop` or `renew`, which Java plays
without any feedback (`Realizer.java:220-227`): the core refuses the request.

**Since 2026-12-22 (step 8)** a request that the core cannot play gets `dead` at once, with the reason in the log, and
nothing else of it is sent: a document that is not XML, an FML that the core refuses, an id containing `stop` or
`renew`, a sentence that the voice cannot make. Java says nothing in the first two cases, and plays the last without its
sound. The id is the one a played request would have (the root's, the header's, `FMLReceiver`); the silent ids stay
silent. Tests: `tests/callbacks.rs`, `tests/service.rs`.
