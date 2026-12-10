import greta.core.util.speech.Speech;
import greta.core.util.time.TimeMarker;
import java.io.IOException;
import java.lang.reflect.Field;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.nio.file.Files;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import javax.sound.sampled.*;
import java.util.HashMap;
import java.util.Map;

/** Focused regression checks for Azure bookmark ordering and suffix recovery. */
public final class AzurePatientSpeechTest {
    public static void main(String[] args) throws Exception {
        trailingSuffixNeverMovesBackwards();
        decreasingInteriorBookmarkIsRejected();
        unEmittedStartBookmarkIsRejected();
        lateInitialSilencePreservesSpeech();
        voiceSpecificationIsValidated();
        if (args.length == 1) {
            Path sample = Paths.get(args[0]);
            AzurePatientSpeech actual = readAudio(sample.resolve("speech.wav"), sample.resolve("timing.xml"));
            double seconds = actual.getPhonemes().stream().mapToDouble(p -> p.getDuration()).sum();
            require(Math.abs(seconds - actual.getAudio().getBuffer().length / 96000.0) < .000001,
                    "recorded phonemes span the exact PCM duration");
            System.out.println("Recorded sample: " + actual.getPhonemes().size() + " segments, " + seconds + " seconds");
        }
        System.out.println("AzurePatientSpeechTest PASS");
    }

    private static void voiceSpecificationIsValidated() {
        Map<String, String> voices = AzurePatientSpeech.parseVoices("facilitator=en-US-AvaNeural,patient-a=en-US-AndrewNeural");
        require(voices.size() == 2 && "en-US-AndrewNeural".equals(voices.get("patient-a")), "pilot voices parse per actor");
        require(AzurePatientSpeech.parseVoices(null).isEmpty(), "no pilot voices by default");
        for (String invalid : new String[]{"patient-b=en-US-AvaNeural", "facilitator=en-GB-SoniaNeural",
                "facilitator=en-US-AvaNeural,facilitator=en-US-EmmaNeural", "facilitator=en-US-Ava<Neural"}) {
            try { AzurePatientSpeech.parseVoices(invalid); throw new AssertionError("accepted " + invalid); }
            catch (IllegalArgumentException expected) { }
        }
        require("azure-f-".equals(AzurePatientSpeech.requestPrefix("facilitator"))
                && "azure-a-".equals(AzurePatientSpeech.requestPrefix("patient-a"))
                && "azure-b-".equals(AzurePatientSpeech.requestPrefix("patient-b")), "requests stay separate per actor");
    }

    private static AzurePatientSpeech readAudio(Path wav, Path timing) throws Exception {
        AzurePatientSpeech bridge = new AzurePatientSpeech(null, wav.toAbsolutePath().getParent().toString(), wav.getParent());
        Method read = AzurePatientSpeech.class.getDeclaredMethod("readResult", Path.class, Path.class);
        read.setAccessible(true);
        try { read.invoke(bridge, wav, timing); }
        catch (InvocationTargetException failure) {
            if (failure.getCause() instanceof IOException) throw (IOException)failure.getCause();
            throw failure;
        }
        return bridge;
    }

    private static void writeTiming(Path path, String events) throws Exception {
        String header = "<azure-speech voice='en-US-JennyNeural' sample-rate='48000' duration-ticks='10000000'>";
        Files.write(path, (header + events + "</azure-speech>").getBytes(StandardCharsets.UTF_8));
    }

    private static void lateInitialSilencePreservesSpeech() throws Exception {
        Path dir = Files.createTempDirectory("azure-viseme-test");
        Path wav = dir.resolve("speech.wav"), timing = dir.resolve("timing.xml");
        try {
            byte[] pcm = new byte[96000];
            for (int i = 0; i < pcm.length; i++) pcm[i] = (byte)i;
            try (AudioInputStream input = new AudioInputStream(new java.io.ByteArrayInputStream(pcm),
                    new AudioFormat(48000, 16, 1, true, false), 48000);
                    java.io.OutputStream out = Files.newOutputStream(wav)) {
                AudioSystem.write(input, AudioFileFormat.Type.WAVE, out);
            }
            String origin = "<viseme id='0' ticks='0'/>";
            String events = "<viseme id='0' ticks='500000'/><viseme id='18' ticks='1000000'/>"
                    + "<viseme id='19' ticks='5000000'/><viseme id='0' ticks='9000000'/>";
            writeTiming(timing, origin + events);
            AzurePatientSpeech sorted = readAudio(wav, timing);
            writeTiming(timing, events + origin);
            AzurePatientSpeech late = readAudio(wav, timing);
            require(Arrays.equals(pcm, late.getAudio().getBuffer()), "PCM preserved");
            require(sorted.getPhonemes().size() == late.getPhonemes().size(), "segment count preserved");
            for (int i = 0; i < sorted.getPhonemes().size(); i++) {
                greta.core.util.speech.Phoneme a = sorted.getPhonemes().get(i), b = late.getPhonemes().get(i);
                require(a.getPhonemeType() == b.getPhonemeType() && a.getDuration() == b.getDuration(),
                        "every timed phoneme matches chronological callbacks");
            }
            // A duplicate time-zero silence after the closing silence is dropped (Andrew).
            writeTiming(timing, origin + events + origin);
            AzurePatientSpeech duplicate = readAudio(wav, timing);
            require(duplicate.getPhonemes().size() == sorted.getPhonemes().size(), "duplicate origin dropped");
            for (String invalid : new String[]{origin + origin + events + origin, events + "<viseme id='18' ticks='0'/>",
                    events.replace("ticks='5000000'", "ticks='800000'") + origin,
                    events.replace("id='18'", "id='22'") + origin}) {
                writeTiming(timing, invalid);
                expectIOException("Invalid Azure viseme", () -> readAudio(wav, timing));
            }
            // A closing silence or bookmark up to 100 ms after the PCM is clamped to its end;
            // later closing events and any speech viseme past the end still fail.
            writeTiming(timing, events.replace("9000000", "10500000") + "<bookmark id='end' ticks='10500000'/>" + origin);
            AzurePatientSpeech clamped = readAudio(wav, timing);
            require(Math.abs(clamped.getPhonemes().stream().mapToDouble(p -> p.getDuration()).sum() - 1.0) < 1e-9,
                    "clamped closing events keep the exact PCM span");
            writeTiming(timing, events.replace("9000000", "11000001") + origin);
            expectIOException("Azure timing is outside the audio", () -> readAudio(wav, timing));
            writeTiming(timing, events.replace("<viseme id='0' ticks='9000000'/>", "<viseme id='19' ticks='10000001'/>") + origin);
            expectIOException("Azure timing is outside the audio", () -> readAudio(wav, timing));
        } finally {
            Files.deleteIfExists(timing); Files.deleteIfExists(wav); Files.deleteIfExists(dir);
        }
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
