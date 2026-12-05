import greta.core.animation.mpeg4.bap.BAPFrame;
import greta.core.animation.mpeg4.bap.BAPType;
import greta.core.util.animationparameters.APFrameList;
import greta.core.util.id.ID;
import greta.core.util.time.ManualTimeController;
import greta.core.util.time.Timer;
import java.io.File;
import java.lang.reflect.Constructor;
import java.lang.reflect.Field;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.util.Collections;
import java.util.List;
import java.util.Set;
import java.util.TreeMap;

/** Reproduce an overdue sparse Realizer frame with Greta's real queue and a fixed clock. */
public final class SeatedArmQueueTest {
    public static final class Avatar {
        final APFrameList<BAPFrame> queue = new APFrameList<BAPFrame>(new BAPFrame(0));
        int batches;
        public void performBAPFrames(List<BAPFrame> frames, ID id) { queue.addFrames(frames, id); batches++; }
    }

    static Method method(Class<?> type, String name, Class<?>... args) throws Exception {
        Method result = type.getDeclaredMethod(name, args);
        result.setAccessible(true);
        return result;
    }

    static void require(boolean value, String message) {
        if (!value) throw new AssertionError(message);
    }

    public static void main(String[] args) throws Exception {
        System.setProperty("gmit.meaningminer.handSafety", "false"); // Isolate submission and blending.
        Timer.setTimeController(new ManualTimeController());
        Timer.setTimeMillis(9963L * 40);
        Object room = method(SeatedScene.class, "readRoom", File.class).invoke(null,
                new File("bin/Environments/GMIT/group-mi-room.xml"));
        Object pose = method(room.getClass(), "pose", String.class).invoke(room, "patient-a");
        Avatar avatar = new Avatar();
        Class<?> controller = Class.forName("SeatedScene$PoseController");
        Constructor<?> constructor = controller.getDeclaredConstructors()[0];
        constructor.setAccessible(true);
        Object owner = constructor.newInstance("patient-a", pose, new double[3], avatar, null);
        Method overlay = method(controller, "applySeatedArms", Object.class, Class.class);
        Method replay = method(controller, "replayCapturedArms", MeaningGesture.Turn.class, boolean.class);
        Field active = controller.getDeclaredField("meaningTurn");
        active.setAccessible(true);
        Field names = SeatedScene.class.getDeclaredField("ARM_JOINTS");
        names.setAccessible(true);
        Set<?> joints = (Set<?>)names.get(null);
        require(joints.size() == 74, "exercise every seated arm channel");
        BAPFrame rest = new BAPFrame(9959);
        overlay.invoke(owner, rest, BAPType.class);
        avatar.queue.addFrame(rest);
        MeaningGesture.Turn turn = new MeaningGesture.Turn("patient-a", "sparse", .24);
        active.set(owner, turn);
        BAPFrame unbound = new BAPFrame(9960);
        overlay.invoke(owner, unbound, BAPType.class);
        turn.bind(9960L * 40, 10086L * 40);
        BAPFrame noRaw = new BAPFrame(9960);
        overlay.invoke(owner, noRaw, BAPType.class);
        turn.capture(9961, Collections.singletonMap("l_wrist_flexion", 42.0));
        replay.invoke(owner, turn, true);
        for (int number : new int[]{9961, 9964, 9988}) {
            BAPFrame source = new BAPFrame(number);
            for (Object name : joints) source.setMaskAndValue(BAPType.valueOf((String)name), true, 12345);
            source.setMaskAndValue(BAPType.l_hip_flexion, true, 9123);
            overlay.invoke(owner, source, BAPType.class);
            for (Object name : joints) require(!source.getMask(BAPType.valueOf((String)name)), "raw arms escaped");
            avatar.queue.addFrame(source);
        }
        require(turn.firstEmittedFrame() == 9964 && turn.lastEmittedFrame() == 9988, "one contiguous owner");
        BAPFrame before = avatar.queue.getFrameAtTime(9963);
        BAPFrame after = new BAPFrame(turn.restoreEndFrame() + 1);
        overlay.invoke(owner, after, BAPType.class);
        for (Object name : joints) {
            BAPType joint = BAPType.valueOf((String)name);
            require(turn.emittedValueAt((String)name, 9963) == null, "no retroactive evidence");
            for (BAPFrame frame : new BAPFrame[]{unbound, noRaw, before, after}) {
                require(frame.getValue(joint) == rest.getValue(joint) && frame.getMask(joint) == rest.getMask(joint),
                        "rest ownership " + joint);
            }
        }
        for (int n = 9964; n <= 9988; n++) {
            BAPFrame frame = avatar.queue.getFrameAtTime(n);
            require(frame.getValue(BAPType.l_hip_flexion) == 9123, "other masked channels survive");
            for (Object name : joints) {
                BAPType joint = BAPType.valueOf((String)name);
                require(frame.getMask(joint) && Math.abs(frame.getDegreeValue(joint)
                        - turn.emittedValueAt((String)name, n)) < .01, "exact queued arm at " + n + " " + joint);
            }
        }
        Timer.setTimeMillis(9990L * 40);
        try {
            replay.invoke(owner, turn, false);
            throw new AssertionError("genuine missing frame accepted");
        } catch (InvocationTargetException expected) {
            require(expected.getCause().getMessage().contains("first_missing=9989"), "report first missed frame");
        }
        checkReservedOpening(constructor, pose, active, replay, joints);
        System.out.println("PASS sparse source, reserved opening, contiguous 74-channel playback, static ownership and missed deadline");
    }

