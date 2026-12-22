# Contract: cancel, `replace`, `append`

Status: reviewed (2026-12-22, by the maintainer, with the proposed answers to the open questions); stage 4 of the Rust
core
Source: what a cancel or a composition does in every part of the core, from the receiver to the frames. The parts
themselves have their own contracts; here only what `blend`, the mode of all 16 test FML, never reaches.
`R/` = `core/BehaviorRealizer/src/greta/core/behaviorrealizer/`, `F/` = `core/Signals/src/greta/core/keyframes/face/`,
`B:` = `core/BodyAnimationPerformer/src/greta/core/animation/performer/BodyAnimationBapBlender.java`,
`L:` = `core/LipModel/src/greta/core/animation/lipmodel/LipModel.java`,
`LB:` = `core/MPEG4/src/greta/core/animation/mpeg4/fap/filters/LipBlender.java`,
`C:` = `auxiliary/ActiveMQ/src/greta/auxiliary/activemq/semaine/CancelableFMLReceiver.java`.
Used by supported configs: `minimal-headless-activemq`, `minimal-visual-activemq` (the only ones with the receiver that
can cancel). Whether the other three let a mode through: **unverified**.

**Observed** means seen on 2026-12-22 on a running Greta (macOS, `minimal-headless-activemq`, replayed TTS), one run per
scenario unless a count is given: [stage4-java-2026-12-22.tsv](../data/stage4-java-2026-12-22.tsv) has every message
of 29 scenarios with its time. 11 is the 8 s sentence with a gesture, 04 a gesture, 06 and 07 an emotion, 07 with the
head turned, 02 speech only, 10 a laugh.

## Role

A client can stop a request (`greta.input.cancel`), and say how a new one joins those still playing: `blend` over them,
`replace` them, or `append` itself after them. Speech that is interrupted, or sent sentence by sentence, needs both.

## Inputs

| From | Mechanism | Format | Notes |
|---|---|---|---|
| Clients | topic `greta.input.cancel` | text, the request id | contract of the Cancelable FML Receiver |
| Clients | root attribute `composition` of the FML | `replace`, `append`; anything else is `blend`, in the exact case (`CompositionType.java:40-50`) | `C:99-101` |
| Clients | root attribute `reaction_type` | `HALT`, `OVERLAP`, `REPLAN`, `NONE`, in any case; anything else is `NONE` | read only by the body, only with `replace` (`B:174-196`) |

`reaction_duration`, `social_attitude` and the id of `<bml>` (`C:105-115`) are read by nobody in these configs.

## What a cancel does

In this order (`C:152-180`), within 4 to 17 ms of the message (observed, 12 cancels):

1. **The request's keys and frames are removed**: body frames still waiting (`B:146-162`), face keys
   (`F/FaceKeyframePerformer.java:225-232`), face frames waiting in the Lip Blender (`LB:196-204`). The lips are not:
   the Lip Model has no cancel.
2. **A new request `cancel-<id>`** goes to the Realizer: the character's rest pose (`rest_pose`), in `replace` mode. It
   lasts 0.7986 s: both hands at rest at 0, 0.3993 and 0.7986 s, with FLD and PWR 0 (recorded,
   `tests/fixtures/body/rest.kf`). Being a `replace`, it ends **every** request, not only the cancelled one (next
   section).
3. **The local audio** of the MPEG4 Animatable ends. Nothing is sent on the bus.

| | After a cancel (observed) |
|---|---|
| Feedback | `stopped` for each request that had started, `dead` for each that had not, then `start` and `end` of `cancel-<id>`, 0.8 s apart. Never an `end` for the others |
| Body | 20 or 21 frames of `cancel-<id>`: the rest pose, 69 channels of the arms and hands. The first may have no channel at all |
| Face | gone within 1 or 2 frames; that of another request fades to neutral in 5 frames |
| Lips | **go on to the end of the sentence**, 5.5 s more for 11 cancelled after 2 s, in frames with the id of the cancelled request |
| Audio | already sent whole when the request was planned; the client has to stop it |

