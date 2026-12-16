import java.lang.reflect.Method;
import java.lang.reflect.Proxy;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.Map;
import java.util.Random;
import java.util.Set;
import java.util.concurrent.ConcurrentHashMap;

/** Bounded listener eye/head tracking for the existing seated Autodesk avatars. */
public final class ListenerGaze {
    private static final String[] ACTORS = {"facilitator", "patient-a", "patient-b"};
    private static final Map<String, Actor> actors = new ConcurrentHashMap<>();
    private static final Map<String, Integer> nodOpportunities = new java.util.HashMap<>();
    private static Set<String> individualists = Collections.emptySet();
    private static final boolean ENABLED = enabled("gmit.gaze.enabled");
    private static final boolean HEAD = enabled("gmit.gaze.head");
    private static final boolean EYES = enabled("gmit.gaze.eyes");
    private static final boolean BACKCHANNEL = Boolean.parseBoolean(System.getProperty("gmit.gaze.backchannel", "true"));
    private static final int FRAME_MILLIS = 40; // Greta Constants.FRAME_DURATION_MILLIS (25 fps).
    private static final int LISTENER_DELAY_MILLIS = 200;
    private static final int MIDPOINT_MIN_MILLIS = 3500;
    private static final int MIDPOINT_TRANSITION_FRAMES = 28;
    private static final int TRANSITION_FRAMES = 18;
    private static final int HANDOFF_TRANSITION_FRAMES = 18;
    private static final int NOD_DURATION_FRAMES = 34; // 1.36 seconds: visible but still a single conversational bob.
    private static final int NOD_SETTLE_FRAMES = 2;
    private static final double NOD_PITCH_RADIANS = Math.toRadians(10);
    private static final int NOD_TRIGGER_DENOMINATOR = 8;
    private static final int NOD_TRIGGER_NUMERATOR = 7;
    // Opt-in v2 nonverbal profile (gmit.nonverbal=v2; RENDER_SPEC v2, D-015): a shorter, deeper nod,
    // Individualist listener gaze that returns to the facilitator, and per-turn plans anchored to the
    // audio start frame so that an identical turn always receives an identical plan.
    private static final int V2_NOD_DURATION_FRAMES = 18; // 0.72 seconds.
    private static final double V2_NOD_PITCH_RADIANS = Math.toRadians(15);
    static final int IND_LISTEN_RETURN_FRAMES = 37;  // Start returning ~1.5 s after starting to turn toward the speaker.
    static final int IND_LISTEN_ARRIVE_LEAD_FRAMES = 25; // Arrive at the facilitator at least 1 s before the speech ends.
    static final int IND_LISTEN_MIN_GLANCE_FRAMES = 3;
    // D-015 second addendum (supersedes the 1.5 s look and the mid-utterance look-backs): an Individualist
    // listener looks at the speaking patient by default, is on the facilitator for the last 1.2 s, and in
    // utterances of 6 s or more glances at the facilitator once for ~1 s midway.
    static final int IND_FINAL_FACILITATOR_FRAMES = 30;    // last 1.2 s on the facilitator
    static final int IND_LONG_UTTERANCE_FRAMES = 150;      // 6 s
    static final int IND_GLANCE_TURN_FRAMES = 12;          // 0.48 s turn each way
    static final int IND_GLANCE_HOLD_FRAMES = 25;          // ~1 s on the facilitator
    static final int IND_GLANCE_SHIFT_FRAMES = 40;         // alternative glance positions when the centre overlaps
    // D-017: in task-and-social sessions the facilitator nods to the speaking patient on a fixed schedule:
    // once from ~2 s, twice from ~5 s (>= 1.5 s apart), never in the last second. These nods are not
    // counted as nod opportunities, and a random facilitator nod in such a turn is replaced (still counted),
    // so patients' nods stay exactly as they are without D-017.
    static final int TS_ONE_NOD_FRAMES = 50;               // 2 s
    static final int TS_TWO_NODS_FRAMES = 125;             // 5 s
    static final int TS_NOD_GAP_FRAMES = 38;               // >= 1.5 s between the two nods
    static final int TS_END_FREE_FRAMES = 25;              // no nod in the last second
    private static boolean taskSocialFacilitator;
    // CONTINGENCY 6 (prepared switch): GRETA_GMIT_D017_SINGLE_NOD=1 limits D-017 to one nod per utterance.
    // Study revision 2026-12-16: the task-only facilitator does not nod while a patient speaks (v2 only).
    private static boolean taskOnlyNoNod = "1".equals(System.getenv("GRETA_GMIT_TASK_ONLY_NO_NOD"));
    private static boolean d017SingleNod = "1".equals(System.getenv("GRETA_GMIT_D017_SINGLE_NOD"));
    // Prepared switch, off by default: GRETA_GMIT_ANSWER_FACILITATOR_FIRST=1 makes the first patient after a
    // facilitator utterance start on the facilitator when the utterance has no addressee (v2 only).
    private static boolean answerFacilitatorFirst = "1".equals(System.getenv("GRETA_GMIT_ANSWER_FACILITATOR_FIRST"));
    private static boolean v2 = "v2".equals(System.getProperty("gmit.nonverbal"));
    // v2: the speaker starts turning 4 frames (160 ms) after speech onset. Gaze is scheduled once the
    // audio has started (0-2 frames late), so this keeps every planned frame in the future and the
    // whole plan a function of the audio start alone. Listeners keep their 200 ms (5-frame) delay.
    static final int V2_SPEAKER_DELAY_FRAMES = 4;
    // D-016 addendum: the facilitator turns to each named patient 0.2 s before the name with a
    // 0.48 s movement (on target ~0.28 s after the name starts) and drops an end handoff that would
    // follow the last name turn by less than 0.5 s.
    static final int NAME_LEAD_FRAMES = 5;
    static final int NAME_TRANSITION_FRAMES = 12;
    static final int NAME_HANDOFF_GAP_FRAMES = 13;

    /** A patient's name spoken in a facilitator utterance: onset (ms after speech start) and target. */
    static final class Mention {
        final long offsetMillis; final String target; final String name;
        Mention(long offsetMillis, String target, String name) { this.offsetMillis = offsetMillis; this.target = target; this.name = name; }
    }

    /**
     * True when a name comes before the speaker's opening gaze movement could finish (about the first
     * second): the facilitator then turns to that person at the end of the previous utterance instead.
     */
    static boolean nameNeedsPreTurn(long offsetMillis) {
        return (int)((offsetMillis + FRAME_MILLIS - 1) / FRAME_MILLIS) - NAME_LEAD_FRAMES < V2_SPEAKER_DELAY_FRAMES + TRANSITION_FRAMES;
    }
    private static int planAnchor;
    private static volatile Throwable failure;
    private static String speaker;
    private static Method currentFrame;

    private ListenerGaze() { }
    private static boolean enabled(String property) { return Boolean.parseBoolean(System.getProperty(property, "true")); }

