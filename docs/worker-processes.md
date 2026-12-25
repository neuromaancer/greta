# Several characters, voices and text generators: one contract

Date: 2026-12-25. **All five steps are implemented as a prototype**, on `greta-core`. Java's Greta knows nothing of it.

## Need

Research with Greta may want, separately or together:

- several characters in one scene;
- several sentences made at the same time, by several voice processes;
- several candidate answers, by several text generators, of which one is said;
- an answer that changes after the user reacts, while Greta is speaking.

Can one abstraction cover these? The Rust port should become a framework in which an experiment changes one part and keeps the others,
without a change to `greta-core` for each study. It is developed in this repository, and depends on no program outside it.

## Proposal

**Share the contract, not the processes.** The programs have little in common: a voice keeps nothing between two sentences, a
character keeps its pose and its queue, a text generator may keep the conversation. What they pass on is alike: a piece of an
answer that can still be dropped until it is heard. Call it a **unit**.

It has an `id`, which stands in every message about it.

    propose ──> ready ──> play ──> start ──> end
       │          │         │        └─────> stopped
       └──────────┴─────────┴──> revoked

- `propose`: make it, say nothing yet. Many can be made at once, and be ready in any order.
- `play`: it has its place in the order now. What a client sends today is `propose` and `play` in one.
- `revoke`: drop it, and all that was made from it. The user notices nothing.
- From `start` on it can only be stopped, which the user does notice.

This follows the incremental units of Schlangen and Skantze (2009, 2011): modules add units, revoke them, and commit to them. Their
commit is `start` here.

## Who does what

| Part | Processes | State | A unit goes to |
|---|---|---|---|
| Voice | a pool of any size | none | whichever is free |
| Text (a writer) | one or more | the conversation, unless each request brings it | the character that it writes for |
| Character (`greta-core`) | one per character | pose, queue, random draws | that of its port |
| Director | one | what was proposed, played and heard | – |

The **director** alone says `play` and `revoke`: which candidate is said, who speaks next, what a reaction of the user changes. That is
the part that experiments vary, so it belongs outside `greta-core`, in the client. Without one, units play in the order they came.

## What makes it a framework

- **The contract is the interface**: four topics and six events on STOMP, for programs in any language. FML and what clients send today
  stay as they are.
- **Each part can be exchanged**: a voice (`greta_tts::Synthesizer`, or any program that speaks the protocol of the Python worker), a text
  generator, a character, a director, or only its rule.
- **The rule is separate from what it handles.** `greta_core::units` knows the states and the order, and nothing about voices, motion or
  time. Texts and voices can use the same module; it can become a crate of its own when a second program needs it.
- **What an experiment relies on is tested**: a revoked unit leaves no trace in sound or motion, units look and sound exactly like appended
  requests, and the sentence that plays is not disturbed.
- **Every event has its time**, so a study can log what was planned, dropped and heard.

## For a study

What is changed, and what stays as it is:

| Question | What to change | Where |
|---|---|---|
| Which of several answers is better, and when is it better to wait for it? | the writers, the rule, `patience` | `greta_client.Director` |
| How do people react to an interruption, or to an agent that can be interrupted? | what stops a turn, and when | `turn.stop()`; `--interruptible` for the counsellor |
| Who should speak in a group, and after how long a pause? | the rule, `pause` | `greta_client.Director` |
| Does another voice change the impression? | the program of the voice | `GRETA_TTS_WORKER` |
| What did the user really hear? | nothing: it is written down | `turn.heard`, the director's `log` |

With `GRETA_CORE_SEED`, the same messages in the same order give the same gestures, however many voices there are. What still differs
from run to run are the services, and with several writers the order in which their sentences come: compare the logs.

## What exists

- **Units** in `greta-core`: `propose`, `play` and `revoke`, with the events `ready` and `revoked`. The Python client has a method for
  each.
- **The counsellor says units** (`--interruptible`): what the user sends while she answers is answered at once. The sentences that she has
  not begun are taken back, and the language model remembers only the others.
