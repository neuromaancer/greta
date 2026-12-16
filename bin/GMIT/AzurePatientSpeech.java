import greta.core.behaviorrealizer.ClientPhoneme;
import greta.core.util.audio.Audio;
import greta.core.util.speech.Phoneme;
import greta.core.util.speech.Phoneme.PhonemeType;
import greta.core.util.speech.Speech;
import greta.core.util.speech.TTS;
import greta.core.util.time.TimeMarker;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.TimeUnit;
import javax.sound.sampled.AudioFormat;
import javax.sound.sampled.AudioInputStream;
import javax.sound.sampled.AudioSystem;
import javax.xml.XMLConstants;
import javax.xml.parsers.DocumentBuilderFactory;
import org.w3c.dom.Element;
import org.w3c.dom.Node;

/**
 * Azure Speech adapter for one GMIT actor. Patient B uses Jenny by default;
 * the opt-in three-voice pilot assigns explicit neutral en-US voices to the
 * facilitator and patient A. Requests are stored per actor for exact replay.
 */
final class AzurePatientSpeech implements TTS {
    static final String JENNY = "en-US-JennyNeural";
    private static final java.util.regex.Pattern VOICE_NAME = java.util.regex.Pattern.compile("en-US-[A-Za-z]+Neural");
    private static final int SAMPLE_RATE = 48000;
    private static final long TICKS_PER_SECOND = 10000000L;
    private static final long MAX_TICKS = 15 * TICKS_PER_SECOND;
    private static final long CLOSING_TOLERANCE_TICKS = TICKS_PER_SECOND / 10;
    // Same Azure viseme representatives as Greta's existing AzureTTS module.
    private static final String[] IPA = {
        "sil", "æ", "ɑ", "ɔ", "ɛ", "ɝ", "j", "w", "o", "aʊ", "ɔɪ",
        "aɪ", "h", "ɹ", "l", "s", "ʃ", "ð", "f", "d", "k", "p"
    };
    private final String actor;
    private final String voice;
    private final String prefix;
    private final Path python;
    private final Path worker;
    private final Path replayFrom;
    // Event-ID cache (RENDER_SPEC v2): <cache>/<event_id>/{input.ssml,speech.wav,timing.xml}, replay only.
    private final Path eventCache;
    private static final Map<String, String> EXPECTED_EVENT = new java.util.concurrent.ConcurrentHashMap<>();
    private final Path output;
    private final ClientPhoneme phonemeMap = new ClientPhoneme();
    private Speech speech;
    private Audio audio;
    private List<Phoneme> phonemes;
    private Map<String, Long> bookmarks;
    private long durationTicks;
    private long trailingSilenceTicks;
    private int requests;

    AzurePatientSpeech(String python, String replayFrom, Path output) {
        this("patient-b", JENNY, python, replayFrom, output);
    }

    AzurePatientSpeech(String actor, String voice, String python, String replayFrom, Path output) {
        this(actor, voice, python, replayFrom, null, output);
    }

    /** Replays only from the event-ID cache written by AzureScenarioSynthesis; never synthesizes. */
    static AzurePatientSpeech cached(String actor, String voice, String cacheDir, Path output) {
        return new AzurePatientSpeech(actor, voice, null, null, cacheDir, output);
    }

    private AzurePatientSpeech(String actor, String voice, String python, String replayFrom, String cacheDir, Path output) {
        this.actor = actor;
        this.voice = voice;
        prefix = requestPrefix(actor);
        if (voice == null || !VOICE_NAME.matcher(voice).matches())
            throw new IllegalArgumentException("Azure voice must be an en-US neural voice name");
        this.python = python == null ? null : Paths.get(python);
        this.replayFrom = replayFrom == null ? null : Paths.get(replayFrom);
        this.output = output;
        this.eventCache = cacheDir == null ? null : Paths.get(cacheDir);
        worker = Paths.get("..", "integrations", "gmit", "azure_speech.py").toAbsolutePath().normalize();
        if (eventCache != null) {
            if (this.python != null || this.replayFrom != null || !eventCache.isAbsolute() || !Files.isDirectory(eventCache))
                throw new IllegalArgumentException("The Azure event cache must be an absolute directory and the only speech source");
            return;
        }
        if ((this.python == null) == (this.replayFrom == null))
            throw new IllegalArgumentException("Choose one Azure speech source for " + actor);
        if (this.replayFrom != null && (!this.replayFrom.isAbsolute() || !Files.isDirectory(this.replayFrom)))
            throw new IllegalArgumentException("Azure replay requires an absolute directory from a previous recording");
        if (this.python != null && (!this.python.isAbsolute() || !Files.isRegularFile(this.python) || !Files.isRegularFile(worker)))
            throw new IllegalArgumentException("Azure replay requires an absolute Python path and the deployed worker");
    }