    public static synchronized void install(Map<String, Object> objects) throws Exception {
        if (!ENABLED) { System.out.println("GMIT_GAZE disabled"); return; }
        if (!actors.isEmpty()) throw new IllegalStateException("Listener gaze already installed");
        failure = null;
        String orientation = System.getenv("GRETA_GMIT_INDIVIDUALISTS");
        Set<String> selected = new java.util.HashSet<>();
        if (orientation != null && !orientation.isEmpty()) for (String id : orientation.split(",", -1)) {
            if (!("patient-a".equals(id) || "patient-b".equals(id)) || !selected.add(id))
                throw new IllegalArgumentException("Invalid Individualist actor: " + id);
        }
        individualists = selected;
        try {
            for (String id : ACTORS) {
                Actor actor = new Actor(id, objects.get("gmit-" + id + "-avatar"), objects.get("gmit-" + id + "-lipblender"));
                actors.put(id, actor);
                actor.install();
            }
            System.out.println("GMIT_GAZE installed head=" + HEAD + " eyes=" + EYES);
        } catch (Exception error) { close(); throw error; }
    }

    /** Preview-compatible immediate listener focus; the speaker remains neutral. */
    public static synchronized void focus(String activeSpeaker) throws Exception {
        checkHealthy();
        if (actors.isEmpty() || activeSpeaker.equals(speaker)) return;
        Actor target = actors.get(activeSpeaker);
        if (target == null) throw new IllegalArgumentException("Unknown gaze speaker: " + activeSpeaker);
        int now = ((Number)currentFrame.invoke(null)).intValue();
        for (Actor listener : actors.values()) if (listener != target) {
            listener.shift(now, gazeAngles(listener, target), TRANSITION_FRAMES);
            listener.publishTransition(now, now + 24);
            GazeModiffAdapter.scheduleTarget(listener.id, target.id, now + 1);
        }
        speaker = activeSpeaker;
    }

    /**
     * Schedule gaze from the Audio's Greta Timer timestamps, never from BML dispatch.
     * The speaker turns at speech start; listeners begin no earlier than 200 ms later.
     */
    public static synchronized void scheduleSpeech(String activeSpeaker, String speakerPeer,
                                                    long audioStartMillis, long audioEndMillis) throws Exception {
        scheduleSpeech(activeSpeaker, speakerPeer, null, audioStartMillis, audioEndMillis,
                stableSeed(activeSpeaker, speakerPeer, audioStartMillis, audioEndMillis));
    }

    /** Schedules a bounded speech interval, including an optional actual next-speaker handoff. */
    public static synchronized void scheduleSpeech(String activeSpeaker, String speakerPeer, String nextSpeaker,
                                                    long audioStartMillis, long audioEndMillis) throws Exception {
        scheduleSpeech(activeSpeaker, speakerPeer, nextSpeaker, audioStartMillis, audioEndMillis,
                stableSeed(activeSpeaker, speakerPeer, audioStartMillis, audioEndMillis));
    }

    /**
     * `seed` is supplied by the caller from stable session/event data so that a replay
     * has the same bounded backchannel timing on every run.
     */
    public static synchronized void scheduleSpeech(String activeSpeaker, String speakerPeer, String nextSpeaker,
                                                    long audioStartMillis, long audioEndMillis, long seed) throws Exception {
        scheduleSpeech(activeSpeaker, speakerPeer, nextSpeaker, audioStartMillis, audioEndMillis, seed, null);
    }

    /** As above; under the v2 profile a non-null addressee directs the speaker's gaze (D-016). */
    public static synchronized void scheduleSpeech(String activeSpeaker, String speakerPeer, String nextSpeaker,
                                                    long audioStartMillis, long audioEndMillis, long seed,
                                                    String addressee) throws Exception {
        scheduleSpeech(activeSpeaker, speakerPeer, nextSpeaker, audioStartMillis, audioEndMillis, seed, addressee,
                Collections.<Mention>emptyList(), null);
    }

    /**
     * v2 (D-016 addendum): {@code mentions} are the facilitator's spoken patient names in this utterance;
     * {@code preTurnTarget} is the patient named at the very start of the facilitator's next utterance,
     * looked at from the end of this one.
     */
    public static synchronized void scheduleSpeech(String activeSpeaker, String speakerPeer, String nextSpeaker,
                                                    long audioStartMillis, long audioEndMillis, long seed,
                                                    String addressee, List<Mention> mentions, String preTurnTarget) throws Exception {
        if (!v2) { addressee = null; mentions = Collections.emptyList(); preTurnTarget = null; } // v1 behavior is unchanged
        checkHealthy();
        if (actors.isEmpty()) return;
        requireActor(activeSpeaker, "speaker");
        requireActor(speakerPeer, "speaker peer");
        if (activeSpeaker.equals(speakerPeer)) throw new IllegalArgumentException("Speaker cannot gaze at self: " + activeSpeaker);
        if (nextSpeaker != null) {
            requireActor(nextSpeaker, "next speaker");
            if (nextSpeaker.equals(activeSpeaker)) nextSpeaker = null; // A chunk continuation is not a handoff.
        }
        if (audioEndMillis <= audioStartMillis || audioEndMillis - audioStartMillis > 15000)
            throw new IllegalArgumentException("Gaze requires a bounded audio interval of at most 15 seconds");
        int now = ((Number)currentFrame.invoke(null)).intValue();
        if (v2) {
            // Anchor the plan to the audio start frame: the same turn yields the same relative plan
            // regardless of the absolute Timer time (and so in full and partial replays alike).
            long duration = audioEndMillis - audioStartMillis;
            int anchor = frameAtOrAfter(audioStartMillis);
            audioStartMillis = (long)anchor * FRAME_MILLIS;
            audioEndMillis = audioStartMillis + duration;
            boolean floored = now > anchor + V2_SPEAKER_DELAY_FRAMES - 1;
            now = Math.max(now, anchor + V2_SPEAKER_DELAY_FRAMES - 1);
            planAnchor = anchor;
            System.out.println("GMIT_GAZE nod_counts_before speaker=" + activeSpeaker
                    + " facilitator=" + nodCount(nodOpportunities, "facilitator")
                    + " patient-a=" + nodCount(nodOpportunities, "patient-a")
                    + " patient-b=" + nodCount(nodOpportunities, "patient-b")
                    + " duration_ms=" + duration + " anchor_floored=" + floored);
        }
        TimingPlan plan = planTiming(activeSpeaker, speakerPeer, nextSpeaker, audioStartMillis, audioEndMillis, seed, now,
                nodOpportunities, addressee, mentions);
        plan = applyOrientation(plan, activeSpeaker, nextSpeaker, individualists);
        plan = applyFacilitatorNods(plan, activeSpeaker, taskSocialFacilitator);
        plan = withoutFacilitatorNods(plan, activeSpeaker, v2 && taskOnlyNoNod && !taskSocialFacilitator);
        if (preTurnTarget != null && "facilitator".equals(nextSpeaker) && !"facilitator".equals(activeSpeaker)) {
            validateActorId(preTurnTarget, "pre-turn target");
            List<TimingEvent> withPreTurn = new ArrayList<>(plan.events());
            withPreTurn.add(TimingEvent.gaze("facilitator-name-pre-turn", "facilitator", preTurnTarget, plan.endFrame, TRANSITION_FRAMES));
            plan = new TimingPlan(plan.speakerFrame, plan.listenerFrame, plan.endFrame, plan.handoffFrame, withPreTurn);
        }
        if (v2) for (Mention mention : mentions)
            System.out.println("GMIT_GAZE name_mention speaker=" + activeSpeaker + " name=" + mention.name + " target=" + mention.target
                    + " name_ms=" + mention.offsetMillis + " name_rel_frame=" + ((mention.offsetMillis + FRAME_MILLIS - 1) / FRAME_MILLIS)
                    + " pre_turn=" + nameNeedsPreTurn(mention.offsetMillis));
        for (TimingEvent event : plan.events()) schedule(plan, event);
        speaker = activeSpeaker;
        System.out.println("GMIT_GAZE scheduled speaker=" + activeSpeaker + " peer=" + speakerPeer
                + " audio_start_ms=" + audioStartMillis + " audio_end_ms=" + audioEndMillis
                + " seed=" + seed + " listener_frame=" + plan.listenerFrame
                + " listener_transition_delta_ms=" + (plan.listenerFrame < 0 ? -1 : (long)plan.listenerFrame * FRAME_MILLIS - audioStartMillis)
                + " next_speaker=" + (nextSpeaker == null ? "unknown" : nextSpeaker)
                + " handoff_frame=" + plan.handoffFrame + " nod_count=" + plan.nodCount()
                + (v2 ? " addressee=" + (addressee == null ? "none" : addressee) : ""));
    }