A cancelled request can be over: its id is one of the last 200 (`C:60`), so the rest pose is played again, and what
plays then is stopped (observed: 11 stopped by the cancel of a finished 02). Cancelling twice plays it twice.

## The three modes

Start of the request (`R/Realizer.java:184-194`), and what the Realizer remembers as the end of the last one, `last`:

| Mode | Starts at | `last` afterwards | Feedback of the others |
|---|---|---|---|
| `blend` | now | the later of `last` and its own end | none |
| `append` | the later of `last` and now | its own end | none |
| `replace` | now | its own end | `stopped` or `dead` for all of them, before its own `start` (`:232-234`) |

To each start is added how far its first keyframe lies before 0 (`:191`); a request without keyframes leaves `last` as
it is (`:192`). A cancel is a `replace`: a request appended right after it starts when the rest pose ends (observed).
`append` while nothing plays starts at once (observed).

| Part | `blend`, `append` | `replace` |
|---|---|---|
| Body (`B:206-240`) | frames take the place of those with the same number | the same, after mixing the first `min(10, n)`: frame i (i < 10) is i/10 new and the rest old, a channel not set counting as 0. What comes after the last new frame is removed |
| Face (`F/FaceKeyframePerformer.java:190-222`) | keys blended into the timeline | the timeline is emptied; the face it shows 5 frames ahead goes to neutral at the 10th frame, and the new keys are blended in |
| Lips (`L:392-428`) | as the body | as the body, sentence by sentence; a request without speech changes nothing |
| Audio | sent at once, `start at` in the future | sent at once |

Observed for `append`: B, sent 0.5 s into A, comes with its audio message at once, `start at` 2.8 s ahead; it starts
when A ends, and its `start` precedes A's `end` in the same pass. C, sent 0.2 s after B, follows B.

Observed for `replace` (06 over 11): the arms go back in 9 steps, the last of which leaves **10 % of the old pose**, 9°
at the elbow; nothing sets these channels again until a later gesture. A laugh has no speech and a body of 2 frames: the
arms stop **half way**, and the lips of the replaced request go on.

## HALT and OVERLAP (`B:242-422`)

A gesture that is interrupted stays in the air for a while. Only arms and legs: channels 4 to 47 and 123 to 180. The
stored frame with the number of the second new frame is taken as the pose, and laid over the new request's frames:

| | HALT | OVERLAP | Observed (04 over 11, elbow, channel 38) |
|---|---|---|---|
| hold the pose | `INTERRUPTION_GESTURE_HOLD_DUR`, 1 s in the characters' `.ini` | none | 25 frames |
| go to | 0.75 of the pose, 10 frames | 1.25 of it, 10 frames | -155,962 to -116,971 and to -194,952 |
| hold that | `INTERRUPTION_GESTURE_RETRACT_DUR`, 1 s | the same | 25 frames |
| fade to the new request | 10 frames | the same | |

If the new request is shorter, its frames go on until this is over. `NONE` and `REPLAN` are the plain `replace` (read).

## Ids with `stop` or `renew`

Such a request (`R/Realizer.java:220-227`) plays with its own mode, all others are reported `stopped`, and it gets no
feedback itself, nor does the cancel of it (observed). The others go on where the new one leaves room (observed: the
lips of 11 come back when 02 is over).

## Timing and threads

The cancel arrives on a connection and thread of its own and runs there (`C:182-198`), so it can meet a request being
planned:

| The request is | Then |
|---|---|
| being planned | the cancel waits, and follows its `start` at once (observed, 7 of 8 cancels sent 2 to 16 ms after the request) |
| not read yet, or queued behind another being planned | **the cancel is lost**, with a warning in the log only; the request plays on (observed: 6 of 6 sent at the same time, 3 of 3 of a queued one, and the 8th above) |

The Realizer's generators are shared by both threads without a lock, which can do harm (known bug 10).

## State, side effects, randomness

The last 200 ids (`C:71-76`); `last`; the body's hold times, which OVERLAP changes (below). A cancel draws nothing at
random. An id used twice stands for the latest request.

