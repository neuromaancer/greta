import greta.core.util.CharacterManager;
import greta.core.util.speech.Speech;
import greta.core.util.xml.XML;
import greta.core.util.xml.XMLParser;
import greta.core.util.xml.XMLTree;
import java.io.File;
import java.io.IOException;
import java.io.PrintWriter;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.security.MessageDigest;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.TimeUnit;
import javax.sound.sampled.AudioInputStream;
import javax.sound.sampled.AudioSystem;

/**
 * Synthesis-only pass (RENDER_SPEC v2, section 2): builds, for every turn of a replay, the exact
 * Azure SSML that Greta sends during playback, synthesizes each turn once and caches it by event ID.
 * The cache is the speech source of {@code Start-GMIT.ps1 -AzureCache}; durations come from the cached PCM.
 *
 * Usage (run from the runtime bin directory, classpath Modular.jar + compiled GMIT classes):
 *   AzureScenarioSynthesis replay.xml voices cacheDir python        synthesize missing events, write durations
 *   AzureScenarioSynthesis replay.xml voices --compare runDir       compare SSML with a previous run (no Azure)
 * where voices = facilitator=en-US-AvaNeural,patient-a=en-US-AndrewNeural,patient-b=en-US-JennyNeural.
 */
public final class AzureScenarioSynthesis {
    private AzureScenarioSynthesis() { }
    private static long lastRequest;

    public static void main(String[] args) throws Exception {
        if (args.length != 4) throw new IllegalArgumentException("Usage: replay.xml voices (cacheDir python | --compare runDir)");
        SmokeProbe.Scenario scenario = SmokeProbe.readScenario(new File(args[0]));
        Map<String, String> voices = AzurePatientSpeech.parseVoices(args[1], true);
        if (voices.size() != 3) throw new IllegalArgumentException("Assign Azure voices to all three actors");
        if ("--compare".equals(args[2])) { compare(scenario, voices, Paths.get(args[3])); return; }
        synthesize(scenario, voices, Paths.get(args[2]).toAbsolutePath(), Paths.get(args[3]));
    }

    /** The exact playback SSML for one turn: PTB token markers -> BML speech -> Greta Speech -> Azure document. */
    static String ssml(SmokeProbe.Turn turn, String voice) throws Exception {
        String markup = MeaningMinerBridge.bml(AzureScenarioSynthesis.class.getClassLoader(), turn.eventId, turn.text);
        XMLParser parser = XML.createParser();
        parser.setValidating(false);
        XMLTree bml = parser.parseBuffer(markup);
        XMLTree speechTree = null;
        for (XMLTree child : bml.getChildrenElement()) if ("speech".equals(child.getName())) speechTree = child;
        if (speechTree == null) throw new IOException("No speech element for " + turn.eventId);
        Speech speech = new Speech((CharacterManager) null);
        speech.readFromXML(speechTree, false);
        return FacilitatorWarmth.style(turn.eventId, AzurePatientSpeech.azureDocument(speech, voice));
    }

    private static void compare(SmokeProbe.Scenario scenario, Map<String, String> voices, Path run) throws Exception {
        Map<String, Integer> ordinal = new HashMap<>();
        int same = 0, total = 0;
        for (SmokeProbe.Turn turn : scenario.turns) {
            int n = ordinal.merge(turn.actor, 1, Integer::sum);
            Path recorded = run.resolve(String.format(AzurePatientSpeech.requestPrefix(turn.actor) + "%03d", n)).resolve("input.ssml");
            if (!Files.isRegularFile(recorded)) continue;
            total++;
            boolean equal = java.util.Arrays.equals(Files.readAllBytes(recorded), ssml(turn, voices.get(turn.actor)).getBytes(StandardCharsets.UTF_8));
            if (equal) same++;
            else System.out.println("SSML_DIFFERS event_id=" + turn.eventId + " actor=" + turn.actor + " recorded=" + recorded);
        }
        System.out.println("SSML_COMPARE identical=" + same + " compared=" + total + " turns=" + scenario.turns.size());
        if (same != total || total == 0) System.exit(3);
    }