    static TimingPlan planTiming(String activeSpeaker, String speakerPeer, String nextSpeaker,
                                 long audioStartMillis, long audioEndMillis, long seed, int now) {
        return planTiming(activeSpeaker, speakerPeer, nextSpeaker, audioStartMillis, audioEndMillis,
                seed, now, Collections.<String, Integer>emptyMap());
    }

    /** A snapshot of scheduled nod counts keeps planning deterministic and session-local. */
    static TimingPlan planTiming(String activeSpeaker, String speakerPeer, String nextSpeaker,
                                 long audioStartMillis, long audioEndMillis, long seed, int now,
                                 Map<String, Integer> nodCounts) {
        return planTiming(activeSpeaker, speakerPeer, nextSpeaker, audioStartMillis, audioEndMillis, seed, now, nodCounts, null);
    }

    /**
     * With an addressee (v2, D-016) the speaker looks at that person from speech onset, makes no
     * midpoint switch, and turns to the next speaker at the end unless the next speaker is the addressee.
     */
    static TimingPlan planTiming(String activeSpeaker, String speakerPeer, String nextSpeaker,
                                 long audioStartMillis, long audioEndMillis, long seed, int now,
                                 Map<String, Integer> nodCounts, String addressee) {
        return planTiming(activeSpeaker, speakerPeer, nextSpeaker, audioStartMillis, audioEndMillis, seed, now, nodCounts,
                addressee, Collections.<Mention>emptyList());
    }

    static TimingPlan planTiming(String activeSpeaker, String speakerPeer, String nextSpeaker,
                                 long audioStartMillis, long audioEndMillis, long seed, int now,
                                 Map<String, Integer> nodCounts, String addressee, List<Mention> mentions) {
        if (nodCounts == null) throw new IllegalArgumentException("Nod counts are required");
        for (String id : ACTORS) if (nodCount(nodCounts, id) < 0)
            throw new IllegalArgumentException("Negative nod count for " + id);
        validateActorId(activeSpeaker, "speaker"); validateActorId(speakerPeer, "speaker peer");
        if (activeSpeaker.equals(speakerPeer)) throw new IllegalArgumentException("Speaker cannot gaze at self: " + activeSpeaker);
        if (nextSpeaker != null) { validateActorId(nextSpeaker, "next speaker"); if (nextSpeaker.equals(activeSpeaker)) nextSpeaker = null; }
        if (audioEndMillis <= audioStartMillis || audioEndMillis - audioStartMillis > 15000)
            throw new IllegalArgumentException("Gaze requires a bounded audio interval of at most 15 seconds");
        int speakerFrame = Math.max(now + 1, frameAtOrAfter(audioStartMillis));
        int listenerFrame = Math.max(now + 1, frameAtOrAfter(audioStartMillis + LISTENER_DELAY_MILLIS));
        int endFrame = frameAtOrAfter(audioEndMillis);
        if (listenerFrame >= endFrame) listenerFrame = -1;
        List<TimingEvent> events = new ArrayList<>();
        int handoff = -1;
        String initialTarget = speakerPeer;
        boolean addressed = addressee != null;
        if (addressed) {
            validateActorId(addressee, "addressee");
            if (addressee.equals(activeSpeaker)) throw new IllegalArgumentException("Speaker cannot address self: " + activeSpeaker);
            initialTarget = addressee;
        }
        // D-016 addendum: facilitator name turns. Names too early for an in-speech turn were reached by
        // the pre-turn at the end of the previous utterance, so the utterance starts on that person.
        List<TimingEvent> nameEvents = new ArrayList<>();
        boolean named = mentions != null && !mentions.isEmpty();
        int lastNameEnd = -1;
        String finalTarget = initialTarget;
        if (named) {
            if (!"facilitator".equals(activeSpeaker)) throw new IllegalArgumentException("Only facilitator names are planned");
            List<Mention> ordered = new ArrayList<>(mentions);
            ordered.sort((x, y) -> Long.compare(x.offsetMillis, y.offsetMillis));
            int index = 0;
            while (index < ordered.size() && nameNeedsPreTurn(ordered.get(index).offsetMillis)) initialTarget = ordered.get(index++).target;
            String current = initialTarget;
            for (; index < ordered.size(); index++) {
                Mention mention = ordered.get(index);
                validateActorId(mention.target, "named patient");
                if (mention.target.equals(current) || mention.target.equals(activeSpeaker)) continue;
                int start = Math.max(Math.max(speakerFrame + TRANSITION_FRAMES, lastNameEnd),
                        frameAtOrAfter(audioStartMillis + mention.offsetMillis) - NAME_LEAD_FRAMES);
                if (start + NAME_TRANSITION_FRAMES > endFrame) break;
                nameEvents.add(TimingEvent.gaze("speaker-name", activeSpeaker, mention.target, start, NAME_TRANSITION_FRAMES));
                current = mention.target;
                lastNameEnd = start + NAME_TRANSITION_FRAMES;
            }
            finalTarget = current;
        } else finalTarget = initialTarget;
        if (nextSpeaker != null && !nextSpeaker.equals(activeSpeaker) && !(addressed && !named && nextSpeaker.equals(addressee))
                && !(named && nextSpeaker.equals(finalTarget))) {
            int candidate = endFrame - HANDOFF_TRANSITION_FRAMES;
            if (candidate >= speakerFrame + TRANSITION_FRAMES && (lastNameEnd < 0 || candidate - lastNameEnd >= NAME_HANDOFF_GAP_FRAMES)) handoff = candidate;
            else if (!addressed && !named) initialTarget = nextSpeaker; // Too short to arrive twice: face the actual next speaker immediately.
        }
        events.add(TimingEvent.gaze("speaker-start", activeSpeaker, initialTarget, speakerFrame, TRANSITION_FRAMES));
        events.addAll(nameEvents);
        if (listenerFrame >= 0) for (String id : ACTORS) if (!id.equals(activeSpeaker))
            events.add(TimingEvent.gaze("listener-start", id, activeSpeaker, listenerFrame, TRANSITION_FRAMES));
        String midpointPeer = null;
        long duration = audioEndMillis - audioStartMillis;
        if (duration >= MIDPOINT_MIN_MILLIS && !addressed && !named) {
            int midpoint = frameAtOrAfter(audioStartMillis + duration / 2);
            String secondPeer = remainingPeer(activeSpeaker, speakerPeer);
            boolean endsAtKnownNext = nextSpeaker != null && nextSpeaker.equals(secondPeer);
            // A known end target wins over an ornamental midpoint switch. If the
            // midpoint already reaches it, that focus remains through the end.
            boolean leavesHandoffWindow = handoff < 0 || endsAtKnownNext
                    || midpoint + MIDPOINT_TRANSITION_FRAMES <= handoff;
            if (midpoint >= speakerFrame + TRANSITION_FRAMES
                    && midpoint + MIDPOINT_TRANSITION_FRAMES <= endFrame && leavesHandoffWindow) {
                midpointPeer = secondPeer;
                events.add(TimingEvent.gaze("speaker-midpoint", activeSpeaker, secondPeer, midpoint, MIDPOINT_TRANSITION_FRAMES));
            }
        }
        if (handoff >= 0 && nextSpeaker != null && !nextSpeaker.equals(midpointPeer))
            events.add(TimingEvent.gaze("speaker-handoff", activeSpeaker, nextSpeaker, handoff, HANDOFF_TRANSITION_FRAMES));
        else if (nextSpeaker != null && nextSpeaker.equals(midpointPeer)) handoff = -1;
        if (BACKCHANNEL && listenerFrame >= 0) addOneNod(events, activeSpeaker, listenerFrame,
                handoff < 0 ? endFrame : handoff, seed, nodCounts);
        return new TimingPlan(speakerFrame, listenerFrame, endFrame, handoff, events);
    }

