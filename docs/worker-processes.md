# Several characters, voices and text generators: one contract

Date: 2026-12-25. **Draft for discussion.** Step 1 is implemented as a prototype (`rust/README.md`, "Units"); the rest is not.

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

| Field | Meaning |
|---|---|
| `id` | its name, in every message about it |
| `agent` | the character that it is for |
| `from` | the unit that it was made from: the text of a voice, the turn of a text |
| `kind` | `text`, `voice` or `behaviour` |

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
| Text | one or more | the conversation, unless each request brings it | any, or the one of its agent |
| Character (`greta-core`) | one per character | pose, queue, random draws | that of its agent |
| Director | one | what was proposed, played and heard | – |

The **director** alone says `play` and `revoke`: which candidate is said, who speaks next, what a reaction of the user changes. That is
the part that experiments vary, so it belongs outside `greta-core`, in the client. Without one, units play in the order they came.

## What makes it a framework

- **The contract is the interface**: four topics and six events on STOMP, for programs in any language. FML and what clients send today
  stay as they are.
- **Each part can be exchanged**: a voice (`greta_tts::Synthesizer`, or any program that speaks the protocol of the Python worker), a text
  generator, a character, a director.
- **The rule is separate from what it handles.** `greta_core::units` knows the states and the order, and nothing about voices, motion or
  time. Texts and voices can use the same module; it can become a crate of its own when a second program needs it.
- **What an experiment relies on is tested**: a revoked unit leaves no trace in sound or motion, units look and sound exactly like appended
  requests, and the sentence that plays is not disturbed.
- **Every event has its time**, so a study can log what was planned, dropped and heard.

## What exists

- `greta_tts::child` starts, ends and talks with a program; both the voice (`greta_tts::process::Worker`) and the scripts
  (`greta_core::ways::script::Script`) use it.
- `greta-core` has request ids, a queue, `composition="append"`, and `start`, `end`, `stopped` and `dead`.
- `greta-core` has units: `propose`, `play` and `revoke`, with the events `ready` and `revoked`. The Python client has a method for each.
- `greta-core` has a whole conversation: DeepGram hears the user, the counsellor's script asks a language model, and she says the answer
  sentence by sentence. These sentences are still requests, not units: while she answers, she does not listen, and what a client sends is
  refused ("still answering").
- Several `greta-core` run side by side, one port each. Eight that spoke at once: 139 MB and 6.9 % of one processor core in all, 32
  of 32 requests ended, no message of another core (Windows 11, recorded voice, no window, one run).

## What is missing

1. **Ids between the core and its voice or text programs.** Each now answers one request at a time, and cannot be told to drop it: a voice
   that is making a revoked sentence finishes it first. The sound file of the voice is named after the core's process alone, so two workers
   of one core would overwrite it.
2. **`agent`, `from` and `kind`.** One core is one broker with fixed topics; a client connects to each. Only behaviour units exist, so nothing
   is made from another unit yet.
3. **A common clock.** Each core counts from its own start, so turns between characters cannot be timed by its times alone.

## How the prototype works

- A unit is made in the same queue as the requests, one at a time and in the order in which it came. It then waits as a finished plan.
- It joins the motion 0.4 s before its turn. An appended request changes nothing until four frames before its start, so joining late
  gives the same picture. This is what lets `revoke` leave no trace. In these last 0.4 s it can no longer be revoked: its sound is on its
  way.
- A revoked unit has used its random draws. With a seed, a run with the same messages in the same order gives the same behaviour; without
  the revoked unit, the sentences after it may get other gestures.

## What it does not give

- **Speed from sentence to sentence.** Planning takes tens of milliseconds. Behind a sentence that lasts longer than the next one takes to make, `append`
  already leaves no silence. With a voice that takes 0.8 s, making sentences ahead would save at most 0.1 to 0.3 s, between sentences of
  one to three words (one run). An answer kept ready is another matter: with the same voice, an interruption began 16 ms after the
  decision (15 to 16), against 822 ms (815 to 844) for a request (5 times each, until the client got `start`; Windows 11).
- **A change within a sentence.** The unit is what can be revoked; shorter units react faster, but a voice says fragments less naturally.
- **Free candidates.** What is revoked was still computed, and paid for with an online service.

## Steps

Each is useful alone, and can be judged before the next.

1. **Done as a prototype.** One character: `propose`, `play` and `revoke` in `greta-core`. Test: while the first of three sentences plays,
   revoke the other two and play a new one; the first is not disturbed, and the revoked ones are never heard.
2. The counsellor says units. When the user speaks while she answers, the sentences that have not begun are revoked, and the user gets a new
   answer. That tests the contract in a real conversation, inside this repository, before more is built on it.
3. A pool of voices behind the same `Synthesizer` interface. The planning stays in order, so a seed still gives the same behaviour.
4. Several candidates from text generators, chosen by the director.
5. Several characters: `agent`, a common clock, and a rule for who speaks.

## Open questions

- Is the director a program of its own, or also a part of `greta-core` that can be exchanged, as the ways into a conversation are?
- What is the smallest unit: a sentence, a clause, or what stands between two `<tm>`?
- When a sentence is stopped, does the text generator get what was heard, or what was meant?
- Do the characters of one scene share one broker with `agent` in each message, or keep one broker each?

## References

- D. Schlangen and G. Skantze. *A General, Abstract Model of Incremental Dialogue Processing.* EACL 2009; extended in Dialogue & Discourse,
  2011.
- D. Schlangen et al. *Middleware for Incremental Processing in Conversational Agents.* 2010.
- C. Kennington et al. *Prior Lessons of Incremental Dialogue and Robot Action Management for the Age of Language Models.* Dialogue &
  Discourse, 2025.
- T. Beinema et al. *Agents United: An Open Platform for Multi-Agent Conversational Systems.* IVA 2021. Uses Greta as one of two behaviour
  realisers.
