# GMIT recording plan

## Recording progress

<!-- recording-progress:start -->
**72/72 full-session videos verified.** Last completed: `SC06-C6-R2`. Next recording: none.
<!-- recording-progress:end -->

All 72 Pure LLM transcripts are frozen. Count a recording when its complete
MP4 matches its export receipt and the receipt matches the native capture.
Update and push this section after each verified full-session video. The
frame archive and the two clip decisions are tracked separately.

## Recording and clip selection

- [x] Verify the frame archives and check both assigned slots for the first two
  recordings. The second session yielded two candidates awaiting human sign-off.
- [x] Finish recording all 72 sessions in manifest order, one at a time. Use the
  frozen transcripts from `greta` and the complete `greta_2.1` runtime. Keep
  the full three-person view at 1080p, B's Azure Jenny voice, the existing
  CereProc voices for A and the facilitator, MeaningMiner, hand protection,
  gaze and listener nods. Export with a 0.6-second gap and no visible subtitles.
  Verify each MP4 against its speech events and retain a recoverable frame archive.
  The final audit matched all 72 movies and frame archives to their receipts.
- [ ] In parallel, have human reviewers use the prepared anonymous transcript
  pack to mark phase boundaries in all 72 sessions. Reviewers can mark a phase
  absent, uncertain or recurring. Keep their judgments independent of the
  condition labels, automatic boundaries and proposed windows.
- [ ] Check both preassigned slots for every session using the final audio
  timings. Choose a continuous 75–90 second window within the assigned phase,
  with complete utterances, at least two contributions per speaker, and a
  substantive contribution followed by another speaker's opportunity to respond.
  Exclude the fixed opening. Choose the eligible window nearest the phase
  midpoint, breaking ties by earlier start. A slot with no eligible window
  stays missing. Record any human override and obtain blinded sign-off before
  releasing a clip. The timing check has recorded an outcome for all 144 slots.
  Blinded human review and sign-off are pending.
  [Selection rules and rationale](DECISIONS.md)

## Targeted clip replacements

Three revised sessions were recorded in full for a targeted replacement pass.
The local researcher candidate set contains 144 clips, with two replacements
from each revised session. The original set is retained for comparison. The
local recording plan tracks the source recordings, clip windows, and review
flags. Blinded human review remains required before assigning clips to observers.

## Individualist nonverbal re-recording

**48/48 sessions verified (96/96 clips).** Blinded human sign-off is pending.
The clips have not yet replaced the observer set.

Following [D-014](DECISIONS.md), each session that includes an Individualist
was replayed in full. Only the span covering its two clips was captured, with
the original text, Jenny audio and windows. A final audit re-checked every
session against the final rules:

- Each replay completed in the original turn order.
- All of B's turns were replayed from the Jenny cache.
- Every scheduled audio file in the captured spans was byte-identical to the
  original recording.
- Individualists faced only the facilitator while speaking.
- Every Individualist nod while the other patient spoke was suppressed and not
  reassigned.
- Only the active speaker's mouth moved. One closed-mouth backchannel showed no
  jaw opening, the same as in the original recording.
- Clip lengths matched the original windows to within one frame.
- Audio aligned with the original clips (correlation ≥ 0.9998, 0 ms offset).
- An independent frame-level check found no black, flashing or missing frames.
  Picture similarity to the originals remained high, with mean SSIM between
  0.995 and 0.997.

Four sessions stopped on a timing-dependent runtime guard. Each passed on one
separately recorded retry, and the guard was not changed. In nine clips, the
cut fell just after a frame boundary. These were trimmed on the nearest frame,
leaving the audio within 20 ms of the picture. Seven clips contain still
stretches of 7–10 seconds, about twice the original. These occur while an
Individualist speaks without a gesture and keeps looking at the facilitator.
Reviewers should note whether these stretches look unnatural.
Media, receipts and logs stay in the ignored local directory.

## Observer ratings and analysis

- [ ] Count signed-off clips by condition and phase before assigning viewers.
  The protocol targets **144 slots**. Check Engaging coverage in particular.
  If missing slots prevent the planned balance, document the shortfall and
  settle the allocation before recruitment. The planned allocation is 192
  observers, three clips per observer and four observers per clip. Each observer
  sees all three patient pairings under one facilitator condition, across three
  different scenarios and three different phases.
- [ ] Build and pilot the rating form. Present the six items in protocol order,
  starting with mutual understanding (C1), contribution uptake (C2), coordination of
  focus (C3), overall impression (C0), patient-to-patient response (C4), and
  support (C5). Use the five ordered response categories. Score a fully viewed
  clip with no evidence of the rated behavior as 1. Record interrupted or
  technically failed playback as missing. Give observers neutral clip IDs.
- [ ] Analyze C2 as the primary outcome using all five categories in the planned
  ordinal mixed model. Test the patient-pairing contrast, the facilitator
  contrast and their interaction at 0.05/3 per test. Account for repeated
  observers and clips from the same session. Report coverage, missing ratings
  and the remaining Task-only wording flags when interpreting the results.

The observer allocation, item order and analysis follow *Evaluation protocol
for perceived collaboration in GMI simulations* (20 November 2026, slides 5–10).
Keep approved choices and their rationale in [DECISIONS.md](DECISIONS.md).
The local `integrations/gmit/local/OBSERVATIONS.md` holds the wording and
phase-coverage findings. The frozen manifest, review pack, media and receipts
are in the ignored `integrations/gmit/local/grid-72-20261203/` directory.
