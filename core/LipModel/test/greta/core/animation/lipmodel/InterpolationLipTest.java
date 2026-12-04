package greta.core.animation.lipmodel;

import greta.core.util.speech.Phoneme;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

/** Run with the LipModel module's normal Java 8 classpath. */
public final class InterpolationLipTest {
    public static void main(String[] args) {
        List<FAPPhoneme> phonemes = new ArrayList<FAPPhoneme>();
        for (int i = 0; i < 80; i++) {
            FAPPhoneme frame = new FAPPhoneme();
            frame.pho = new Phoneme(Phoneme.PhonemeType.a, .1);
            for (int knot = 0; knot < 3; knot++) {
                Arrays.fill(frame.time[knot], (float)(i * .1 + .02 + knot * .03));
                Arrays.fill(frame.target[knot], 10 + knot * 5);
            }
            phonemes.add(frame);
        }
        // The float endpoint lies just below the next 25 Hz frame boundary.
        // All 64 channels must use the same timeline regardless of segmentation.
        InterpolationLip lip = new InterpolationLip(phonemes, 8.44);
        float[][] normal = lip.getTargetFapsSequence(25);
        float[][] doubleRate = lip.getTargetFapsSequence(50);
        if (normal[3].length != 211 || doubleRate[3].length != 422)
            throw new AssertionError("Unexpected mouth animation duration");
        for (int frame = 0; frame < normal[3].length; frame++) {
            if (!Float.isFinite(normal[3][frame]) || normal[3][frame] != doubleRate[3][2 * frame])
                throw new AssertionError("Jaw values differ at the same sample time: " + frame);
        }
        if (normal[3][100] <= 0) throw new AssertionError("Missing jaw motion inside speech");
    }
}