    static String requestPrefix(String actor) {
        if ("patient-b".equals(actor)) return "azure-b-";
        if ("patient-a".equals(actor)) return "azure-a-";
        if ("facilitator".equals(actor)) return "azure-f-";
        throw new IllegalArgumentException("Unknown Azure actor " + actor);
    }

    /** Parses {@code facilitator=en-US-AvaNeural,patient-a=en-US-AndrewNeural}. */
    static Map<String, String> parseVoices(String spec) { return parseVoices(spec, false); }

    /** With {@code allowB}, patient-b may also be assigned (event-cache mode for all three actors). */
    static Map<String, String> parseVoices(String spec, boolean allowB) {
        Map<String, String> voices = new java.util.LinkedHashMap<>();
        if (spec == null || spec.trim().isEmpty()) return voices;
        for (String entry : spec.split(",")) {
            String[] pair = entry.trim().split("=", -1);
            if (pair.length != 2 || !("facilitator".equals(pair[0]) || "patient-a".equals(pair[0]) || (allowB && "patient-b".equals(pair[0])))
                    || !VOICE_NAME.matcher(pair[1]).matches() || voices.put(pair[0], pair[1]) != null)
                throw new IllegalArgumentException("Azure voices must map facilitator/patient-a once each to en-US neural voices");
        }
        return voices;
    }

    String voice() { return voice; }

    /** Names the event the next synthesis for this actor belongs to (event-cache mode). */
    static void expectEvent(String actor, String eventId) {
        requestPrefix(actor);
        if (eventId == null || !eventId.matches("[A-Za-z0-9._-]+")) throw new IllegalArgumentException("Invalid event id " + eventId);
        EXPECTED_EVENT.put(actor, eventId);
    }

    /** The exact Azure SSML for a Greta speech: shared by playback and the synthesis-only pass. */
    static String azureDocument(Speech speech, String voice) throws Exception {
        // Reuse Greta's speech serialization so MeaningMiner token anchors and
        // spoken text keep their existing order. Azure uses named bookmarks.
        return speech.toSSML().toString(false)
                .replaceFirst("<prosody[^>]*>", "<voice name=\"" + voice + "\">")
                .replace("</prosody>", "</voice>")
                .replace("<mark name=", "<bookmark mark=");
    }

    @Override public synchronized void setSpeech(Speech speech) {
        if (this.speech == speech) return;
        this.speech = speech;
        audio = null;
        phonemes = null;
        bookmarks = null;
    }

    @Override public synchronized void compute(boolean temporize, boolean withAudio, boolean withPhonemes) {
        if (!temporize && !withAudio && !withPhonemes) return;
        try {
            if (audio == null) synthesize();
            if (temporize) applyBookmarks();
        } catch (InterruptedException interrupted) {
            Thread.currentThread().interrupt();
            throw new IllegalStateException("Azure Speech synthesis interrupted", interrupted);
        } catch (Exception failure) {
            throw new IllegalStateException("Azure Speech synthesis failed for " + actor, failure);
        }
    }

    @Override public synchronized List<Phoneme> getPhonemes() { return phonemes; }
    @Override public synchronized Audio getAudio() { return audio; }
    @Override public boolean isInterruptionReactionSupported() { return false; }

