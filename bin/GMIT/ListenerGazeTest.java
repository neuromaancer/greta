/** Headless regression checks for deterministic listener-gaze/backchannel timing. */
public final class ListenerGazeTest {
    private ListenerGazeTest() { }

    public static void main(String[] args) {
        ListenerGaze.TimingPlan shortTurn = ListenerGaze.planTiming(
                "facilitator", "patient-a", "patient-b", 1000, 2800, 71L, 0);
        require(shortTurn.listenerFrame == 30, "both listeners begin at Audio+200 ms rounded to 25 fps");
        ListenerGaze.TimingPlan brief = ListenerGaze.planTiming(
                "patient-a", "facilitator", null, 346042, 346702, 71L, 8650);
        ListenerGaze.TimingEvent listener = event(brief, "listener-start", "patient-b");
        require(brief.endFrame == 8668 && listener.start == 8657
                        && listener.lastGazeFrame(brief.endFrame) == 8674,
                "an idle listener receives the final head and eye pose after a short audio chunk");
        require(event(shortTurn, "listener-start", "patient-a").lastGazeFrame(shortTurn.endFrame) == shortTurn.endFrame,
                "normal utterances remain covered through the end of speech");
        require(event(shortTurn, "listener-start", "patient-a").start == 30, "first listener onset");
        require(event(shortTurn, "listener-start", "patient-b").start == 30, "second listener onset");
        ListenerGaze.TimingEvent handoff = event(shortTurn, "speaker-handoff", "facilitator");
        require(handoff != null && "patient-b".equals(handoff.target), "short turn hands speaker to actual next actor");
        require(handoff.start + handoff.duration <= shortTurn.endFrame, "handoff ends inside audio interval");

        ListenerGaze.TimingPlan nextInitialPeer = ListenerGaze.planTiming(
                "facilitator", "patient-a", "patient-a", 1000, 4500, 71L, 0);
        require(event(nextInitialPeer, "speaker-midpoint", "facilitator") == null,
                "handoff to initial peer wins over a conflicting midpoint switch");
        require("patient-a".equals(nextInitialPeer.speakerFinalTarget("facilitator")),
                "3.5-second turn ends facing the actual initial-peer next actor");
        require(event(nextInitialPeer, "speaker-handoff", "facilitator") != null,
                "3.5-second initial-peer target receives an explicit bounded handoff");

        ListenerGaze.TimingPlan nextOtherPeer = ListenerGaze.planTiming(
                "facilitator", "patient-a", "patient-b", 1000, 4500, 71L, 0);
        require(event(nextOtherPeer, "speaker-midpoint", "facilitator") != null,
                "feasible midpoint remains when it reaches the actual next actor");
        require("patient-b".equals(nextOtherPeer.speakerFinalTarget("facilitator")),
                "3.5-second turn ends facing the actual other-peer next actor");
        require(event(nextOtherPeer, "speaker-handoff", "facilitator") == null,
                "does not oscillate at the end when midpoint already faces next actor");

        ListenerGaze.TimingEvent scheduledNod = null;
        for (long seed = 0; seed < 64; seed++) {
            ListenerGaze.TimingPlan plan = ListenerGaze.planTiming(
                    "patient-a", "facilitator", "patient-b", 1000, 6000, seed, 0);
            require(plan.nodCount() <= 1, "listener nods never overlap");
            require(plan.nodCount() == 0 || plan.nodCount() == 1, "at most one stochastic nod is scheduled");
            for (ListenerGaze.TimingEvent event : plan.events()) if (event.nod) {
                if (scheduledNod == null) scheduledNod = event;
                require(event.duration * 40 >= 1200 && event.duration * 40 <= 1400,
                        "listener backchannel remains visible for about one second");
                require(event.start >= plan.listenerFrame + 20, "nod waits for listener yaw to settle");
                int deadline = plan.handoffFrame < 0 ? plan.endFrame : plan.handoffFrame;
                require(event.start + event.duration + 2 <= deadline, "nod finishes before interval end/handoff");
            }
        }
        if (Boolean.parseBoolean(System.getProperty("gmit.gaze.backchannel", "true"))) {
            require(scheduledNod != null, "adjacent deterministic seeds include a generated nod for envelope verification");
            int midpoint = scheduledNod.start + scheduledNod.duration / 2;
            double peak = ListenerGaze.nodPitchAt(scheduledNod.start, scheduledNod.duration, scheduledNod.pitch, midpoint);
            require(Math.toDegrees(peak) > 9 && Math.toDegrees(peak) < 11,
                    "the generated nod reaches the configured aggregate pitch target");
            require(ListenerGaze.nodPitchAt(scheduledNod.start, scheduledNod.duration, scheduledNod.pitch, scheduledNod.start) == 0
                            && ListenerGaze.nodPitchAt(scheduledNod.start, scheduledNod.duration, scheduledNod.pitch,
                                    scheduledNod.start + scheduledNod.duration) == 0,
                    "the generated nod starts and ends neutral");
        }
        ListenerGaze.TimingPlan continuation = ListenerGaze.planTiming(
                "patient-a", "facilitator", "patient-a", 1000, 2800, 71L, 0);
        require(event(continuation, "speaker-handoff", "patient-a") == null, "same-actor continuation has no invented handoff");
        ListenerGaze.TimingPlan finalTurn = ListenerGaze.planTiming(
                "patient-a", "facilitator", null, 1000, 2800, 71L, 0);
        require(event(finalTurn, "speaker-handoff", "patient-a") == null, "final turn with unknown next actor has no invented handoff");
        ListenerGaze.TimingPlan repeat = ListenerGaze.planTiming(
                "facilitator", "patient-a", "patient-b", 1000, 2800, 71L, 0);
        samePlan(shortTurn, repeat);
        ListenerGaze.TimingPlan late = ListenerGaze.planTiming(
                "facilitator", "patient-a", "patient-b", 1000, 4500, 71L, 100);
        for (ListenerGaze.TimingEvent event : late.events()) require(event.start >= 101, "late scheduling does not write past frames");
        if (Boolean.parseBoolean(System.getProperty("gmit.gaze.backchannel", "true"))) {
            int nods = 0;
            for (long seed = 0; seed < 1024; seed++) nods += ListenerGaze.planTiming(
                    "patient-a", "facilitator", "patient-b", 1000, 6000, seed, 0).nodCount();
            require(nods >= 850 && nods <= 930,
                    "1024 eligible turns should trigger a nod about seven times in eight: " + nods);
            java.util.Map<String, Integer> counts = new java.util.HashMap<>();
            counts.put("facilitator", Integer.valueOf(0));
            counts.put("patient-b", Integer.valueOf(2));
            int facilitatorNods = 0;
            for (long seed = 0; seed < 64; seed++) {
                ListenerGaze.TimingPlan fair = ListenerGaze.planTiming(
                        "patient-a", "facilitator", "patient-b", 1000, 6000, seed, 0, counts);
                samePlan(fair, ListenerGaze.planTiming(
                        "patient-a", "facilitator", "patient-b", 1000, 6000, seed, 0, counts));
                for (ListenerGaze.TimingEvent event : fair.events()) if (event.nod) {
                    require("facilitator".equals(event.actor), "less-used facilitator gets the listener opportunity");
                    facilitatorNods++;
                }
            }
            require(facilitatorNods > 0 && facilitatorNods < 64, "fair selection preserves occasional triggering");
            counts.put("facilitator", Integer.valueOf(3));
            for (long seed = 0; seed < 64; seed++) {
                ListenerGaze.TimingPlan fair = ListenerGaze.planTiming(
                        "patient-a", "facilitator", "patient-b", 1000, 6000, seed, 0, counts);
                for (ListenerGaze.TimingEvent event : fair.events()) if (event.nod)
                    require("patient-b".equals(event.actor), "priority follows counts rather than a fixed actor role");
            }
            require(counts.get("facilitator").intValue() == 3 && counts.get("patient-b").intValue() == 2,
                    "planning does not mutate the caller's history snapshot");
        } else {
            for (long seed = 0; seed < 64; seed++) require(ListenerGaze.planTiming(
                    "patient-a", "facilitator", "patient-b", 1000, 6000, seed, 0).nodCount() == 0,
                    "backchannel property disables every nod");
        }
        java.util.Set<String> individualists = java.util.Collections.singleton("patient-b");
        ListenerGaze.TimingPlan speaking = ListenerGaze.applyOrientation(ListenerGaze.planTiming(
                "patient-b", "patient-a", "patient-a", 1000, 9000, 711, 0), "patient-b", "patient-a", individualists);
        require("facilitator".equals(speaking.speakerFinalTarget("patient-b"))
                && event(speaking, "speaker-midpoint", "patient-b") == null && speaking.handoffFrame == -1,
                "Individualist speech has one facilitator target with no peer handoff");
        java.util.Map<String, Integer> counts = java.util.Collections.singletonMap("facilitator", 10);
        for (long seed = 0; seed < 32; seed++) {
            ListenerGaze.TimingPlan base = ListenerGaze.planTiming("patient-a", "facilitator", "patient-b",
                    1000, 9000, seed, 0, counts);
            ListenerGaze.TimingPlan restricted = ListenerGaze.applyOrientation(base, "patient-a", "patient-b", individualists);
            ListenerGaze.TimingEvent preparation = event(restricted, "individualist-pre-turn", "patient-b");
            require(preparation != null && preparation.start == base.endFrame
                    && "facilitator".equals(preparation.target), "Individualist prepares at the preceding audio end");
            require(restricted.nodCount() == 0 && (event(restricted, "suppressed-peer-nod", "patient-b") != null)
                    == (base.nodCount() == 1), "peer nod is suppressed without reallocating its opportunity");
            ListenerGaze.TimingPlan facilitator = ListenerGaze.planTiming("facilitator", "patient-a", null,
                    1000, 9000, seed, 0);
            samePlan(facilitator, ListenerGaze.applyOrientation(facilitator, "facilitator", null, individualists));
        }
        v2Profile(individualists);
        System.out.println("PASS ListenerGaze timing: bounded handoff, exclusive nods, Individualist orientation, v2 profile");
    }