## Observed by

Nothing in `tests/`: no reference has a cancel or a mode. The acceptance below is therefore a comparison with a running
Java core, not with the goldens.

## Known bugs

| | Bug | Evidence | Consequence |
|---|---|---|---|
| 1 | The lips do not stop, neither after a cancel nor when a request without speech replaces them | observed; the comment of `C:159` promises otherwise. The lips of 11 cancelled after 2 s end with the same frame as those of 11 left alone; what differs is the part of the face, which is gone | a silent character goes on moving its mouth. Even a request cancelled **before it started** (`append`) moves its lips when its time comes |
| 2 | The frames are removed before the `replace` that should fade from them | observed: where the frames below were another request's, the rest pose fades in over 10 frames | the elbow jumps by 89° in a frame (04, 11; in 11 left alone no channel moves by more than 39°); the face disappears at once |
| 3 | The rest pose sets no channel of the head and the torso | observed: 07 cancelled leaves the neck turned by 64° | the head stays there until a later request moves it |
| 4 | A fade ends one step short: at 9/10, or half way for a request of 2 frames | observed, `replace` above | a part of the old pose stays on the channels that the new request does not set |
| 5 | HALT or OVERLAP when no body frame is stored for that moment | observed 3 of 3: `NullPointerException` at `B:281` (two of them with ids that get no feedback anyway) | the request is gone: no audio, no frames, no feedback |
| 6 | An OVERLAP sets the hold time to 0 for good (`B:250-252`) | observed: HALT holds 25 frames before an OVERLAP, none after | every later HALT starts to move at once |
| 7 | A cancel can be lost (table above) | observed | a client that cancels quickly is not obeyed |
| 8 | A cancel stops every request | observed: A playing, B appended, B cancelled: `dead` for B, `stopped` for A | A is cut off. Its body only: its audio and lips go on |
| 9 | `dead` is not in the Python client: `wait()` knows `end` and `stopped` (`clients/python/greta_client/client.py:214`) | read | the wait for a cancelled request that had not started lasts until its timeout |
| 10 | A cancel and another request realized at the same moment, on two threads, can get each other's keyframes | observed 3 times, 2026-12-22, always in the 4th of 4 trials, where 06 was performed 1 or 2 ms after a cancel: in the data file, and in 2 of 4 passes of `capture_stage4.py` | the rest pose took the length of 06: 70 frames and an `end` after 3.3 s instead of 0.8 s; 06 got no body frame of its own |

## Port

The feedback is what clients act on, so it stays Java's, message for message. What the character shows then follows
the feedback: **a request reported `stopped` or `dead` stops**. Java's code is not changed.

| Bug | Rust core | Why |
|---|---|---|
| 8 | **kept**: a cancel stops everything | the feedback stays comparable with Java's; interrupting the agent means just that |
| 1 | **fixed**: with `stopped` or `dead` a request's lips end as at the end of a sentence, at most 7 frames later | otherwise a cancel does not do what it is for |
| 2, 3, 4 | **fixed**: one fade of 10 frames, from what was going to be shown to the new request, for a cancel as for a `replace`; channels that the new one does not set, the head included, go to 0 and get there, however short it is | the same code for both, simpler than Java's |
| 5 | **fixed**: without a pose to hold, HALT and OVERLAP are a plain `replace` | a request must not vanish |
| 6 | **fixed**: each request takes the hold time of the `.ini` | |
| 7 | **not reproduced**: the core reads one connection and handles its messages in order, so a cancel that arrives after its request finds it. The broker keeps the order between the two topics: of 50 cancels sent right after their request, and of 300 sent at once, the core lost none, Java all (`tests/live.rs`, 2026-12-22, macOS); an unknown id is logged, as in Java | |
| 9 | the core sends `dead` as Java does; the client takes it as an end since 2026-12-22 | |
| 10 | **not reproduced**: the core performs one message after the other | |