    private void synthesize() throws Exception {
        if (eventCache != null) { replayCachedEvent(); return; }
        Path directory = Files.createDirectory(output.resolve(String.format(prefix + "%03d", ++requests)));
        Path ssml = directory.resolve("input.ssml");
        Path wav = directory.resolve("speech.wav");
        Path timing = directory.resolve("timing.xml");
        String document = azureDocument(speech, voice);
        Files.write(ssml, document.getBytes(StandardCharsets.UTF_8));
        if (replayFrom != null) {
            Path original = replayFrom.resolve(directory.getFileName());
            if (!java.util.Arrays.equals(Files.readAllBytes(original.resolve("input.ssml")), Files.readAllBytes(ssml)))
                throw new IOException("Recorded Azure speech does not match this utterance, voice and bookmarks");
            Files.copy(original.resolve("speech.wav"), wav);
            Files.copy(original.resolve("timing.xml"), timing);
            readResult(wav, timing);
            System.out.println("GMIT_AZURE_TTS replayed actor=" + actor + " voice=" + voice + " request=" + requests);
            return;
        }
        Process process = new ProcessBuilder(python.toString(), worker.toString(), ssml.toAbsolutePath().toString(),
                wav.toAbsolutePath().toString(), timing.toAbsolutePath().toString(), "--voice", voice)
                .redirectErrorStream(true).redirectOutput(directory.resolve("worker.log").toFile()).start();
        try {
            if (!process.waitFor(25, TimeUnit.SECONDS))
                throw new IOException("Azure Speech worker timed out");
            if (process.exitValue() != 0) throw new IOException("Azure Speech worker failed; see " + directory.getFileName());
        } finally {
            if (process.isAlive()) {
                process.destroyForcibly();
                if (!process.waitFor(5, TimeUnit.SECONDS))
                    throw new IOException("Azure Speech worker did not exit after termination");
            }
        }
        readResult(wav, timing);
        System.out.println("GMIT_AZURE_TTS synthesized actor=" + actor + " voice=" + voice + " request=" + requests
                + " sample_rate=" + SAMPLE_RATE + " duration_ticks=" + durationTicks
                + " phonemes=" + phonemes.size() + " bookmarks=" + bookmarks.size());
    }

    private void replayCachedEvent() throws Exception {
        String eventId = EXPECTED_EVENT.remove(actor);
        if (eventId == null) throw new IOException("No expected event for cached Azure speech of " + actor);
        ++requests;
        Path directory = Files.createDirectory(output.resolve(prefix + eventId));
        Path ssml = directory.resolve("input.ssml");
        Files.write(ssml, FacilitatorWarmth.style(eventId, azureDocument(speech, voice)).getBytes(StandardCharsets.UTF_8));
        Path original = eventCache.resolve(eventId);
        if (!Files.isRegularFile(original.resolve("timing.xml")))
            throw new IOException("Azure event cache has no speech for " + eventId);
        if (!java.util.Arrays.equals(Files.readAllBytes(original.resolve("input.ssml")), Files.readAllBytes(ssml)))
            throw new IOException("Cached Azure speech does not match this utterance, voice and bookmarks: " + eventId);
        Path wav = directory.resolve("speech.wav"), timing = directory.resolve("timing.xml");
        Files.copy(original.resolve("speech.wav"), wav);
        Files.copy(original.resolve("timing.xml"), timing);
        readResult(wav, timing);
        System.out.println("GMIT_AZURE_TTS cached actor=" + actor + " voice=" + voice + " event_id=" + eventId
                + " duration_ticks=" + durationTicks);
    }