- **A pool of voices** (`--voices <n>`): the sentences of all units that wait are made at the same time. The planning stays in order.
- **A director** in the Python client: several writers answer at once, a rule picks one answer, and the others are never heard.
- **Several characters**: a `greta-core` for each. The director's rule picks an answer, and so decides who speaks; they take turns. With
  the same `--time-zero`, their clocks agree.

How to use them: [rust/README.md](../rust/README.md) and [clients/python/README.md](../clients/python/README.md). Eight `greta-core` that
spoke at once took 139 MB and 6.9 % of one processor core in all, and no message went to another one (Windows 11, recorded voice, no
window, one run).

## What was simpler than planned

- **`agent`** is not in the messages. One character is one core on one port, so the connection says who is meant.
- **`from` and `kind`** do not exist. Only behaviour units do: the director knows which writer a sentence came from, and the pool matches a
  voice with its sentence by the text.
- **Ids between the core and its voices** were not needed either. A voice that makes a revoked sentence finishes it, but nobody waits for it
  when there is another voice.

## How it works

- A unit is planned in the same queue as the requests, one at a time and in the order in which it came. It then waits as a finished plan.
- It joins the motion 0.4 s before its turn. An appended request changes nothing until four frames before its start, so joining late
  gives the same picture. This is what lets `revoke` leave no trace. In these last 0.4 s it can no longer be revoked: its sound is on its
  way.
- A request that replaces takes away the units that stood in the line when it came, not those that entered it while it was made: these
  belong to what comes after it.
- A revoked unit has used its random draws. With a seed, a run with the same messages in the same order gives the same behaviour; without
  the revoked unit, the sentences after it may get other gestures.

## Measurements

Windows 11, a made-up voice that takes 0.8 s for a sentence, times as the client sees them. A real service has other times, and varies
more.

| | Before | With units |
|---|---|---|
| Interruption, from the decision to `start` (5 each) | 0.82 s (a request) | 0.016 s (a unit that is ready) |
| Four candidates are ready (5 each) | 3.24 s (one voice) | 0.82 s (four voices) |
| Silence when another character takes over (7 each) | 0.83 s (made after the other has ended) | 0.01 s (made while it speaks) |

## What it does not give

- **Speed from sentence to sentence.** Planning takes tens of milliseconds, and behind a sentence that lasts longer than the next one takes
  to make, `append` already leaves no silence.
- **A change within a sentence.** The unit is what can be revoked; shorter units react faster, but a voice says fragments less naturally.
- **Free candidates.** What is revoked was still computed, and paid for with an online service.
- **A cut of one sentence alone.** A cancel stops everything that the character has, also what was made ahead for later (`turn.stop(now=True)`).
- **Characters that see each other.** They take turns, but do not look at each other: that would need their places in one scene. One window
  shows one character.
- **Interruption by voice.** The microphone is off while the counsellor answers, since it would hear her.

Not tried yet: a real voice service with units, a real language model that is interrupted, a study with users.

## Open questions

- What is the smallest unit: a sentence, a clause, or what stands between two `<tm>`?
- A sentence that has begun counts as heard, also when it is cut. The voice knows when each word is said: should the text generator get
  only the words before the cut?
- When two characters are in one window, do they share one broker with `agent` in each message, or keep one each?
- Should a character that listens react by itself (nods, looks), or does the director say that too?

## References

- D. Schlangen and G. Skantze. *A General, Abstract Model of Incremental Dialogue Processing.* EACL 2009; extended in Dialogue & Discourse,
  2011.
- D. Schlangen et al. *Middleware for Incremental Processing in Conversational Agents.* 2010.
- C. Kennington et al. *Prior Lessons of Incremental Dialogue and Robot Action Management for the Age of Language Models.* Dialogue &
  Discourse, 2025.
- T. Beinema et al. *Agents United: An Open Platform for Multi-Agent Conversational Systems.* IVA 2021. Uses Greta as one of two behaviour
  realisers.
