# Fixtures of the ways in (step 9): what Greta's own classes do for the turn manager's documents

`WaysProbe.java` runs Greta's Behavior Planner, Behavior Realizer and `AnimationKeyframePerformer` outside Greta, with
the clock, the environment and the sessions of `../body/BodyProbe.java`, and gives them documents the way
`TurnManagementModel.load` does: the `<bml>` part counts as signals too (contract
`docs/rust-port/contracts/fml-with-bml.md`). One JVM per part. Never edited by hand; record again and say why in the
commit message:

    JAVA_HOME=<JDK 8> uv run python rust/crates/greta-core/tests/fixtures/ways/record.py [part…]

Recorded 2026-12-23 on macOS (arm64) with Corretto 1.8.0_514. Recording twice gives identical files. The result on
Linux and Windows is **unverified**.

## The voice

There is no TTS: everything between two markers takes a second, and the sound is silence. The phonemes are the three
pauses of 0.1 s that `AzureTTS` gives a speech without any (`AzureTTS.java:410-418`), the empty one of `silence.xml`
included. They matter: a request with a single keyframe would not reach the body at all
(`AnimationKeyframePerformer.java:152-155`), and she would go on waving while she is silent.

## Sessions

`<session>.kf` and `<session>.bap`, formats as in `../body/README.md`.

| Session | Requests | Frames | Content |
|---|---|---|---|
| `nods` | 5 | 26, 39, 51; 16 + 25 | the three nods of the turn manager (`bin/Examples/DemoEN/backchannel`), one after the other; then the long one, and the short one 0.6 s later, over it |
| `turnshift` | 3 | 26 + 12 + 64 | `wave.xml`, a sentence of 2 s with a gesture; 1 s later `silence.xml`, `replace` with HALT, as `triggerHaltInterruption` does; 0.5 s after that `wave.xml` again, `append` |

- `wave.xml` has no boundary, since the planner draws a movement of the head for each. It may leave the gesture out by
  chance as well; `record.py` then says so.
- `silence.xml` is the document of `TurnManagementModel.java:490-500`.

## `documents.tsv`

Of the 15 documents that the turn manager plays, what the planner hands on to the realizer: `<file>`, then
`head <id> <lexeme> <start> <end>` for a head of the BML (those that the planner draws itself are left out), or
`speech <id>`. Each speech is there twice, known bug 1 of the contract, which the port does not have.