Details settled with the task plan (`plans/2026-12-22-rust-core-stage-4.md`, "Decisions the contract leaves open"): arms
at rest are not at 0 and stay where they are when a `replace` without a gesture comes; and since the core handles its
messages in order, a cancel stops every request sent before it. In Java a request that is still being planned when the
cancel of another one comes survives it (observed, 4 of 4).

Found while porting the body, all about its fade: it begins with the first frame that can still go out. In Java it
counts from the request's first frame, which is out already half of the time; the first step is then a double one. A
fade that comes during another one starts from where the body is, since both at once would go nearly twice as fast. And
a `blend` or `append` that comes during a fade, HALT and OVERLAP included, leaves it the channels it does not set
itself; otherwise a cancel followed at once by a request without a gesture would leave the arms half way.

Unchanged from stage 1: ids with `stop` or `renew` are refused. New: the rest gesture of the cancel, only that one;
rest gestures in FML stay refused.

## Acceptance of stage 4

Both cores next to each other on the same messages, as in stages 1 to 3, the scenarios of the data file 3 times each:

1. Feedback: the same kinds for the same ids in the same order as Java. Exceptions, listed one by one: bug 5, the lost
   cancels, and a request that Java is planning when another one is cancelled.
2. Times: `stopped`, `dead` and `start` of `cancel-<id>` within 40 ms of the message; its `end` 0.80 s later, and an
   appended request's `start` at the end of the one before, both ± 40 ms.
3. Audio: the same bytes; `start at` within 40 ms of the `start`.
4. Body: in every frame of `append`, HALT and OVERLAP, and after the fade of a cancel or a `replace`, each value within
   ± 1 of what Java's rule gives for the request's own keyframes (the two planners draw differently, as in stage 2),
   except the channels of bugs 3 and 4, which are 0. The fade is checked by unit tests against its formula; live, the
   elbow of 04 and 11, held when they are cancelled, goes back in ten equal steps, ± 1.
5. Face and lips: 10 frames after a cancel at the latest every channel of a frame is 0 or not set, and stays so until
   another request moves it; those that were set when the cancel came are 0. The others are not touched, as in Java
   without a cancel (known bug 2 of `face-keyframe-performer.md`): the eyes of 07 once they have looked down.
6. The checks of stages 1 to 3 and the 59 tests of the reference layer pass unchanged, tolerances included.

## Rust core, stage 4: result

Measured on 2026-12-22 on macOS only (replayed TTS, `minimal-headless-activemq`, both cores answering the same messages;
data in `../data/stage4-2026-12-22.tsv`): 28 scenarios, 3 passes, 309 messages. **0 problems.**

1. **Feedback**: Java's, message for message, in 69 of the 84 scenarios played. The other 15 are the exceptions of
   rule 1, 3 passes each: `HALT over nothing`, `cancel B, queued behind A`, `request and cancel sent together`,
   `cancel A while B is planned`, `cancel 2 to 16 ms after the request`. There the Rust core gives what the script
   expects instead: no request and no cancel is lost.
2. **Times**: from a cancel to its rest pose at most 11.8 ms (Java 26.0). The end of the rest pose and the start of an
   appended request are within the 40 ms.
3. **Audio**: every request that Java plays (198) gives the same bytes, at most 25 ms before the `start`, as in Java.
   The Rust core also plays the 9 that Java loses (known bug 5).
4. **Body** (`tests/live_compositions.rs`): for some draw of the planner, Java's rule gives every frame compared of
   both cores: 9,672 of Java (350,849 values) and 8,584 of the Rust core (383,538 values), **no value off**. After a
   cancel left alone, every channel that the rest pose does not set ends at 0, the turned neck of 07 included. `Body`
   gives all 9,827 frames of the Rust core again exactly, fades included. The elbow goes back in ten equal steps.