    private static void checkReservedOpening(Constructor<?> constructor, Object pose, Field active, Method replay,
            Set<?> joints) throws Exception {
        int first = 10000;
        Object id = greta.core.util.id.IDProvider.createID("same-name");
        Object other = greta.core.util.id.IDProvider.createID("same-name");
        TreeMap<Integer, Object> ids = new TreeMap<>();
        TreeMap<Integer, BAPFrame> frames = new TreeMap<>();
        for (int n = first - 2; n <= first; n++) {
            BAPFrame source = new BAPFrame(n);
            if (n != first - 1) source.setMaskAndValue(BAPType.l_wrist_flexion, true, 12345);
            frames.put(n, source); ids.put(n, n == first - 2 ? other : id);
        }
        require(SeatedScene.queuedOpening(ids, frames, id, BAPType.class) == first, "identity and actual arm mask required");
        require(SeatedScene.queuedOpening(ids, frames, new Object(), BAPType.class) == -1, "unrelated request ignored");
        Avatar avatar = new Avatar();
        Object owner = constructor.newInstance("patient-a", pose, new double[3], avatar, null);
        MeaningGesture.Turn reserved = new MeaningGesture.Turn("patient-a", "reserved", .24);
        active.set(owner, reserved);
        Field selectedRequest = owner.getClass().getDeclaredField("meaningRequest");
        selectedRequest.setAccessible(true);
        selectedRequest.set(owner, id);
        try {
            method(owner.getClass(), "finishMeaningTurn", String.class).invoke(owner, "reserved");
            throw new AssertionError("selected gesture without a source was accepted");
        } catch (InvocationTargetException expected) {
            require(expected.getCause().getMessage().contains("never received its arm source"), "an empty queue cannot hide a missing gesture");
        }
        reserved.reserveOpening(first);
        Timer.setTimeMillis((first - 2L) * 40);
        reserved.bind((first - 10L) * 40, (first + 100L) * 40);
        replay.invoke(owner, reserved, true);
        require(reserved.firstEmittedFrame() == first && reserved.lastEmittedFrame() == first + MeaningGesture.WORKSPACE_FRAMES
                && reserved.rawFrameCount() == 0 && reserved.neutralJointCount() == 0, "only stock-independent opening queued");
        try {
            reserved.capture(first + 1, Collections.singletonMap("l_wrist_flexion", -33.0));
            throw new AssertionError("different raw opening accepted");
        } catch (IllegalStateException expected) { require(reserved.neutralJointCount() == 0, "failed source cannot set neutral"); }
        Timer.setTimeMillis((first + MeaningGesture.WORKSPACE_FRAMES + 1L) * 40);
        try {
            replay.invoke(owner, reserved, false);
            throw new AssertionError("missing reserved source accepted");
        } catch (InvocationTargetException expected) {
            require(expected.getCause().getMessage().contains("Missing reserved Meaning arm source"), "bounded reservation");
        }
        // The observed callback lateness was three timer frames. Advance the
        // controlled fixture from this independent missing-source check.
        Timer.setTimeMillis((first + 3L) * 40);
        reserved.capture(first, Collections.singletonMap("l_wrist_flexion", -33.0));
        replay.invoke(owner, reserved, true);
        @SuppressWarnings("unchecked")
        java.util.Map<String, Double> bases = (java.util.Map<String, Double>)method(owner.getClass(), "armBases").invoke(owner);
        for (int n = first; n <= first + 28; n++) {
            java.util.Map<String, Double> actualSource = reserved.poseAt(n, bases);
            for (Object name : joints) require(actualSource.get(name).equals(reserved.emittedValueAt((String)name, n)),
                    "reserved and genuine source must agree at the original frame " + n);
        }
        int batches = avatar.batches;
        BAPFrame unrelated = new BAPFrame(first + 7);
        unrelated.setMaskAndValue(BAPType.l_wrist_flexion, true, 12345);
        method(owner.getClass(), "forward", List.class, Object.class).invoke(owner, Collections.singletonList(unrelated), other);
        require(avatar.batches == batches + 1 && reserved.rawFrameCount() == 1,
                "unmatched source forwards its ordinary overlay exactly once without reprojecting the gesture");
        Method forward = method(owner.getClass(), "forward", List.class, Object.class);
        BAPFrame empty = new BAPFrame(first + 7);
        empty.setMaskAndValue(BAPType.l_hip_flexion, true, 4321);
        batches = avatar.batches;
        forward.invoke(owner, Collections.singletonList(empty), id);
        require(avatar.batches == batches + 1 && reserved.lastRawFrame() == first,
                "matching source with only body channels does not reset a checked arm plan");
        forward.invoke(owner, Collections.singletonList(unrelated), id);
        require(avatar.batches == batches + 3 && reserved.lastRawFrame() == first + 7 && reserved.rawFrameCount() == 2,
                "new source frame is captured and the future arm batch is refreshed");
        forward.invoke(owner, Collections.singletonList(unrelated), id);
        require(avatar.batches == batches + 4 && reserved.rawFrameCount() == 2,
                "identical arm values at the same source index do not refresh twice");
        unrelated.setMaskAndValue(BAPType.l_wrist_flexion, true, 12346);
        forward.invoke(owner, Collections.singletonList(unrelated), id);
        require(avatar.batches == batches + 6 && reserved.rawFrameCount() == 2,
                "corrected value at the same source index refreshes the projection");
        unrelated.setFrameNumber(first + 8);
        forward.invoke(owner, Collections.singletonList(unrelated), id);
        require(avatar.batches == batches + 7 && reserved.rawFrameCount() == 3 && reserved.lastRawFrame() == first + 8,
                "identical pre-end hold retains its new source index without an arm replay");
        for (boolean direct : new boolean[]{true, false}) {
            MeaningGesture.Turn tail = new MeaningGesture.Turn("patient-a", "tail", .24);
            tail.setDirectReturn(direct);
            tail.bind(first * 40L, (first + 100) * 40L);
            java.util.Map<String, Double> wrist = Collections.singletonMap("l_wrist_flexion", -33.0);
            require(tail.capture(first + 20, wrist) && !tail.capture(first + 21, wrist)
                    && tail.capture(first + 19, wrist) && tail.capture(first + 101, wrist),
                    "preserve out-of-order input and refresh a hold that changes the return boundary");
            require(tail.rawFrameCount() == 4 && tail.lastRawFrame() == first + 101 && tail.neutralJointCount() == 1,
                    "every source index remains auditable in both modes");
        }
    }
}