    private static int nodCount(Map<String, Integer> counts, String actor) {
        Integer count = counts.get(actor);
        return count == null ? 0 : count.intValue();
    }

    static TimingPlan applyOrientation(TimingPlan original, String activeSpeaker, String nextSpeaker, Set<String> individualists) {
        return applyOrientation(original, activeSpeaker, nextSpeaker, individualists, v2);
    }

    static TimingPlan applyOrientation(TimingPlan original, String activeSpeaker, String nextSpeaker, Set<String> individualists,
                                       boolean returnListener) {
        if (individualists.isEmpty()) return original;
        boolean individualistSpeaking = individualists.contains(activeSpeaker);
        List<TimingEvent> events = new ArrayList<>();
        for (TimingEvent event : original.events()) {
            if (!event.nod && individualistSpeaking && activeSpeaker.equals(event.actor)) {
                if (event.kind.equals("speaker-start"))
                    events.add(TimingEvent.gaze(event.kind, event.actor, "facilitator", event.start, event.duration));
            } else if (event.nod && individualists.contains(event.actor) && !"facilitator".equals(activeSpeaker)) {
                events.add(new TimingEvent("suppressed-peer-nod", event.actor, null, event.start, event.duration, true, event.pitch));
            } else events.add(event);
        }
        // D-015: an Individualist listening to the other patient looks at that patient briefly, then
        // returns to the facilitator and arrives there at least ~1 s before the utterance ends.
        if (returnListener && original.listenerFrame >= 0 && !"facilitator".equals(activeSpeaker))
            for (String listener : ACTORS) if (individualists.contains(listener) && !listener.equals(activeSpeaker)) {
                int onset = original.speakerFrame - V2_SPEAKER_DELAY_FRAMES;
                int returnStart = original.endFrame - IND_FINAL_FACILITATOR_FRAMES - TRANSITION_FRAMES;
                int onSpeaker = original.listenerFrame + TRANSITION_FRAMES;
                if (returnStart < onSpeaker + IND_LISTEN_MIN_GLANCE_FRAMES) {
                    // Too short to turn to the speaker and then to the facilitator: look at the facilitator.
                    for (int i = 0; i < events.size(); i++) {
                        TimingEvent e = events.get(i);
                        if (!e.nod && listener.equals(e.actor) && "listener-start".equals(e.kind))
                            events.set(i, TimingEvent.gaze("individualist-listen-facilitator", listener, "facilitator", e.start, e.duration));
                    }
                    continue;
                }
                if (original.endFrame - onset >= IND_LONG_UTTERANCE_FRAMES) {
                    int glanceFrames = 2 * IND_GLANCE_TURN_FRAMES + IND_GLANCE_HOLD_FRAMES;
                    int centre = (onSpeaker + returnStart) / 2 - glanceFrames / 2;
                    for (int candidate : new int[]{centre, centre - IND_GLANCE_SHIFT_FRAMES, centre + IND_GLANCE_SHIFT_FRAMES}) {
                        if (candidate < onSpeaker + IND_LISTEN_MIN_GLANCE_FRAMES
                                || candidate + glanceFrames > returnStart - IND_LISTEN_MIN_GLANCE_FRAMES
                                || overlapsMovement(events, activeSpeaker, listener, candidate, candidate + glanceFrames)) continue;
                        events.add(TimingEvent.gaze("individualist-listen-glance", listener, "facilitator", candidate, IND_GLANCE_TURN_FRAMES));
                        events.add(TimingEvent.gaze("individualist-listen-glance-return", listener, activeSpeaker,
                                candidate + IND_GLANCE_TURN_FRAMES + IND_GLANCE_HOLD_FRAMES, IND_GLANCE_TURN_FRAMES));
                        break; // at most one glance; none if no position fits
                    }
                }
                events.add(TimingEvent.gaze("individualist-listen-return", listener, "facilitator", returnStart, TRANSITION_FRAMES));
            }
        if (individualists.contains(nextSpeaker))
            events.add(TimingEvent.gaze("individualist-pre-turn", nextSpeaker, "facilitator",
                    original.endFrame, TRANSITION_FRAMES));
        return new TimingPlan(original.speakerFrame, original.listenerFrame, original.endFrame,
                individualistSpeaking ? -1 : original.handoffFrame, events);
    }

    /** True if [from, to] overlaps a speaker movement after its opening turn, or another movement of the listener. */
    private static boolean overlapsMovement(List<TimingEvent> events, String speaker, String listener, int from, int to) {
        for (TimingEvent event : events) {
            if (event.nod) continue;
            boolean speakerMove = speaker.equals(event.actor) && !"speaker-start".equals(event.kind);
            boolean listenerMove = listener.equals(event.actor) && !"listener-start".equals(event.kind)
                    && !"individualist-listen-return".equals(event.kind);
            if ((speakerMove || listenerMove) && event.start <= to && event.start + event.duration >= from) return true;
        }
        return false;
    }

    /** Start frame of an Individualist listener's return to the facilitator (D-015). */
    static int individualistReturnFrame(int listenerFrame, int endFrame) {
        int glance = listenerFrame + TRANSITION_FRAMES + IND_LISTEN_MIN_GLANCE_FRAMES;
        int latest = endFrame - IND_LISTEN_ARRIVE_LEAD_FRAMES - TRANSITION_FRAMES;
        // Short speech: only a brief glance at the speaker, then back to the facilitator.
        return Math.max(glance, Math.min(listenerFrame + IND_LISTEN_RETURN_FRAMES, latest));
    }