5. **Face and lips**: still 10 frames after every cancel.
6. **Nothing broken**: with the core running, the 59 tests of the reference layer pass. The checks of stages 1 to 3 were
   run unchanged on two captures of 5 passes of the 16 FML. Each one passes on at least one of them, and neither of the
   two failures is a fault of the core (below):

   | Check | Same core, right after the 84 scenarios | A core that has just started |
   |---|---|---|
   | `check_stage1.py` | 0 problems | 0 problems |
   | `check_stage2.py` | 0 problems, 211,585 values | **1 problem**: the delays of a laugh |
   | `check_stage3.py` | 0 problems | 0 problems |
   | `tests/live_draws.rs` | Java's body for all 80 requests | the same |
   | `tests/live_faces.rs` | **fails**: its exact comparison needs a new core | passes, 12,258 frames given again |

The checks can fail (one pass of four scenarios with a cancel):
- a core that keeps the old lips after a cancel: `check_stage4.py` refuses all four, the lips still move;
- a core whose fade has 9 steps: it refuses the three with a held elbow, and `Body` gives the frames of none of the
  four again.

Found while running it:
- Java's race between a cancel and another request (known bug 10): once in the 3 passes. That one rest pose is left out
  of rule 4 for Java, and printed.
- `tests/live_faces.rs` replays the Rust core from its first frame, so its capture must come from a core that has just
  started. After the 84 scenarios the stream was already going, and each request began one frame later than in the
  replay. The test says so now; what it compares is unchanged.
- `check_stage2.py` allows the delays of a request's body frames to spread 10 ms more than Java's (95th percentile −
  minimum). The first frame is the one the request falls into: when that began less than 20 ms ago, it goes out late by
  that time (81 of the 150 longer requests; the 69 others on time; all to 4 ms). A long request hides it above the
  percentile, a laugh has 2 frames only: 15.7 ms in pass 2, Java 2.3. Java's laughs spread by up to 17.1 ms here, so
  whether one passes depends on when it comes, for both cores. Stage 4 did not change this. The rule stands as
  approved; **open**: leave the spread out for requests of 2 frames?

**Not verified**: the core next to a running Greta on Windows and Linux (its tests pass there in CI); a real
synthesizer, which takes longer, so that more cancels come while a request is being planned; what a cancel looks like
in a viewer.

## Planning beside the frames (step 8, 2026-12-22)

Until stage 4 the core planned in the loop that sends the frames, so a cancel waited for its turn. Now one request at a
time is prepared on a thread of its own (`src/prepare.rs`), and the loop goes on: frames, feedback and cancels do not
wait for a sentence.

- **A cancel acts at once**, on every request sent before it. Those that are not prepared yet, the one being prepared
  included, get `dead` in the order they came; then the others get `dead` or `stopped` as before; then the rest pose
  plays, also when nothing was playing. The sentence being made is finished and thrown away, and the next request waits
  that long.
- **A cancel finds a request** by its id as soon as it is received, not only once it plays.
- **A `replace`** stops the others when it starts, not when it comes: what plays goes on until its sentence is ready.
- **A refused document** gets its `dead` at once, before those that still wait.
- **Audio**: a request cancelled before it is prepared has none. `check_stage4.py`, rule 3, allows it for a request that
  the core tells `dead`; Java sends it, since there the cancel waits or is lost.
- If the planning ends by itself, the core ends too, with an error: it must not look alive.

Tests: `tests/service.rs`, and `tests/prepare.rs` on a real bus with a voice that is held up: no body or face frame of
the request that plays is missing meanwhile.

## Decisions (2026-12-22)

The maintainer accepted every answer proposed:

1. Bug 1: do the lips stop with the request? **Yes.**
2. Bugs 2 to 4: does a cancel fade into the rest pose, head included, instead of jumping? **Yes.**
3. Bug 8: does a cancel go on stopping everything, as in Java? **Yes.** The other choice, only the request
   named, would need new rules for the rest pose and could not be compared with Java.
4. Are HALT and OVERLAP ported, without bugs 5 and 6? No test and no client uses them, only the examples in
   `bin/Examples/Interruptions/`. **Yes**, so that nothing is missing when Java goes.
5. Bug 9: may the Python client treat `dead` as an end? **Yes.**

## Unverified

- `REPLAN` and an empty `rest_pose`: read, not played.
- What a cancel looks like in a viewer: no renderer in this configuration.
