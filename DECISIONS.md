# GMIT study decisions

Recorded on 2026-12-03 for the observer study of group motivational interviewing
(MI). Each entry records the choice, its rationale, and the evidence available
at the time. For a revision, add a dated entry that links to the decision it
supersedes and states which existing sessions or clips are affected.

## D-001 · Use the same Pure LLM in all six conditions

Use `Qwen/Qwen3.8-27B` for formal generation. Each patient produces an act and
an utterance together. The facilitator selects an act first, then generates its
utterance when the act calls for speech. Keeping the model constant across
conditions removes one possible explanation for observed differences.

**Status.** The study CLI defaults to the local 4B Ollama configuration. Its
cluster option requires the requested model ID to appear in the inference
server's model list. D-013 records the first use of the approved 27B model.
[Model card](https://huggingface.co/Qwen/Qwen3.8-27B) · [Study generator](integrations/gmit/study_generation.py)

## D-002 · Give everyone the same opening

The program supplies one fixed facilitator greeting before the experimental
body. Record it as `fixed_opening` and exclude it from clip selection. This
gives the six conditions the same starting point and permits a common greeting
in Task only. The generator and its offline tests preserve this exception.
[Fixed opening](integrations/gmit/pure/generation.py) · [Generator tests](integrations/gmit/tests/test_study_generation.py)

## D-003 · Cross facilitator act availability with patient orientation

Use Task only or Task + Social with A/B pairings Buddy/Buddy, Buddy/Individualist,
and Individualist/Individualist. Both patients have the OPEN v2 persona.
Willingness to change one's own diet and willingness to engage with a peer
are distinct. Keeping the former fixed lets observers judge the effects of the
latter. The mixed pairing fixes A as Buddy and B as Individualist. Both
facilitator conditions use the same eight task acts. Task + Social may also
use the six social or floor-management acts. [Act mapping](docs/gmit/CONDITIONS.md)

## D-004 · Vary how the patient responds to a peer

Both patients speak as peers, retain their own background and choices, and can
answer a direct question politely. A Buddy often picks up something specific
the other patient said. An Individualist normally develops their own experience
and avoids unsolicited encouragement, advice, or follow-up. Both can disagree.
These parallel instructions vary peer orientation while giving both roles the
same expectations for courtesy and autonomy. In the fixed A–B–facilitator
order, B can respond immediately to A, whereas A generally hears the
facilitator before responding to B. Interpret peer responses in light of each
role's opportunities.

**Status.** The approved English prompts are in the study generator. Both roles
receive the same private GMIT examples for style. Whether the model produces
the intended behavioral difference consistently remains open. D-013 covers
one incomplete mixed-pair pilot. [Study prompts](integrations/gmit/study_prompts.py) · [Pure asset provenance](docs/gmit/PURE.md)

## D-005 · Use four blocks of five cycles

Use Engaging, Focusing, Evoking, and Planning, with five A–B–facilitator cycles
in each block. This provides 15 speaking opportunities per phase and a common
sampling frame. The opening plus 20 cycles gives 61 positions. A facilitator
who yields the floor contributes no speech at that position. Five cycles is a
stimulus-design choice. The feasibility of obtaining an eligible window in
every assigned phase remains to be measured. [MI processes](https://motivationalinterviewing.org/node/11216) · [Study schedule](integrations/gmit/study_generation.py)

## D-006 · Keep a flexible speech-length target

Aim for 14–23 English words in a substantive question, reflection, or personal
contribution. Allow short acknowledgments and longer narratives or explanations.
The playback path enforces a separate maximum of 160 characters including
spaces to keep each study contribution in one playback segment.

**Rationale.** In our calculation on 110 high-quality public AnnoMI
demonstrations, we removed bracketed directions, counted English words with
contractions as one word, and merged adjacent contributions by the same speaker
within a session. The table gives empirical percentiles across turns.

| Role | Speaking turns | Mean words | Median | 5th–95th percentiles | Turns with 14–23 words |
| --- | ---: | ---: | ---: | ---: | ---: |
| Therapist | 4,425 | 16.28 | 10 | 1–55 | 17.0% |
| Client | 4,383 | 15.16 | 7 | 1–56 | 15.1% |

In the original annotated units the median was 14 words for therapist questions
and reflections, 15 for client change talk, 16.5 for sustain talk, and 28 for
therapist input. These differences motivate a target that depends on what the
speaker is doing. The descriptive figures come from dyadic demonstrations.
[Fixed AnnoMI dataset](https://github.com/uccollab/AnnoMI/blob/42936645ec3857a9c84ab296a36a3c34b779ef49/AnnoMI-simple.csv) · [Wu et al., AnnoMI](https://doi.org/10.3390/fi15030110)

## D-007 · Reuse six red-meat-reduction scenarios across all conditions

Each fictional card gives the patients distinct routines and obstacles. They
choose their own responses and goals. Reusing the same starting facts across
conditions holds the practical problem constant. The studies below support the
types of barriers. The individual schedules, meals, and combinations are study
design choices.

| Card | Rationale for A | Rationale for B | Evidence |
| --- | --- | --- | --- |
| 1 | Short preparation time makes familiar dinners attractive. | A recurring meal with friends gives a food choice social value. | [OPTIMISE](https://pmc.ncbi.nlm.nih.gov/articles/PMC9793298/) |
| 2 | Caregiving leaves less time to negotiate different tastes. | Time pressure makes a familiar takeaway an easy choice after commuting. | [Family meal negotiations](https://doi.org/10.1016/j.appet.2024.107213) · [OPTIMISE](https://pmc.ncbi.nlm.nih.gov/articles/PMC9793298/) |
| 3 | Short lunch breaks, nearby options, and colleagues shape workplace meals. | Feeding several adults makes shared preferences and leftovers consequential. | [Workplace meals](https://pubmed.ncbi.nlm.nih.gov/35760204/) · [OPTIMISE](https://pmc.ncbi.nlm.nih.gov/articles/PMC9793298/) |
| 4 | Gym routines can shape beliefs about which meals feel filling. | Shift timing and limited overnight food access constrain choice. | [UK meat-reduction interviews](https://doi.org/10.3390/su10072307) · [Night-shift interviews](https://doi.org/10.1038/s41598-022-19582-x) |
| 5 | Group ordering can make an individual preference harder to act on. | Budget, familiar recipes, and reuse of leftovers affect household choices. | [Workplace meals](https://pubmed.ncbi.nlm.nih.gov/35760204/) · [Household food budgets](https://www.cambridge.org/core/journals/social-policy-and-society/article/abs/taste-of-the-end-of-the-month-and-how-to-avoid-it-coping-with-restrained-food-budgets-in-a-scandinavian-welfare-state-context/DA16EF6DBE70F1C27BA09C7F680C54A0) |
| 6 | Familiar dishes reduce the work of planning for visiting family. | Restaurant habits and confidence with ingredients shape which changes feel feasible. | [UK meat-reduction interviews](https://doi.org/10.3390/su10072307) · [OPTIMISE](https://pmc.ncbi.nlm.nih.gov/articles/PMC9793298/) |

## D-008 · Give both facilitator conditions the same MI core

Ground each response in what the patients have actually said. Respect autonomy,
explore each person's own reasons for and against change, seek permission
before giving unsolicited information or advice, and leave practical planning
to the Planning block. Both conditions can reflect a difficulty accurately.
Explicit empathy, encouragement, reassurance, greeting and backchanneling
belong to the social menu. This lets both facilitators listen accurately while
keeping the experimental difference observable. The shared and condition-specific
instructions are implemented. [MI skills and processes](https://motivationalinterviewing.org/node/11216) · [Facilitator prompts](integrations/gmit/study_prompts.py)

## D-009 · Reject out-of-condition facilitator speech before transcript acceptance

A selected task label cannot detect praise attached to an otherwise valid
question. For each generated Task-only facilitator candidate, a separate call
to the same model classifies all acts in the proposed utterance using only
prior spoken turns and the candidate. The selected label and condition are
withheld. Code accepts a definite verdict only when every identified act is
among the eight task acts and the originally selected act is present.

A mixed, uncertain, missing, or invalid verdict rejects the candidate. The
generator retains the speaker, slot, and selected act for up to six speech
attempts in total. Exhaustion stops the session before publishing a replay
bundle. The private journal records verdicts, reasons, and seeds. The fixed
opening, patient turns, and Task + Social turns are outside this check.

**Evidence.** Offline tests cover acceptance, rejection, retry, and failure.
The first real-model pilot (D-013) exercised all four paths. Independent
calibration of the classifier on overlapping task acts and implicit social
acts remains open. [Study generator](integrations/gmit/study_generation.py) · [Regression tests](integrations/gmit/tests/test_study_generation.py)

## D-010 · Blind the clip reviewer and separate opportunity from uptake

Choose a fixed reviewer from a different model family than the Qwen generator.
Give it neutral turn IDs, speakers, and speech, withholding conditions, act
labels, and assigned phases. It can read the full transcript to locate stages.
To assess whether a contribution offers a response opportunity, show only the
prefix ending at that contribution. Separately check that another speaker has
a later complete turn in the window. A listener who changes the subject still
had an opportunity to respond. Selecting for actual uptake would select on the
behavior observers are being asked to rate.

**Status.** Approved for clip selection. The exact reviewer checkpoint, the
prefix-only implementation, and human signoff are pending. This reviewer serves
a different purpose from the generation-time check in D-009.

## D-011 · Select two continuous clips per session by a fixed rule

Six scenarios × six conditions × two independent sessions gives 72 sessions.
Assign two different phases per session for a target of 144 clips. Within each
assigned phase, use complete speech boundaries, a duration of 75–90 seconds,
at least two contributions from each of the three speakers, and the opportunity
defined in D-010. Exclude the common opening. Select the eligible window nearest
the phase midpoint, breaking ties by earlier start. Record missing windows and
any human overrides. A blinded human signs off before release.

**Rationale and status.** A fixed rule reduces the risk that knowing a
condition or seeing an appealing exchange influences which clip observers
receive. Describe selection and actual deviations in the study methods.
Observer materials conceal condition labels. These rules come from page 4
of the study protocol slides. Formal selection and signoff are pending.

## D-012 · Use the full seated scene and uncaptioned recordings for observers

Keep all three actors visible, use Azure Speech Jenny for B and the established
CereProc voices for A and the facilitator. Capture study clips without visible
subtitles. Enable MeaningMiner and hand protection for semantic gestures.
The shared framing keeps listeners' behavior visible, the voice choice helps
observers distinguish the roles, and removing captions keeps judgments grounded
in the audiovisual interaction. Rehearsals established playback feasibility.
The formal recordings still require their own audio, timing and visual checks.
[Study recording settings](docs/gmit/SUBTITLES.md) · [MeaningMiner](docs/gmit/MEANING_MINER.md)

## D-013 · Review one pilot before generating the formal sessions

On 2026-12-03, the study owner requested a single Task-only session with A as
Buddy and B as Individualist. The pilot uses the first scenario card and has a
separate session ID and seed. Reviewing its full dialogue alongside every
rejected attempt lets the study owner assess peer orientation, speaking order,
and how the Task-only check handles mixed or misclassified acts. The 72 formal
sessions await that review. The private journal retains rejected wording and
the reason at the original position, including format failures and unchanged
wording resubmitted in valid JSON.

The pilot used the official BF16 weights at revision
`37561816e66b5b9153b1b64c10968c18c1e6f4a0` with vLLM 0.19.1, two RTX A6000
GPUs and thinking disabled. The generator and semantic check used the same
model. [Pinned model](https://huggingface.co/Qwen/Qwen3.8-27B/tree/37561816e66b5b9153b1b64c10968c18c1e6f4a0) · [Generation and acceptance rules](integrations/gmit/study_generation.py)

**Pilot outcome.** The run accepted 48 of 61 planned positions. At position 49,
the first facilitator turn in Planning, three candidates failed JSON parsing
and three passed parsing but lacked the selected `PLAN_WITH_PATIENT` according
to the classifier. The six-attempt rule stopped generation. Earlier, the
classifier had rejected three candidates for encouragement alongside reflection
across two positions. A near-identical rephrasing passed at one of these
positions. The owner will review the private journals before deciding whether
to revise the prompts or classifier. This incomplete pilot is excluded from
the formal sessions.