    /** RENDER_SPEC v2 / D-015: Individualist listener returns to the facilitator; shorter, deeper nods. */
    private static void v2Profile(java.util.Set<String> individualists) {
        ListenerGaze.setV2ForTest(true);
        try {
            // D-015 (second addendum): look at the speaker by default, facilitator for the last 1.2 s.
            ListenerGaze.TimingPlan base = ListenerGaze.planTiming("patient-a", "facilitator", "facilitator", 40000, 45000, 711, 1003);
            ListenerGaze.TimingPlan plan = ListenerGaze.applyOrientation(base, "patient-a", "facilitator", individualists);
            ListenerGaze.TimingEvent look = event(plan, "listener-start", "patient-b");
            ListenerGaze.TimingEvent back = event(plan, "individualist-listen-return", "patient-b");
            require(look != null && "patient-a".equals(look.target) && back != null && "facilitator".equals(back.target)
                    && back.start + back.duration == base.endFrame - ListenerGaze.IND_FINAL_FACILITATOR_FRAMES
                    && event(plan, "individualist-listen-glance", "patient-b") == null,
                    "a 5 s utterance: on the speaker, then on the facilitator for the last 1.2 s, no glance");
            require(event(plan, "individualist-listen-return", "facilitator") == null, "a Buddy/facilitator listener is unchanged");
            ListenerGaze.TimingPlan shortPlan = ListenerGaze.applyOrientation(ListenerGaze.planTiming(
                    "patient-a", "facilitator", null, 40000, 41800, 711, 1003), "patient-a", null, individualists);
            require(event(shortPlan, "listener-start", "patient-b") == null
                    && "facilitator".equals(event(shortPlan, "individualist-listen-facilitator", "patient-b").target),
                    "too short to turn twice: look at the facilitator directly");
            require(event(ListenerGaze.applyOrientation(ListenerGaze.planTiming("facilitator", "patient-a", null, 1000, 9000, 711, 0),
                    "facilitator", null, individualists), "individualist-listen-return", "patient-b") == null,
                    "no return while the facilitator speaks");
            boolean sawNod = false;
            for (long seed = 0; seed < 64; seed++) for (ListenerGaze.TimingEvent e : ListenerGaze.planTiming(
                    "patient-a", "facilitator", "patient-b", 1000, 9000, seed, 0).events()) if (e.nod) {
                sawNod = true;
                require(e.duration == 18 && Math.abs(Math.toDegrees(e.pitch) - 15) < 1e-9, "v2 nod is 15 degrees over 18 frames");
            }
            require(sawNod, "v2 still schedules nods");
            // D-015 (second addendum): one deterministic ~1 s facilitator glance in utterances of 6 s or more.
            ListenerGaze.TimingPlan longPlan = ListenerGaze.applyOrientation(ListenerGaze.planTiming("patient-a", "facilitator", "facilitator",
                    40000, 50000, 711, 1003, java.util.Collections.<String, Integer>emptyMap(), "patient-b"), "patient-a", "facilitator", individualists);
            ListenerGaze.TimingEvent away = event(longPlan, "individualist-listen-glance", "patient-b");
            ListenerGaze.TimingEvent backToSpeaker = event(longPlan, "individualist-listen-glance-return", "patient-b");
            ListenerGaze.TimingEvent finalReturn = event(longPlan, "individualist-listen-return", "patient-b");
            require(away != null && "facilitator".equals(away.target) && "patient-a".equals(backToSpeaker.target)
                    && backToSpeaker.start + backToSpeaker.duration < finalReturn.start
                    && finalReturn.start + finalReturn.duration == longPlan.endFrame - ListenerGaze.IND_FINAL_FACILITATOR_FRAMES,
                    "a 10 s utterance: one facilitator glance, back to the speaker, facilitator for the last 1.2 s");
            ListenerGaze.TimingPlan again = ListenerGaze.applyOrientation(ListenerGaze.planTiming("patient-a", "facilitator", "facilitator",
                    40000, 50000, 99, 1003, java.util.Collections.<String, Integer>emptyMap(), "patient-b"), "patient-a", "facilitator", individualists);
            require(event(again, "individualist-listen-glance", "patient-b").start == away.start, "the glance depends on the duration only");
            // D-016: the addressee is looked at from onset, no midpoint switch, normal end handoff.
            ListenerGaze.TimingPlan toB = ListenerGaze.planTiming("patient-a", "facilitator", "facilitator", 1000, 9000, 711, 0,
                    java.util.Collections.<String, Integer>emptyMap(), "patient-b");
            require("patient-b".equals(event(toB, "speaker-start", "patient-a").target) && event(toB, "speaker-midpoint", "patient-a") == null
                    && "facilitator".equals(event(toB, "speaker-handoff", "patient-a").target), "addressed speech: addressee, then the next speaker");
            ListenerGaze.TimingPlan keep = ListenerGaze.planTiming("facilitator", "patient-a", "patient-b", 1000, 9000, 711, 0,
                    java.util.Collections.<String, Integer>emptyMap(), "patient-b");
            require("patient-b".equals(keep.speakerFinalTarget("facilitator")) && event(keep, "speaker-handoff", "facilitator") == null
                    && keep.handoffFrame == -1, "the next speaker being the addressee keeps the gaze on them");
            ListenerGaze.TimingPlan shortAddressed = ListenerGaze.planTiming("facilitator", "patient-a", "patient-a", 1000, 1800, 711, 0,
                    java.util.Collections.<String, Integer>emptyMap(), "patient-b");
            require("patient-b".equals(event(shortAddressed, "speaker-start", "facilitator").target), "short addressed speech starts on the addressee");
            ListenerGaze.TimingPlan ind = ListenerGaze.applyOrientation(ListenerGaze.planTiming("patient-b", "patient-a", "facilitator",
                    1000, 9000, 711, 0, java.util.Collections.<String, Integer>emptyMap(), "patient-a"), "patient-b", "facilitator", individualists);
            require("facilitator".equals(ind.speakerFinalTarget("patient-b")), "an Individualist speaker still looks only at the facilitator");
            // D-016 addendum: facilitator name turns.
            java.util.List<ListenerGaze.Mention> two = java.util.Arrays.asList(
                    new ListenerGaze.Mention(3000, "patient-a", "Eddy"), new ListenerGaze.Mention(6000, "patient-b", "Laura"));
            ListenerGaze.TimingPlan names = ListenerGaze.planTiming("facilitator", "patient-b", "patient-a", 1000, 10000, 711, 0,
                    java.util.Collections.<String, Integer>emptyMap(), null, two);
            java.util.List<ListenerGaze.TimingEvent> named = new java.util.ArrayList<>();
            for (ListenerGaze.TimingEvent e : names.events()) if ("speaker-name".equals(e.kind)) named.add(e);
            require(named.size() == 2 && "patient-a".equals(named.get(0).target) && "patient-b".equals(named.get(1).target)
                    && event(names, "speaker-midpoint", "facilitator") == null, "two names: two turns in order and no midpoint switch");
            require(named.get(0).start + named.get(0).duration <= (1000 + 3000) / 40 + 12
                    && named.get(1).start + named.get(1).duration <= (1000 + 6000) / 40 + 12, "on the named person within 0.5 s of the name");
            require(named.get(0).start == (1000 + 3000) / 40 - ListenerGaze.NAME_LEAD_FRAMES, "turn starts 0.2 s before the name");
            require("patient-a".equals(event(names, "speaker-handoff", "facilitator").target), "normal end handoff to the next speaker");
            ListenerGaze.TimingPlan late = ListenerGaze.planTiming("facilitator", "patient-a", "patient-a", 1000, 5000, 711, 0,
                    java.util.Collections.<String, Integer>emptyMap(), null,
                    java.util.Collections.singletonList(new ListenerGaze.Mention(3500, "patient-b", "Laura")));
            require(late.handoffFrame == -1 && "patient-b".equals(late.speakerFinalTarget("facilitator")),
                    "a name too close to the end keeps the gaze on the last person named");
            require(ListenerGaze.nameNeedsPreTurn(300) && !ListenerGaze.nameNeedsPreTurn(1500), "names in the first second use the pre-turn");
            ListenerGaze.TimingPlan early = ListenerGaze.planTiming("facilitator", "patient-b", "patient-b", 1000, 8000, 711, 0,
                    java.util.Collections.<String, Integer>emptyMap(), "patient-b",
                    java.util.Collections.singletonList(new ListenerGaze.Mention(300, "patient-a", "Eddy")));
            require("patient-a".equals(event(early, "speaker-start", "facilitator").target), "an opening name sets the starting target");
            // D-017: task-and-social facilitator nods on a fixed schedule; patients' nods unchanged.
            java.util.Map<String, Integer> none = java.util.Collections.<String, Integer>emptyMap();
            for (long[] c : new long[][]{{1600, 0}, {2000, 1}, {3000, 1}, {4900, 1}, {5000, 2}, {8000, 2}}) {
                ListenerGaze.TimingPlan tsBase = ListenerGaze.planTiming("patient-a", "facilitator", "facilitator", 40000, 40000 + c[0], 711, 1003, none, null);
                ListenerGaze.TimingPlan ts = ListenerGaze.applyFacilitatorNods(tsBase, "patient-a", true);
                java.util.List<ListenerGaze.TimingEvent> nods = new java.util.ArrayList<>();
                for (ListenerGaze.TimingEvent e : ts.events()) if ("facilitator-ts-nod".equals(e.kind)) nods.add(e);
                require(nods.size() == c[1], "D-017 nod count for " + c[0] + " ms");
                for (ListenerGaze.TimingEvent e : nods) require("facilitator".equals(e.actor) && e.duration == 18
                        && Math.abs(Math.toDegrees(e.pitch) - 15) < 1e-9 && e.start + e.duration <= ts.endFrame - ListenerGaze.TS_END_FREE_FRAMES,
                        "D-017 nod is 15 deg / 18 frames and outside the last second");
                if (nods.size() == 2) require(nods.get(1).start - nods.get(0).start - 18 >= ListenerGaze.TS_NOD_GAP_FRAMES, "D-017 nods >= 1.5 s apart");
                for (ListenerGaze.TimingEvent e : ts.events()) require(!("listener-nod".equals(e.kind) && "facilitator".equals(e.actor)),
                        "a random facilitator nod is replaced in task-and-social patient turns");
            }
            ListenerGaze.setD017SingleNodForTest(true);
            int single = 0;
            for (ListenerGaze.TimingEvent e : ListenerGaze.applyFacilitatorNods(ListenerGaze.planTiming("patient-a", "facilitator", "facilitator",
                    40000, 48000, 711, 1003, none, null), "patient-a", true).events()) if ("facilitator-ts-nod".equals(e.kind)) single++;
            ListenerGaze.setD017SingleNodForTest(false);
            require(single == 1, "CONTINGENCY 6 switch: one D-017 nod even for 8 s");
            answerFacilitatorFirst(none);
            for (long seed = 1; seed <= 200; seed++) {
                ListenerGaze.TimingPlan nodBase = ListenerGaze.planTiming("patient-a", "facilitator", "facilitator", 40000, 46000, seed, 1003, none, null);
                java.util.List<ListenerGaze.TimingEvent> before = nodBase.events(), after = ListenerGaze.withoutFacilitatorNods(nodBase, "patient-a", true).events();
                require(before.size() == after.size(), "the no-nod switch keeps every event slot");
                for (int i = 0; i < before.size(); i++) {
                    boolean facilitatorNod = "listener-nod".equals(before.get(i).kind) && "facilitator".equals(before.get(i).actor);
                    require(facilitatorNod ? "replaced-facilitator-nod".equals(after.get(i).kind) : before.get(i) == after.get(i),
                            "only the facilitator's listening nods are dropped");
                }
            }
            ListenerGaze.TimingPlan facilitatorTurn = ListenerGaze.planTiming("facilitator", "patient-a", "patient-a", 40000, 48000, 711, 1003, none, null);
            require(ListenerGaze.applyFacilitatorNods(facilitatorTurn, "facilitator", true) == facilitatorTurn, "no D-017 nods while the facilitator speaks");
            java.util.List<String[]> sim = new java.util.ArrayList<>();
            String[][] tsOrder = {{"facilitator", "patient-a", "patient-a"}, {"patient-a", "facilitator", "patient-b"},
                    {"patient-b", "patient-a", "facilitator"}, {"facilitator", "patient-b", "patient-a"}};
            for (int i = 0; i < 40; i++) { String[] t = tsOrder[i % 4]; sim.add(new String[]{t[0], t[1], t[2], Long.toString(1500 + 257L * i), Long.toString(711 ^ ("s" + i).hashCode())}); }
            ListenerGaze.setTaskSocialFacilitator(false);
            java.util.Map<String, Integer> taskOnly = ListenerGaze.simulateNodCounts(sim, individualists);
            ListenerGaze.setTaskSocialFacilitator(true);
            java.util.Map<String, Integer> taskSocial = ListenerGaze.simulateNodCounts(sim, individualists);
            ListenerGaze.setTaskSocialFacilitator(false);
            require(taskOnly.equals(taskSocial), "D-017 leaves every nod-opportunity count (and so patients' nods) unchanged");
            java.util.List<String[]> turns = new java.util.ArrayList<>();
            String[][] order = {{"facilitator", "patient-a", "patient-a"}, {"patient-a", "facilitator", "patient-b"},
                    {"patient-b", "patient-a", "facilitator"}, {"facilitator", "patient-b", "patient-a"}};
            for (int i = 0; i < 24; i++) { String[] t = order[i % 4]; turns.add(new String[]{t[0], t[1], t[2], Long.toString(2500 + 311L * i), Long.toString(711 ^ ("e" + i).hashCode())}); }
            java.util.Map<String, Integer> once = ListenerGaze.simulateNodCounts(turns, individualists);
            require(once.equals(ListenerGaze.simulateNodCounts(turns, individualists)) && !once.isEmpty(), "simulated nod counts are deterministic");
        } finally { ListenerGaze.setV2ForTest(false); }
    }