    private void readResult(Path wav, Path timing) throws Exception {
        DocumentBuilderFactory xml = DocumentBuilderFactory.newInstance();
        xml.setFeature("http://apache.org/xml/features/disallow-doctype-decl", true);
        xml.setAttribute(XMLConstants.ACCESS_EXTERNAL_DTD, "");
        xml.setAttribute(XMLConstants.ACCESS_EXTERNAL_SCHEMA, "");
        Element root = xml.newDocumentBuilder().parse(timing.toFile()).getDocumentElement();
        if (!"azure-speech".equals(root.getTagName()) || !voice.equals(root.getAttribute("voice"))
                || !Integer.toString(SAMPLE_RATE).equals(root.getAttribute("sample-rate")))
            throw new IOException("Unexpected Azure Speech timing metadata");
        long duration = Long.parseLong(root.getAttribute("duration-ticks"));
        if (duration <= 0 || duration > MAX_TICKS) throw new IOException("Azure speech duration is out of bounds");
        orderLateInitialSilence(root);
        List<Phoneme> segments = new ArrayList<>();
        Map<String, Long> markers = new HashMap<>();
        long previous = 0;
        long silence = -1;
        PhonemeType previousType = PhonemeType.pause;
        boolean hasSpeechViseme = false;
        for (Node child = root.getFirstChild(); child != null; child = child.getNextSibling()) {
            if (!(child instanceof Element)) continue;
            Element event = (Element) child;
            long ticks = Long.parseLong(event.getAttribute("ticks"));
            String id = event.getAttribute("id");
            // Some voices (e.g. Ava) report the closing silence viseme and the
            // final bookmarks up to 50 ms after the returned PCM ends. Clamp
            // only those closing events, within 100 ms; speech stays strict.
            if (ticks > duration && ticks - duration <= CLOSING_TOLERANCE_TICKS
                    && ("bookmark".equals(event.getTagName()) || "0".equals(id))) ticks = duration;
            if (ticks < 0 || ticks > duration) throw new IOException("Azure timing is outside the audio");
            if ("bookmark".equals(event.getTagName())) {
                if (id.isEmpty() || markers.put(id, ticks) != null) throw new IOException("Invalid or duplicate Azure bookmark");
            } else if ("viseme".equals(event.getTagName())) {
                int index = Integer.parseInt(id);
                if (ticks < previous || index < 0 || index >= IPA.length) throw new IOException("Invalid Azure viseme");
                appendSegment(segments, previousType, ticks - previous);
                previousType = phonemeMap.convertIPAPhoneme2GretaPhoneme(IPA[index]);
                if (previousType == null) throw new IOException("Unmapped Azure viseme " + index);
                if (previousType == PhonemeType.h) previousType = PhonemeType.a;
                previous = ticks;
                hasSpeechViseme |= index != 0 && ticks < duration;
                if (index != 0) silence = -1;
                else if (hasSpeechViseme && silence < 0) silence = ticks;
            } else throw new IOException("Unknown Azure timing event");
        }
        appendSegment(segments, previousType, duration - previous);
        if (!hasSpeechViseme || segments.size() < 3) throw new IOException("Azure speech has insufficient lip timing");
        try (java.io.BufferedInputStream file = new java.io.BufferedInputStream(Files.newInputStream(wav));
                AudioInputStream input = AudioSystem.getAudioInputStream(file)) {
            AudioFormat format = input.getFormat();
            long frames = input.getFrameLength();
            if (!AudioFormat.Encoding.PCM_SIGNED.equals(format.getEncoding()) || format.getSampleRate() != SAMPLE_RATE
                    || format.getSampleSizeInBits() != 16 || format.getChannels() != 1 || format.getFrameSize() != 2
                    || format.isBigEndian() || frames <= 0 || frames > 15L * SAMPLE_RATE
                    || Math.abs(duration - frames * TICKS_PER_SECOND / SAMPLE_RATE) > 1)
                throw new IOException("Azure WAV and timing metadata do not match");
            ByteArrayOutputStream pcm = new ByteArrayOutputStream((int) frames * 2);
            byte[] buffer = new byte[8192];
            for (int count; (count = input.read(buffer)) != -1;) {
                if (pcm.size() + count > frames * 2) throw new IOException("Azure WAV exceeds its frame length");
                pcm.write(buffer, 0, count);
            }
            if (pcm.size() != frames * 2) throw new IOException("Azure WAV is incomplete");
            audio = new Audio(format, pcm.toByteArray());
        }
        phonemes = segments;
        bookmarks = markers;
        durationTicks = duration;
        trailingSilenceTicks = silence;
    }