    /**
     * Offline replay of the nod-opportunity counts that a full replay accumulates before a partial
     * replay starts. Each turn is planned on the same anchored grid used by the v2 profile, so the
     * result equals the counts the full replay reaches at that point.
     */
    static Map<String, Integer> simulateNodCounts(List<String[]> turns, Set<String> individualists) {
        if (!v2) throw new IllegalStateException("Nod-count seeding requires the anchored v2 profile");
        Map<String, Integer> counts = new java.util.HashMap<>();
        for (String[] turn : turns) { // actor, peer, next (or null), duration ms, seed, addressee (or null)
            String active = turn[0], next = turn[2] != null && turn[2].equals(active) ? null : turn[2];
            long start = 40000L, duration = Long.parseLong(turn[3]); // anchor frame 1000
            TimingPlan plan = applyOrientation(planTiming(active, turn[1], next, start, start + duration,
                    Long.parseLong(turn[4]), 1000 + V2_SPEAKER_DELAY_FRAMES - 1, counts, turn.length > 5 ? turn[5] : null,
                    turn.length > 6 ? parseMentions(turn[6]) : Collections.<Mention>emptyList()),
                    active, next, individualists, true);
            plan = applyFacilitatorNods(plan, active, taskSocialFacilitator);
            for (TimingEvent event : plan.events()) if (countsAsOpportunity(event)) counts.put(event.actor, nodCount(counts, event.actor) + 1);
        }
        return counts;
    }

    static List<Mention> parseMentions(String encoded) {
        List<Mention> list = new ArrayList<>();
        if (encoded == null || encoded.isEmpty()) return list;
        for (String item : encoded.split(";")) { String[] f = item.split(":"); list.add(new Mention(Long.parseLong(f[0]), f[1], f[2])); }
        return list;
    }

    static String encodeMentions(List<Mention> mentions) {
        StringBuilder out = new StringBuilder();
        for (Mention m : mentions) { if (out.length() > 0) out.append(';'); out.append(m.offsetMillis).append(':').append(m.target).append(':').append(m.name); }
        return out.toString();
    }

    /** Sets the nod-opportunity counts before the first scheduled turn of a partial replay. */
    public static synchronized void seedNodCounts(Map<String, Integer> counts) {
        if (!nodOpportunities.isEmpty()) throw new IllegalStateException("Nod counts can only be seeded before the first turn");
        for (Map.Entry<String, Integer> entry : counts.entrySet()) {
            validateActorId(entry.getKey(), "nod count");
            if (entry.getValue() < 0) throw new IllegalArgumentException("Negative nod count");
            nodOpportunities.put(entry.getKey(), entry.getValue());
        }
        System.out.println("GMIT_GAZE nod_counts_seeded facilitator=" + nodCount(counts, "facilitator")
                + " patient-a=" + nodCount(counts, "patient-a") + " patient-b=" + nodCount(counts, "patient-b"));
    }

    /** D-017: enable the task-and-social facilitator nod schedule (v2 only). */
    static synchronized void setTaskSocialFacilitator(boolean enabled) {
        taskSocialFacilitator = enabled && v2;
        System.out.println("GMIT_GAZE facilitator_condition=" + (taskSocialFacilitator ? "task_social" : "task_only") + " v2=" + v2
                + " d017_single_nod=" + d017SingleNod + " task_only_no_nod=" + taskOnlyNoNod);
    }

    /** D-017 schedule applied to one turn's plan (identity outside task-and-social v2 patient turns). */
    static TimingPlan applyFacilitatorNods(TimingPlan plan, String activeSpeaker, boolean enabled) {
        if (!enabled || "facilitator".equals(activeSpeaker) || plan.listenerFrame < 0) return plan;
        int onset = plan.speakerFrame - V2_SPEAKER_DELAY_FRAMES;
        int length = plan.endFrame - onset;
        // May overlap the facilitator's turn toward the speaker: a nod only adds pitch, not a gaze target.
        int earliest = plan.listenerFrame + NOD_SETTLE_FRAMES;
        int latest = plan.endFrame - TS_END_FREE_FRAMES - V2_NOD_DURATION_FRAMES;
        List<TimingEvent> events = new ArrayList<>();
        for (TimingEvent e : plan.events()) {
            if (e.nod && "facilitator".equals(e.actor) && "listener-nod".equals(e.kind))
                events.add(new TimingEvent("replaced-facilitator-nod", e.actor, null, e.start, e.duration, true, e.pitch));
            else events.add(e);
        }
        List<Integer> starts = new ArrayList<>();
        if (length >= TS_ONE_NOD_FRAMES && latest >= earliest) {
            if (length >= TS_TWO_NODS_FRAMES && !d017SingleNod) {
                int first = earliest + (latest - earliest) / 3, second = earliest + 2 * (latest - earliest) / 3;
                if (second - (first + V2_NOD_DURATION_FRAMES) < TS_NOD_GAP_FRAMES) { first = earliest; second = latest; }
                if (second - (first + V2_NOD_DURATION_FRAMES) >= TS_NOD_GAP_FRAMES) { starts.add(first); starts.add(second); }
            }
            if (starts.isEmpty()) starts.add((earliest + latest) / 2);
        }
        for (int start : starts)
            events.add(new TimingEvent("facilitator-ts-nod", "facilitator", null, start, V2_NOD_DURATION_FRAMES, true, V2_NOD_PITCH_RADIANS));
        return new TimingPlan(plan.speakerFrame, plan.listenerFrame, plan.endFrame, plan.handoffFrame, events);
    }

    /**
     * Drops the facilitator's listening nods. They stay in the plan as replaced opportunities, so the
     * patients' nod selection is the same as without the switch.
     */
    static TimingPlan withoutFacilitatorNods(TimingPlan plan, String activeSpeaker, boolean enabled) {
        if (!enabled || "facilitator".equals(activeSpeaker)) return plan;
        List<TimingEvent> events = new ArrayList<>();
        for (TimingEvent e : plan.events())
            events.add(e.nod && "facilitator".equals(e.actor)
                    ? new TimingEvent("replaced-facilitator-nod", e.actor, null, e.start, e.duration, true, e.pitch) : e);
        return new TimingPlan(plan.speakerFrame, plan.listenerFrame, plan.endFrame, plan.handoffFrame, events);
    }

    /** Nod events that count as nod opportunities (D-017 schedule nods do not). */
    private static boolean countsAsOpportunity(TimingEvent event) {
        return event.nod && !"facilitator-ts-nod".equals(event.kind);
    }

    static void setD017SingleNodForTest(boolean value) { d017SingleNod = value; }

