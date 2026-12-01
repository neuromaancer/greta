import greta.core.util.speech.Speech;
import greta.core.util.time.TimeMarker;
import java.io.IOException;
import java.lang.reflect.Field;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.util.HashMap;
import java.util.Map;

/** Focused regression checks for Azure bookmark ordering and suffix recovery. */
public final class AzurePatientSpeechTest {
    public static void main(String[] args) throws Exception {
        trailingSuffixNeverMovesBackwards();
        decreasingInteriorBookmarkIsRejected();
        unEmittedStartBookmarkIsRejected();
        System.out.println("AzurePatientSpeechTest PASS");
    }

    private static void trailingSuffixNeverMovesBackwards() throws Exception {
        Speech speech = speech("tm1", "words.", "tm2", "...");
        Map<String, Long> bookmarks = new HashMap<>();
        bookmarks.put("tm1", 82125000L);
        bookmarks.put("end", 90250000L);
        apply(speech, bookmarks, 82120000L);
        require(marker(speech, "tm2").getValue() == 8.2125,
                "the omitted trailing marker moved backward before the final spoken marker");
    }

    private static void decreasingInteriorBookmarkIsRejected() throws Exception {
        Speech speech = speech("tm1", "first ", "tm2", "second", "tm3", "...");
        Map<String, Long> bookmarks = new HashMap<>();
        bookmarks.put("tm1", 20000000L);
        bookmarks.put("tm2", 10000000L);
        bookmarks.put("tm3", 30000000L);
        bookmarks.put("end", 40000000L);
        expectIOException("Azure bookmark times are out of speech order",
                () -> apply(speech, bookmarks, 30000000L));
    }

    private static void unEmittedStartBookmarkIsRejected() throws Exception {
        Speech speech = speech("tm1", "words.", "tm2", "...");
        Map<String, Long> bookmarks = new HashMap<>();
        bookmarks.put("start", 0L);
        bookmarks.put("tm1", 10000000L);
        bookmarks.put("tm2", 20000000L);
        bookmarks.put("end", 30000000L);
        expectIOException("Azure returned an unknown bookmark start", () -> apply(speech, bookmarks, 20000000L));
    }

    private static Speech speech(String... elements) {
        Speech speech = new Speech((greta.core.util.CharacterManager) null);
        for (String element : elements) {
            if (element.startsWith("tm")) speech.addSpeechElement(new TimeMarker(element));
            else speech.addSpeechElement(element);
        }
        return speech;
    }

    private static TimeMarker marker(Speech speech, String name) {
        for (TimeMarker marker : speech.getTimeMarkers())
            if (name.equals(marker.getName())) return marker;
        throw new AssertionError("missing marker " + name);
    }

    private static void apply(Speech speech, Map<String, Long> bookmarks, long silence) throws Exception {
        // The constructor only requires an existing absolute replay directory;
        // no test needs to create or write an Azure recording directory.
        Path runtimeDirectory = Paths.get(System.getProperty("user.dir")).toAbsolutePath().normalize();
        AzurePatientSpeech bridge = new AzurePatientSpeech(null, runtimeDirectory.toString(),
                runtimeDirectory.resolve("azure-test-output"));
        set(bridge, "speech", speech);
        set(bridge, "bookmarks", bookmarks);
        set(bridge, "durationTicks", 90250000L);
        set(bridge, "trailingSilenceTicks", silence);
        Method method = AzurePatientSpeech.class.getDeclaredMethod("applyBookmarks");
        method.setAccessible(true);
        try {
            method.invoke(bridge);
        } catch (InvocationTargetException failure) {
            Throwable cause = failure.getCause();
            if (cause instanceof IOException) throw (IOException) cause;
            throw failure;
        }
    }

    private static void set(AzurePatientSpeech bridge, String name, Object value) throws Exception {
        Field field = AzurePatientSpeech.class.getDeclaredField(name);
        field.setAccessible(true);
        field.set(bridge, value);
    }

    private interface Checked { void run() throws Exception; }
    private static void expectIOException(String message, Checked check) throws Exception {
        try {
            check.run();
        } catch (IOException expected) {
            require(message.equals(expected.getMessage()), "unexpected Azure failure: " + expected.getMessage());
            return;
        }
        throw new AssertionError("unsafe Azure bookmark input was accepted: " + message);
    }

    private static void require(boolean condition, String message) {
        if (!condition) throw new AssertionError(message);
    }
}