    // Jenny can deliver the time-zero silence callback after the closing silence.
    // Restore only that unique origin; ordinary backwards timestamps remain errors.
    static void orderLateInitialSilence(Element root) {
        org.w3c.dom.NodeList events = root.getElementsByTagName("viseme");
        int count = events.getLength();
        if (count < 4) return;
        Element first = (Element) events.item(0);
        Element closing = (Element) events.item(count - 2);
        Element origin = (Element) events.item(count - 1);
        if (first.getParentNode() != root || origin.getParentNode() != root
                || !"0".equals(first.getAttribute("id")) || !"0".equals(closing.getAttribute("id"))
                || !"0".equals(origin.getAttribute("id")) || !"0".equals(origin.getAttribute("ticks"))) return;
        // Some voices (e.g. Andrew) deliver the time-zero silence twice: once
        // in order and once after the closing silence. Drop only that exact
        // duplicate when every event between them is chronological.
        if ("0".equals(first.getAttribute("ticks"))) {
            for (int i = 1; i < count - 1; i++)
                if (Long.parseLong(((Element) events.item(i)).getAttribute("ticks")) <= 0) return;
            root.removeChild(origin);
            return;
        }
        for (int i = 0; i < count - 1; i++)
            if (Long.parseLong(((Element) events.item(i)).getAttribute("ticks")) <= 0) return;
        root.insertBefore(origin, first);
    }

    private static void appendSegment(List<Phoneme> phonemes, PhonemeType type, long ticks) {
        if (ticks > 0) phonemes.add(new Phoneme(type, ticks / (double) TICKS_PER_SECOND));
    }

    private void applyBookmarks() throws IOException {
        TimeMarker start = speech.getStart();
        TimeMarker end = speech.getEnd();
        List<TimeMarker> anchors = new ArrayList<>();
        Set<String> serialized = new HashSet<>();
        for (Object element : speech.getSpeechElements()) {
            if (!(element instanceof TimeMarker)) continue;
            TimeMarker marker = (TimeMarker) element;
            // Speech.toSSML deliberately omits the start sentinel at index 0.
            if (marker == start) continue;
            if (!serialized.add(marker.getName()))
                throw new IOException("Duplicate Greta marker in Azure SSML " + marker.getName());
            if (marker != start && marker != end) anchors.add(marker);
        }
        for (TimeMarker marker : speech.getTimeMarkers()) {
            if (marker != start && marker != end && !serialized.contains(marker.getName()))
                throw new IOException("Azure cannot safely order Greta marker " + marker.getName());
        }
        for (String marker : bookmarks.keySet()) {
            if (!serialized.contains(marker))
                throw new IOException("Azure returned an unknown bookmark " + marker);
        }
        // Azure may omit consecutive bookmarks after the final spoken word.
        // Only markers in the punctuation/whitespace suffix can share the
        // measured start of trailing silence. Interior anchors are required.
        Set<String> suffix = new HashSet<>();
        List<Object> elements = speech.getSpeechElements();
        for (int i = elements.size() - 1; i >= 0; i--) {
            Object element = elements.get(i);
            if (element instanceof TimeMarker) suffix.add(((TimeMarker) element).getName());
            else if (!(element instanceof String) || ((String) element).codePoints().anyMatch(Character::isLetterOrDigit)) break;
        }
        if (!start.isConcretized()) start.setValue(0);
        long previous = 0;
        int recovered = 0;
        for (TimeMarker marker : anchors) {
            Long recorded = bookmarks.get(marker.getName());
            long ticks;
            if (recorded == null) {
                if (trailingSilenceTicks < 0 || !suffix.contains(marker.getName()))
                    throw new IOException("Azure Speech omitted Greta's interior marker " + marker.getName());
                // Azure's first zero-viseme may precede the final spoken
                // bookmark by a sub-frame. Never move a valid anchor backward
                // when recovering only the terminal punctuation suffix.
                ticks = Math.max(trailingSilenceTicks, previous);
                bookmarks.put(marker.getName(), ticks);
                recovered++;
            } else {
                ticks = recorded;
            }
            if (ticks < previous) throw new IOException("Azure bookmark times are out of speech order");
            marker.setValue(start.getValue() + ticks / (double) TICKS_PER_SECOND);
            previous = ticks;
        }
        end.setValue(start.getValue() + durationTicks / (double) TICKS_PER_SECOND);
        System.out.println("GMIT_AZURE_TTS anchors actor=" + actor + " request=" + requests
                + " recovered_suffix=" + recovered + " trailing_silence_ticks=" + trailingSilenceTicks);
    }
}