    /**
     * Initial gaze peer of an utterance: {@code defaultPeer}, unless the prepared answer-facilitator-first switch
     * applies. Individualists already look at the facilitator throughout (D-014), so their plans stay unchanged.
     */
    static String answerPeer(String defaultPeer, String activeSpeaker, String previousSpeaker, String addressee,
                             Set<String> individualists) {
        return v2 && answerFacilitatorFirst && addressee == null && "facilitator".equals(previousSpeaker)
                && !"facilitator".equals(activeSpeaker) && !individualists.contains(activeSpeaker) ? "facilitator" : defaultPeer;
    }
    static boolean answerFacilitatorFirst() { return v2 && answerFacilitatorFirst; }
    static void setAnswerFacilitatorFirstForTest(boolean value) { answerFacilitatorFirst = value; }

    static Set<String> individualists() { return individualists; }
    static boolean v2() { return v2; }
    static void setV2ForTest(boolean value) { v2 = value; }

    private static void addOneNod(List<TimingEvent> events, String speakerId, int listenerFrame,
                                  int latestFrame, long seed, Map<String, Integer> nodCounts) {
        // Callers commonly derive adjacent per-event seeds. Random's first draw
        // does not decorrelate those well enough for the probability gate, so mix
        // the full 64-bit value before using it for every backchannel decision.
        Random random = new Random(mixSeed(seed));
        // Keep an occasional omission so sustained listening does not become
        // rhythmic, while making the backchannel clearly present in most
        // eligible spoken turns.
        if (random.nextInt(NOD_TRIGGER_DENOMINATOR) >= NOD_TRIGGER_NUMERATOR) return;
        List<String> listeners = new ArrayList<>();
        int fewestNods = Integer.MAX_VALUE;
        for (String id : ACTORS) if (!id.equals(speakerId)) {
            int count = nodCount(nodCounts, id);
            if (count < fewestNods) { listeners.clear(); fewestNods = count; }
            if (count == fewestNods) listeners.add(id);
        }
        String listener = listeners.get(random.nextInt(listeners.size()));
        int nodFrames = v2 ? V2_NOD_DURATION_FRAMES : NOD_DURATION_FRAMES;
        int earliest = listenerFrame + TRANSITION_FRAMES + NOD_SETTLE_FRAMES;
        int lastStart = latestFrame - NOD_SETTLE_FRAMES - nodFrames;
        if (lastStart < earliest) return;
        int start = earliest + random.nextInt(lastStart - earliest + 1);
        events.add(TimingEvent.nod(listener, start, nodFrames, v2 ? V2_NOD_PITCH_RADIANS : NOD_PITCH_RADIANS));
    }

    /** SplitMix64 finalizer: deterministic avalanche for adjacent external seeds. */
    private static long mixSeed(long value) {
        value = (value ^ (value >>> 30)) * 0xbf58476d1ce4e5b9L;
        value = (value ^ (value >>> 27)) * 0x94d049bb133111ebL;
        return value ^ (value >>> 31);
    }

    private static long stableSeed(String speakerId, String peerId, long start, long end) {
        long result = 531L;
        result = 31 * result + speakerId.hashCode(); result = 31 * result + peerId.hashCode();
        result = 31 * result + start; return 31 * result + end;
    }

    /** One smooth down-and-return nod; endpoints remain neutral for frame compositing. */
    static double nodPitchAt(int start, int durationFrames, double pitch, int frame) {
        double t = (frame - start) / (double)durationFrames;
        return t <= 0 || t >= 1 ? 0 : pitch * .5 * (1.0 - Math.cos(2.0 * Math.PI * t));
    }

    private static void validateActorId(String id, String label) {
        for (String candidate : ACTORS) if (candidate.equals(id)) return;
        throw new IllegalArgumentException("Unknown gaze " + label + ": " + id);
    }

    private static Actor requireActor(String id, String label) {
        Actor actor = actors.get(id);
        if (actor == null) throw new IllegalArgumentException("Unknown gaze " + label + ": " + id);
        return actor;
    }

    private static int frameAtOrAfter(long millis) {
        if (millis < 0 || millis > Integer.MAX_VALUE * (long)FRAME_MILLIS) throw new IllegalArgumentException("Out-of-range Timer time: " + millis);
        return (int)((millis + FRAME_MILLIS - 1) / FRAME_MILLIS);
    }

    private static String remainingPeer(String speakerId, String firstPeer) {
        for (String id : ACTORS) if (!id.equals(speakerId) && !id.equals(firstPeer)) return id;
        throw new IllegalArgumentException("No second gaze peer for " + speakerId);
    }

    /** Executes one already validated plan event without introducing a second pose owner. */
    private static void schedule(TimingPlan plan, TimingEvent event) throws Exception {
        Actor actor = requireActor(event.actor, event.kind);
        if (event.nod) {
            // Count the original opportunity even when no nod is played, so it is never reassigned.
            if (countsAsOpportunity(event)) nodOpportunities.put(event.actor, nodCount(nodOpportunities, event.actor) + 1);
            if (event.kind.equals("replaced-facilitator-nod")) {
                System.out.println("GMIT_GAZE replaced_facilitator_nod actor=" + event.actor + " start_frame=" + event.start
                        + " rel_frame=" + (event.start - planAnchor));
                return;
            }
            if (event.kind.equals("suppressed-peer-nod")) {
                System.out.println("GMIT_GAZE suppressed_peer_nod actor=" + event.actor + " start_frame=" + event.start
                        + (v2 ? " rel_frame=" + (event.start - planAnchor) : ""));
                return;
            }
            actor.nod(event.start, event.duration, event.pitch);
            actor.publishTransition(event.start - 1, plan.endFrame);
            System.out.println("GMIT_GAZE backchannel actor=" + event.actor + " kind=nod"
                    + " start_frame=" + event.start + " end_frame=" + (event.start + event.duration)
                    + " pitch_deg=" + Math.toDegrees(event.pitch)
                    + (v2 ? " duration_frames=" + event.duration + " rel_frame=" + (event.start - planAnchor)
                            + " rule=" + ("facilitator-ts-nod".equals(event.kind) ? "d017" : "random") : ""));
            return;
        }
        Actor target = requireActor(event.target, event.kind + " target");
        actor.shift(event.start - 1, gazeAngles(actor, target), event.duration);
        actor.publishTransition(event.start - 1, event.lastGazeFrame(plan.endFrame));
        GazeModiffAdapter.scheduleTarget(event.actor, event.target, event.start);
        System.out.println("GMIT_GAZE target actor=" + event.actor + " kind=" + event.kind
                + " target=" + event.target + " transition_frame=" + event.start
                + " duration_frames=" + event.duration
                + " handoff=" + event.kind.equals("speaker-handoff")
                + (v2 ? " rel_frame=" + (event.start - planAnchor) : ""));
    }

    /** Immutable deterministic scheduling result for headless timing regression checks. */
    static final class TimingPlan {
        final int speakerFrame, listenerFrame, endFrame, handoffFrame;
        private final List<TimingEvent> events;
        TimingPlan(int speakerFrame, int listenerFrame, int endFrame, int handoffFrame, List<TimingEvent> events) {
            this.speakerFrame = speakerFrame; this.listenerFrame = listenerFrame;
            this.endFrame = endFrame; this.handoffFrame = handoffFrame;
            this.events = Collections.unmodifiableList(new ArrayList<>(events));
        }
        List<TimingEvent> events() { return events; }
        int nodCount() { int count = 0; for (TimingEvent event : events) if (event.kind.equals("listener-nod")) count++; return count; }
        String speakerFinalTarget(String speakerId) {
            String target = null;
            for (TimingEvent event : events) if (!event.nod && speakerId.equals(event.actor)) target = event.target;
            return target;
        }
    }

