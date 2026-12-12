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

[Model card](https://huggingface.co/Qwen/Qwen3.8-27B)

## D-002 · Give everyone the same opening

The program supplies one fixed facilitator greeting before the experimental
body. Record it as `fixed_opening` and exclude it from clip selection. This
gives the six conditions the same starting point and permits a common greeting
in Task only.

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

## D-005 · Use four blocks of five cycles

Use Engaging, Focusing, Evoking, and Planning, with five A–B–facilitator cycles
in each block. This provides 15 speaking opportunities per phase and a common
sampling frame. The opening plus 20 cycles gives 61 positions. A facilitator
who yields the floor contributes no speech at that position. Five cycles is a
stimulus-design choice. [MI processes](https://motivationalinterviewing.org/node/11216)

## D-006 · Keep a flexible speech-length target

Aim for 14–23 English words in a substantive question, reflection, or personal
contribution. Allow short acknowledgments and longer narratives or explanations.
Set an absolute maximum of 160 characters including spaces so each study
contribution remains one playback segment.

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
keeping the experimental difference observable.
[MI skills and processes](https://motivationalinterviewing.org/node/11216)

## D-009 · Reject out-of-condition facilitator speech before transcript acceptance

After the common fixed opening (D-002), the Task-only condition applies to
the facilitator's spoken words. A Task-only turn that contains
social content such as praise, encouragement, reassurance, greeting, or
backchanneling cannot enter an experimental transcript. The selected
facilitator act may be checked separately when reviewing the completed drafts.

Generate complete drafts for all scenario-condition cells first, then review
the drafts together for Task-only compliance and the selected acts. This keeps
the condition definition distinct from the engineering mechanism used to
identify a possible violation.

## D-010 · Blind the clip reviewer and separate opportunity from uptake

Choose a fixed reviewer from a different model family than the Qwen generator.
Give it neutral turn IDs, speakers, and speech, withholding conditions, act
labels, and assigned phases. It can read the full transcript to locate stages.
To assess whether a contribution offers a response opportunity, show only the
prefix ending at that contribution. Separately check that another speaker has
a later complete turn in the window. A listener who changes the subject still
had an opportunity to respond. Selecting for actual uptake would select on the
behavior observers are being asked to rate.

## D-011 · Select two continuous clips per session by a fixed rule

Six scenarios × six conditions × two independent sessions gives 72 sessions.
Assign two different phases per session for a target of 144 clips. Within each
assigned phase, use complete speech boundaries, a duration of 75–90 seconds,
at least two contributions from each of the three speakers, and the opportunity
defined in D-010. Exclude the common opening. Select the eligible window nearest
the phase midpoint, breaking ties by earlier start. Record missing windows and
any human overrides. A blinded human signs off before release.

**Rationale.** A fixed rule reduces the risk that knowing a condition or seeing
an appealing exchange influences which clip observers receive. Observer
materials conceal condition labels. These rules come from page 4 of the study
protocol slides.

## D-012 · Use the full seated scene and uncaptioned recordings for observers

Keep all three actors visible, use Azure Speech Jenny for B and the established
CereProc voices for A and the facilitator. Capture study clips without visible
subtitles. Enable MeaningMiner and hand protection for semantic gestures.
The shared framing keeps listeners' behavior visible, the voice choice helps
observers distinguish the roles, and removing captions keeps judgments grounded
in the audiovisual interaction. [Study recording settings](docs/gmit/SUBTITLES.md) · [MeaningMiner](docs/gmit/MEANING_MINER.md)

## D-013 · Review phase boundaries in all 72 frozen transcripts

Give human phase reviewers all 72 transcripts under neutral review IDs. Each
transcript contains the original speech in order, labeled by speaker and turn.
Withhold the condition, assigned phase, candidate clip windows and automated
judgments. For each of the four MI phases, reviewers mark the first turn with
sustained evidence, or record that the phase is absent or uncertain. They can
also note phases that recur or appear out of order.

**Rationale.** Reviewing every session gives each condition the same coverage.
Withholding the automated boundaries lets reviewers judge from the conversation
itself. Keep the independent judgments alongside the automatic review so any
change to a candidate window can be traced under D-011.

## D-014 · Re-record Individualist clips with distinct nonverbal rules

*Decided 2026-12-09.* An Individualist patient looks only at the facilitator
while speaking. It turns smoothly toward the facilitator before speaking and
keeps that target throughout the turn. It makes no midpoint switch and does not
turn early toward the next speaker. When the other patient speaks, an
Individualist may look at that patient but does not nod. It still nods to the
facilitator. A suppressed nod is not reassigned to another listener, and the
opportunity still counts toward the nod schedule. Blinking is unchanged, and
small eye movements are not added.

Re-record all 48 sessions that include an Individualist (C2, C3, C5 and C6),
yielding 96 clips. Keep each clip's transcript, speech audio and window.
Reuse B's recorded Jenny audio. Replay each full session so that earlier
behavior state is preserved, but capture only the span covering both clips.
The three sessions revised on 8–9 December use their revised transcripts and
windows. The 48 Buddy/Buddy clips (C1, C4) are unchanged.

**Rationale.** In the original recordings, the two patient orientations
differed in speech but not in nonverbal behavior. Holding everything except
gaze and nods constant lets observers' ratings reflect the orientation
manipulation rather than incidental differences in text, timing or voice.
Blinded human sign-off is still required before clips are released.
[Matched nonverbal recordings](docs/gmit/REPLAY.md)

## D-015 · Return an Individualist listener's gaze to the facilitator

*Decided 2026-12-10; revises part of D-014.* When the other patient starts
speaking, an Individualist listener looks at that patient for about 1.5 seconds
and then turns back to the facilitator. It keeps looking at the facilitator
until the other patient finishes, arriving there at least about one second
before the utterance ends, as if waiting for the facilitator to respond. For an
utterance shorter than about 2.5 seconds, it glances at the speaker only
briefly before turning back. A Buddy listener is unchanged and looks at the
other patient until that patient finishes. All other D-014 rules remain: an
Individualist looks only at the facilitator while speaking, makes no midpoint
switch, does not nod to the other patient, and a suppressed nod is not
reassigned.

The rule applies to the v2 clip set, rendered from new transcripts with the
updated listener nods (about 15 degrees over 0.6 to 0.8 seconds) and Azure
voices for all three characters.

**Rationale.** The 10 December clip audit found that, under D-014, an
Individualist listening to the other patient looked at that patient 93% of the
time, the same as a Buddy. Gaze therefore did not distinguish the two
orientations while the other patient spoke.

*Addendum, 2026-12-11.* For an utterance by the other patient of about 4 s or
longer, an Individualist listener looks at the speaker for about 1.5 s, turns to
the facilitator, and then looks back at the speaker for about 1 s every
about 3 s, always looking at the facilitator during the last 1.5 s of the
utterance. The glance times follow from the utterance duration alone, with no
random choice, so repeated renderings are identical. A glance that would
overlap another gaze movement, such as the speaker's name turn or end-of-turn
handoff, is omitted. Shorter utterances keep the D-015 pattern. Buddy listeners,
D-014 and D-016 are unchanged. *Rationale:* in the II preview, an Individualist
that glanced at the speaker only at the start and then stared at the
facilitator looked unnatural; the share of time spent looking at the other
patient stays below 40%.

*Second addendum, 2026-12-11; supersedes the first addendum (commit 5532e450)
and the 1.5 s look-then-return pattern above.* While the other patient speaks,
an Individualist listener looks at that patient by default, turning after the
usual listener delay. During the last 1.2 s of the utterance it is already
looking at the facilitator, as if waiting for the facilitator to respond. For
an utterance of about 6 s or longer it adds one glance of about 1 s at the
facilitator midway and then looks back at the speaker; the glance time follows
from the utterance duration alone, and a glance that would overlap another gaze
movement, such as a name turn or end-of-turn handoff, is omitted. When the
utterance is too short to turn to the speaker and then to the facilitator, the
listener looks at the facilitator directly. Buddy listeners, D-014 and D-016
are unchanged. *Rationale:* in the II preview the Individualist still spent too
much time looking at the facilitator; looking at the speaker by default with a
facilitator glance before the end keeps the orientation signal while looking
natural (expected share of time on the other patient about 60%).

## D-016 · Let the speaker look at the person addressed

*Decided 2026-12-11; extends D-014 and D-015.* When a Buddy patient speaks to
the other patient, it looks at that patient from the start of the utterance
and does not look away midway. At the end it turns to the next speaker as
before; if the next speaker is the patient addressed, it keeps looking at them.
A Buddy utterance is addressed to the other patient when its dialogue act is
PEER_UPTAKE, PEER_QUESTION or PEER_BUILD, or when the turn review marks it as
referring to the other patient. When the facilitator addresses one patient by
name (address A or B), the facilitator likewise looks at that patient from the
start and turns to the next speaker at the end. Utterances addressed to the
whole group, and a Buddy's other utterances, keep the existing gaze pattern
(start with one person, switch to the other midway in long utterances). An
Individualist is unchanged: while speaking it looks only at the facilitator,
including brief answers to the other patient's question. Listener gaze,
including D-015, is unchanged.

The addressee is taken from the existing act, address and review fields of
the dialogue record and carried into the replay; the dialogue text is not
changed.

**Rationale.** In the 11 December preview, a Buddy saying "Laura, ..." did not
look at Laura, because the speaker's gaze targets were chosen by turn order
rather than by whom the utterance addressed.

*Addendum, 2026-12-11.* The facilitator also turns toward each patient whose
name it says, in every utterance, whether addressed to one patient or to the
group. The turn starts about 0.2 s before the name, as timed by the speech
synthesizer's word bookmarks, and the facilitator keeps looking at that person
until the next name or the end-of-turn handoff. Before the first name, an
utterance addressed to one patient starts on that patient and a group
utterance follows the existing pattern. An utterance with names makes no
midpoint switch. The end-of-turn handoff is omitted when it would follow the
last name turn by less than about 0.5 s; the facilitator then keeps looking at
the last person named. When a name opens the utterance, the facilitator turns
to that person at the end of the preceding turn. Buddy and Individualist gaze
are unchanged.

*Second addendum, 2026-12-12 (approved by the user after viewing six preview
clips).* The first patient to speak after a facilitator utterance starts by
looking at the facilitator when the utterance has no addressee. In a long
utterance the speaker still switches to the other patient midway, and the
end-of-turn handoff is unchanged. This affects Buddies only, because an
Individualist already looks at the facilitator while speaking (D-014). The
dialogue act PEER_SHARE, a Buddy telling something of its own to the other
patient, is a peer act: like PEER_UPTAKE, PEER_QUESTION and PEER_BUILD it
addresses the other patient. *Rationale:* a patient named by the facilitator
now answers first, and about half of these answers started by looking at the
other patient because the first gaze target alternated with turn number.
*Reference:* local render specification, SHA-256 prefix `16faed33`.

## D-017 · Let the task-and-social facilitator nod more

*Decided 2026-12-11.* In the task-and-social conditions (C1-C3), the
facilitator nods to the patient who is speaking: once in an utterance of about
2 s or longer and twice in one of about 5 s or longer, at least 1.5 s apart,
never in the last second of the utterance. The nod times follow from the
utterance duration alone, and each nod has the v2 size and speed (15 degrees
over 18 frames). In the task-only conditions (C4-C6) the facilitator's nods
follow the existing rule. Patients' nods and all gaze rules (D-014, D-015,
D-016) are unchanged, and nodding does not change the gaze target. No smiling
is added.

**Rationale.** The two facilitator conditions differed only in wording, and
collaborators found the difference weak. More frequent listener nods are a
nonverbal cue of social attention that leaves the task content and gaze
manipulations untouched.

*Revision, 2026-12-12 (approved by the user after viewing six preview clips);
supersedes the two-nod rule above.* In C1-C3 the facilitator nods once in each
patient utterance of about 2 s or longer, whatever its length, and never in
the last second. Nod size, speed and deterministic timing, and the task-only
rule, are unchanged. *Rationale:* two nods per utterance gave about 15 nods per
minute of patient speech, which looked too frequent. With one nod, the six
previews had 7.6 nods per minute in task-and-social clips and 3.4 in task-only
clips, still above the required factor of two. *Reference:* local render
specification, SHA-256 prefix `16faed33`.
