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

**1/48 sessions verified (2/96 clips); the first session is awaiting the
user's visual check.** Batch recording of the remaining 47 starts after approval.

Following [D-014](DECISIONS.md), each session that includes an Individualist
is replayed in full. Only the span covering its two clips is captured, with the
original text, Jenny audio and windows. The first session (C3, both patients
Individualist) passed the automated checks:

- The replay completed with the original turn order.
- All of B's turns replayed from the Jenny cache.
- Individualists faced only the facilitator while speaking.
- Every Individualist nod during the other patient's turn was suppressed and
  not reassigned.
- Clip durations matched the originals.
- Audio aligned with the original clips at 0 ms offset (correlation ≥ 0.9999).
- Both MP4s decoded cleanly with no subtitle track.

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