    /** Prepared switch: the first patient after the facilitator starts on the facilitator (Buddy, no addressee). */
    private static void answerFacilitatorFirst(java.util.Map<String, Integer> none) {
        java.util.Set<String> nobody = java.util.Collections.<String>emptySet();
        java.util.Set<String> laura = java.util.Collections.singleton("patient-b");
        require("patient-a".equals(ListenerGaze.answerPeer("patient-a", "patient-b", "facilitator", null, nobody)), "switch is off by default");
        ListenerGaze.setAnswerFacilitatorFirstForTest(true);
        try {
            for (String[] pair : new String[][]{{"patient-a", "patient-b"}, {"patient-b", "patient-a"}}) {
                String first = pair[0], other = pair[1];
                require("facilitator".equals(ListenerGaze.answerPeer(other, first, "facilitator", null, nobody)), "an answer starts on the facilitator");
                require(other.equals(ListenerGaze.answerPeer(other, first, "facilitator", other, nobody)), "an addressee wins");
                require(other.equals(ListenerGaze.answerPeer(other, first, other, null, nobody)), "the second patient is unchanged");
                require(other.equals(ListenerGaze.answerPeer(other, first, null, null, nobody)), "no previous speaker: unchanged");
                ListenerGaze.TimingPlan plan = ListenerGaze.planTiming(first, ListenerGaze.answerPeer(other, first, "facilitator", null, nobody),
                        other, 40000, 48000, 711, 1003, none, null);
                require("facilitator".equals(event(plan, "speaker-start", first).target), "speech starts on the facilitator");
                ListenerGaze.TimingEvent last = null;
                for (ListenerGaze.TimingEvent e : plan.events()) if (!e.nod && first.equals(e.actor) && (last == null || e.start > last.start)) last = e;
                require(other.equals(last.target), "speech still ends on the next speaker");
            }
            require("patient-a".equals(ListenerGaze.answerPeer("patient-a", "facilitator", "patient-b", null, nobody)), "facilitator turns are unchanged");
            require("patient-a".equals(ListenerGaze.answerPeer("patient-a", "patient-b", "facilitator", null, laura)), "Individualist plans are unchanged");
            ListenerGaze.setV2ForTest(false);
            require("patient-a".equals(ListenerGaze.answerPeer("patient-a", "patient-b", "facilitator", null, nobody)), "v1 is unchanged");
            ListenerGaze.setV2ForTest(true);
        } finally { ListenerGaze.setAnswerFacilitatorFirstForTest(false); }
    }

    private static ListenerGaze.TimingEvent event(ListenerGaze.TimingPlan plan, String kind, String actor) {
        for (ListenerGaze.TimingEvent event : plan.events()) if (kind.equals(event.kind) && actor.equals(event.actor)) return event;
        return null;
    }
    private static void require(boolean condition, String message) {
        if (!condition) throw new AssertionError(message);
    }
    private static void samePlan(ListenerGaze.TimingPlan first, ListenerGaze.TimingPlan second) {
        require(first.events().size() == second.events().size(), "same seed reproduces event count");
        for (int i = 0; i < first.events().size(); i++) {
            ListenerGaze.TimingEvent left = first.events().get(i), right = second.events().get(i);
            require(left.kind.equals(right.kind) && left.actor.equals(right.actor)
                    && (left.target == null ? right.target == null : left.target.equals(right.target))
                    && left.start == right.start && left.duration == right.duration
                    && Double.doubleToLongBits(left.pitch) == Double.doubleToLongBits(right.pitch),
                    "same seed reproduces complete event plan at index " + i);
        }
    }
}