    static final class TimingEvent {
        final String kind, actor, target;
        final int start, duration;
        final boolean nod;
        final double pitch;
        private TimingEvent(String kind, String actor, String target, int start, int duration, boolean nod, double pitch) {
            this.kind = kind; this.actor = actor; this.target = target; this.start = start;
            this.duration = duration; this.nod = nod; this.pitch = pitch;
        }
        static TimingEvent gaze(String kind, String actor, String target, int start, int duration) {
            return new TimingEvent(kind, actor, target, start, duration, false, 0);
        }
        int lastGazeFrame(int audioEndFrame) {
            // An idle listener has no further body or eye frames to finish a turn after short speech.
            return Math.max(audioEndFrame, start - 1 + duration);
        }
        static TimingEvent nod(String actor, int start, int duration, double pitch) {
            return new TimingEvent("listener-nod", actor, null, start, duration, true, pitch);
        }
    }

    private static double[] gazeAngles(Actor viewer, Actor gazeTarget) throws Exception {
        double[] origin = viewer.headWorld();
        double[] lookAt = gazeTarget.headWorld();
        double dx = lookAt[0] - origin[0], dy = lookAt[1] - origin[1], dz = lookAt[2] - origin[2];
        if (Math.hypot(dx, dz) < 0.2) throw new IllegalStateException("Gaze head targets overlap: " + viewer.id);
        Object body = invoke(viewer.avatar, "getCurrentBAPFrame");
        double rootYaw = ((Number)invoke(body, "getRadianValue", viewer.bap("HumanoidRoot_rt_body_turn"))).doubleValue();
        double yaw = Math.atan2(dx, dz) - rootYaw;
        yaw = Math.atan2(Math.sin(yaw), Math.cos(yaw));
        double pitch = -Math.atan2(dy, Math.hypot(dx, dz));
        double headYaw = HEAD ? clamp(yaw * 0.8, 65) : 0;
        double headPitch = HEAD ? clamp(pitch * 0.7, 20) : 0;
        double eyeYaw = EYES ? clamp(yaw - headYaw, 25) : 0;
        double eyePitch = EYES ? clamp(pitch - headPitch, 15) : 0;
        return new double[] {headYaw, headPitch, eyeYaw, eyePitch};
    }

    /** Runs after the seated overlay; root, arm, leg, and roll channels are preserved. */
    public static void applyBody(String actorId, Object frame) throws Exception {
        Actor actor = actors.get(actorId);
        if (actor == null || !HEAD) return;
        double[] angles = actor.bodyAngles(((Number)invoke(frame, "getFrameNumber")).intValue());
        for (int joint = 1; joint <= 7; joint++) {
            invoke(frame, "setRadianValue", actor.bap("vc" + joint + "_torsion"), angles[0] / 7);
            invoke(frame, "setRadianValue", actor.bap("vc" + joint + "_tilt"), angles[1] / 7);
        }
    }

    public static void checkHealthy() {
        if (failure != null) throw new IllegalStateException("Listener gaze overlay failed", failure);
    }

    /** Software channel checks, separate from rendered/audible human observation. */
    public static synchronized void verify() throws Exception {
        checkHealthy();
        if (actors.isEmpty() || speaker == null) return;
        int now = ((Number)currentFrame.invoke(null)).intValue();
        for (Actor actor : actors.values()) {
            int phaseStart = actor.phaseStartAt(now);
            if (phaseStart < 0 || now < phaseStart + 30) continue;
            double[] expected = actor.bodyAngles(now);
            Object body = invoke(actor.avatar, "getCurrentBAPFrame");
            Object face = invoke(actor.avatar, "getCurrentFAPFrame");
            double yaw = 0, pitch = 0;
            for (int i = 1; i <= 7; i++) {
                yaw += ((Number)invoke(body, "getRadianValue", actor.bap("vc" + i + "_torsion"))).doubleValue();
                pitch += ((Number)invoke(body, "getRadianValue", actor.bap("vc" + i + "_tilt"))).doubleValue();
            }
            if (HEAD) { near(actor.id, "head yaw", yaw, expected[0]); near(actor.id, "head pitch", pitch, expected[1]); }
            if (EYES) {
                for (String side : new String[] {"l", "r"}) {
                    near(actor.id, "eye yaw", ((Number)invoke(face, "getValue", actor.fap("yaw_" + side + "_eyeball"))).doubleValue() / 100000.0, expected[2]);
                    near(actor.id, "eye pitch", ((Number)invoke(face, "getValue", actor.fap("pitch_" + side + "_eyeball"))).doubleValue() / 100000.0, expected[3]);
                }
            }
            if (actor.verifiedStart != phaseStart) {
                System.out.println("GMIT_GAZE verified actor=" + actor.id + " speaker=" + speaker
                        + " phase_start_frame=" + phaseStart
                        + " head_yaw_deg=" + Math.toDegrees(yaw) + " head_pitch_deg=" + Math.toDegrees(pitch));
                actor.verifiedStart = phaseStart;
            }
        }
    }

    public static synchronized void close() {
        for (Actor actor : actors.values()) actor.close();
        actors.clear(); nodOpportunities.clear(); speaker = null;
    }

    private static void near(String actor, String channel, double actual, double expected) {
        if (Math.abs(actual - expected) > Math.toRadians(3)) throw new IllegalStateException("Gaze " + channel + " changed for " + actor + ": " + actual + " expected " + expected);
    }
    private static double clamp(double value, double degrees) { double bound = Math.toRadians(degrees); return Math.max(-bound, Math.min(bound, value)); }
    private static final class Actor {
        final String id;
        final Object avatar, blender, head;
        final Class<?> bapType, fapType;
        Object proxy;
        volatile int start;
        int verifiedStart = -1;
        private final List<Transition> transitions = new ArrayList<>();
        private final List<Nod> nods = new ArrayList<>();

        Actor(String id, Object avatar, Object blender) throws Exception {
            if (avatar == null || blender == null) throw new IllegalStateException("Missing gaze actor chain: " + id);
            this.id = id; this.avatar = avatar; this.blender = blender;
            head = invoke(avatar, "getHeadNode");
            ClassLoader loader = avatar.getClass().getClassLoader();
            bapType = loader.loadClass("greta.core.animation.mpeg4.bap.BAPType");
            fapType = loader.loadClass("greta.core.animation.mpeg4.fap.FAPType");
            currentFrame = loader.loadClass("greta.core.util.time.Timer").getMethod("getCurrentFrameNumber");
        }
        Object bap(String name) { return type(bapType, name); }
        Object fap(String name) { return type(fapType, name); }