    private static void synthesize(SmokeProbe.Scenario scenario, Map<String, String> voices, Path cache, Path python) throws Exception {
        Path worker = Paths.get("..", "integrations", "gmit", "azure_speech.py").toAbsolutePath().normalize();
        if (!python.isAbsolute() || !Files.isRegularFile(python) || !Files.isRegularFile(worker))
            throw new IllegalArgumentException("Synthesis requires an absolute Python path and the deployed worker");
        Files.createDirectories(cache);
        int synthesized = 0, reused = 0;
        StringBuilder table = new StringBuilder("sequence,event_id,source_event_id,source_turn,actor,voice,duration_ms,duration_ticks,ssml_sha256,text_characters\n");
        for (SmokeProbe.Turn turn : scenario.turns) {
            String voice = voices.get(turn.actor);
            String document = ssml(turn, voice);
            Path directory = cache.resolve(turn.eventId);
            Path ssml = directory.resolve("input.ssml"), wav = directory.resolve("speech.wav"), timing = directory.resolve("timing.xml");
            if (Files.isRegularFile(timing)) {
                // Synthesize once: a cached event must still match the current SSML exactly.
                if (!java.util.Arrays.equals(Files.readAllBytes(ssml), document.getBytes(StandardCharsets.UTF_8)))
                    throw new IOException("Cached SSML differs for " + turn.eventId + "; use a new cache directory");
                reused++;
            } else {
                if (Files.exists(directory)) {
                    // Resume an entry whose earlier attempts all failed: same SSML, no audio was published.
                    if (Files.exists(wav) || !java.util.Arrays.equals(Files.readAllBytes(ssml), document.getBytes(StandardCharsets.UTF_8)))
                        throw new IOException("Inconsistent incomplete cache entry " + directory + "; inspect it explicitly");
                } else {
                    Files.createDirectory(directory);
                    Files.write(ssml, document.getBytes(StandardCharsets.UTF_8));
                }
                // At most three requests per event; each attempt keeps its own log. The worker publishes
                // nothing on failure, so a retry never mixes partial results.
                for (int attempt = 1; ; attempt++) {
                    // Pace consecutive requests (gmit.azure.minIntervalMillis, default 0) for rate-limited tiers.
                    long wait = lastRequest + Long.getLong("gmit.azure.minIntervalMillis", 0L) - System.currentTimeMillis();
                    if (wait > 0) Thread.sleep(wait);
                    lastRequest = System.currentTimeMillis();
                    Path log = directory.resolve("worker-attempt-" + attempt + ".log");
                    Process process = new ProcessBuilder(python.toString(), worker.toString(), ssml.toString(), wav.toString(),
                            timing.toString(), "--voice", voice).redirectErrorStream(true).redirectOutput(log.toFile()).start();
                    boolean finished = process.waitFor(60, TimeUnit.SECONDS);
                    if (!finished) { process.destroyForcibly(); process.waitFor(10, TimeUnit.SECONDS); }
                    if (finished && process.exitValue() == 0 && Files.isRegularFile(timing)) break;
                    System.out.println("AZURE_SYNTHESIS_RETRY event_id=" + turn.eventId + " attempt=" + attempt
                            + (finished ? " exit=" + process.exitValue() : " timeout"));
                    if (attempt == 4) throw new IOException("Azure synthesis failed four times for " + turn.eventId + "; see worker-attempt-*.log");
                    if (Files.exists(timing) || Files.exists(wav)) throw new IOException("Partial Azure output after a failed attempt: " + directory);
                    Thread.sleep(20000L * attempt); // 20, 40, 60 s: outlasts a 60-second rate window
                }
                synthesized++;
            }
            long frames;
            try (AudioInputStream input = AudioSystem.getAudioInputStream(wav.toFile())) { frames = input.getFrameLength(); }
            String ticks = timingTicks(timing);
            table.append(turn.sequence).append(',').append(turn.eventId).append(',').append(nullToEmpty(turn.sourceEventId)).append(',')
                    .append(nullToEmpty(turn.sourceTurn)).append(',').append(turn.actor).append(',').append(voice).append(',')
                    .append(frames * 1000L / 48000L).append(',').append(ticks).append(',')
                    .append(sha256(document.getBytes(StandardCharsets.UTF_8))).append(',').append(turn.text.length()).append('\n');
            System.out.println("AZURE_SYNTHESIS event_id=" + turn.eventId + " actor=" + turn.actor + " voice=" + voice
                    + " duration_ms=" + (frames * 1000L / 48000L));
        }
        Path durations = cache.resolve("durations.csv");
        Files.write(durations, table.toString().getBytes(StandardCharsets.UTF_8));
        System.out.println("AZURE_SYNTHESIS_COMPLETE session_id=" + scenario.sessionId + " turns=" + scenario.turns.size()
                + " synthesized=" + synthesized + " reused=" + reused + " durations=" + durations);
    }

    private static String timingTicks(Path timing) throws Exception {
        String xml = new String(Files.readAllBytes(timing), StandardCharsets.UTF_8);
        java.util.regex.Matcher m = java.util.regex.Pattern.compile("duration-ticks=\"(\\d+)\"").matcher(xml);
        if (!m.find()) throw new IOException("No duration in " + timing);
        return m.group(1);
    }

    private static String nullToEmpty(String value) { return value == null ? "" : value; }

    static String sha256(byte[] bytes) throws Exception {
        StringBuilder hex = new StringBuilder();
        for (byte b : MessageDigest.getInstance("SHA-256").digest(bytes)) hex.append(String.format("%02x", b));
        return hex.toString();
    }
}
