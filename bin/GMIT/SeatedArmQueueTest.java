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

/** Reproduce an overdue sparse Realizer frame with Greta's real queue and a fixed clock. */
public final class SeatedArmQueueTest {
    public static final class Avatar {
        final APFrameList<BAPFrame> queue = new APFrameList<BAPFrame>(new BAPFrame(0));
        public void performBAPFrames(List<BAPFrame> frames, ID id) { queue.addFrames(frames, id); }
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
        System.out.println("PASS sparse source, contiguous 74-channel playback, static ownership and missed deadline");
    }
}