        double[] headWorld() throws Exception {
            Object location = invoke(head, "getGlobalCoordinates");
            Object body = invoke(avatar, "getCurrentBAPFrame");
            // Ogre's derived Bone position includes skeleton rotations, but root
            // translation is applied to agentNode outside that skeleton. The
            // Environment avatar is intentionally at zero in the seated scene.
            return new double[] {
                ((Number)invoke(location, "x")).doubleValue() + ((Number)invoke(body, "getValue", bap("HumanoidRoot_tr_lateral"))).doubleValue() / 1000.0,
                ((Number)invoke(location, "y")).doubleValue() + ((Number)invoke(body, "getValue", bap("HumanoidRoot_tr_vertical"))).doubleValue() / 1000.0,
                ((Number)invoke(location, "z")).doubleValue() + ((Number)invoke(body, "getValue", bap("HumanoidRoot_tr_frontal"))).doubleValue() / 1000.0
            };
        }
        synchronized void shift(int now, double[] destination) { shift(now, destination, 18); }
        synchronized void shift(int now, double[] destination, int durationFrames) {
            if (durationFrames <= 0) throw new IllegalArgumentException("Gaze transition duration must be positive");
            double[] from = at(now);
            while (!transitions.isEmpty() && transitions.get(transitions.size() - 1).start >= now) transitions.remove(transitions.size() - 1);
            transitions.add(new Transition(now, from, destination, durationFrames));
            start = now;
        }
        synchronized int phaseStartAt(int frame) {
            Transition selected = null;
            for (Transition candidate : transitions) {
                if (candidate.start > frame) break;
                selected = candidate;
            }
            return selected == null ? -1 : selected.start;
        }
        synchronized double[] at(int frame) {
            Transition selected = null;
            for (Transition candidate : transitions) {
                if (candidate.start > frame) break;
                selected = candidate;
            }
            if (selected == null) return new double[4];
            return selected.at(frame);
        }
        synchronized void nod(int start, int durationFrames, double pitch) {
            if (durationFrames <= 0 || !Double.isFinite(pitch)) throw new IllegalArgumentException("Invalid nod timing or pitch");
            nods.add(new Nod(start, durationFrames, pitch));
        }
        synchronized double[] bodyAngles(int frame) {
            double[] result = at(frame);
            for (Nod nod : nods) result[1] += nod.at(frame);
            return result;
        }
        private static final class Transition {
            final int start, durationFrames;
            final double[] from, to;
            Transition(int start, double[] from, double[] to, int durationFrames) { this.start = start; this.from = from; this.to = to; this.durationFrames = durationFrames; }
            double[] at(int frame) {
            double t = Math.max(0, Math.min(1, (frame - start) / (double)durationFrames));
            t = t * t * (3 - 2 * t);
            double[] result = new double[4];
            for (int i = 0; i < result.length; i++) result[i] = from[i] + (to[i] - from[i]) * t;
            return result;
            }
        }
        private static final class Nod {
            final int start, durationFrames;
            final double pitch;
            Nod(int start, int durationFrames, double pitch) { this.start = start; this.durationFrames = durationFrames; this.pitch = pitch; }
            double at(int frame) {
                return nodPitchAt(start, durationFrames, pitch, frame);
            }
        }
        Object face(Object source) throws Exception {
            Object copy = invoke(source, "clone");
            double[] angles = at(((Number)invoke(copy, "getFrameNumber")).intValue());
            for (String side : new String[] {"l", "r"}) {
                invoke(copy, "setMaskAndValue", fap("yaw_" + side + "_eyeball"), true, (int)Math.round(angles[2] * 100000));
                invoke(copy, "setMaskAndValue", fap("pitch_" + side + "_eyeball"), true, (int)Math.round(angles[3] * 100000));
            }
            GazeModiffAdapter.applyFace(id, copy);
            return copy;
        }
        /** A frame from the lip blender, as opposed to the gaze-only frames of publishTransition. */
        private Object liveFace(Object source) throws Exception {
            Object copy = face(source);
            FacilitatorWarmth.applyFace(id, copy);
            return copy;
        }
        void publishTransition(int now, int end) throws Exception {
            // Cover the bounded speech interval: previously queued speech frames
            // can contain the old gaze. APFrameList merges these gaze-only masks,
            // preserving arms, lips, and blink. Idle actors also need these frames.
            ClassLoader loader = avatar.getClass().getClassLoader();
            Class<?> bodyClass = loader.loadClass("greta.core.animation.mpeg4.bap.BAPFrame");
            Class<?> faceClass = loader.loadClass("greta.core.animation.mpeg4.fap.FAPFrame");
            List<Object> bodies = new ArrayList<>(), faces = new ArrayList<>();
            for (int frame = now + 1; frame <= end; frame++) {
                if (HEAD) { Object body = bodyClass.getConstructor(Integer.TYPE).newInstance(frame); applyBody(id, body); bodies.add(body); }
                if (EYES) faces.add(face(faceClass.getConstructor(Integer.TYPE).newInstance(frame)));
            }
            Object request = loader.loadClass("greta.core.util.id.IDProvider").getMethod("createID", String.class).invoke(null, "gmit-gaze-" + id);
            if (HEAD) invoke(avatar, "performBAPFrames", bodies, request);
            if (EYES) invoke(avatar, "performFAPFrames", faces, request);
        }
        void install() throws Exception {
            if (!EYES) return;
            Class<?> performer = avatar.getClass().getClassLoader().loadClass("greta.core.animation.mpeg4.fap.FAPFramePerformer");
            proxy = Proxy.newProxyInstance(performer.getClassLoader(), new Class<?>[] {performer}, (instance, method, args) -> {
                if (method.getName().equals("equals")) return instance == args[0];
                if (method.getName().equals("hashCode")) return System.identityHashCode(instance);
                if (method.getName().equals("toString")) return "GMIT listener eyes " + id;
                try {
                    if (method.getName().equals("performFAPFrames")) {
                        List<Object> copies = new ArrayList<>();
                        for (Object frame : (List<?>)args[0]) copies.add(liveFace(frame));
                        return invoke(avatar, "performFAPFrames", copies, args[1]);
                    }
                    if (method.getName().equals("performFAPFrame")) return invoke(avatar, "performFAPFrame", liveFace(args[0]), args[1]);
                } catch (Throwable error) { failure = error; throw error; }
                return null;
            });
            invoke(blender, "removeFAPFramePerformer", avatar);
            invoke(blender, "addFAPFramePerformer", proxy);
        }
        void close() {
            if (proxy == null) return;
            try { invoke(blender, "removeFAPFramePerformer", proxy); invoke(blender, "addFAPFramePerformer", avatar); }
            catch (Exception error) { failure = error; }
            proxy = null;
        }
    }

    @SuppressWarnings({"unchecked", "rawtypes"})
    private static Object type(Class<?> types, String name) { return Enum.valueOf((Class<Enum>)types.asSubclass(Enum.class), name); }
    private static Object invoke(Object target, String name, Object... arguments) throws Exception {
        for (Method method : target.getClass().getMethods()) {
            if (!method.getName().equals(name) || method.getParameterTypes().length != arguments.length) continue;
            boolean match = true;
            Class<?>[] types = method.getParameterTypes();
            for (int i = 0; i < types.length; i++) {
                if (!(types[i].isInstance(arguments[i]) || types[i].isPrimitive() && (arguments[i] instanceof Number || arguments[i] instanceof Boolean))) { match = false; break; }
            }
            if (match) return method.invoke(target, arguments);
        }
        throw new NoSuchMethodException(target.getClass().getName() + "." + name);
    }
}
