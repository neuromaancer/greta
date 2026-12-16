import java.io.File;
import java.io.IOException;
import java.lang.reflect.Method;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * Opt-in warmer facilitator: for listed turns, the first (social) part is spoken with its own prosody (default
 * 10% slower, then a 400 ms pause), and the facilitator shows a fixed expression while she says it. Off unless
 * GRETA_GMIT_FACILITATOR_WARMTH names an absolute tab-separated file:
 *   option TAB pause TAB 400                  (explicit pause in ms after the social part; 0 = Azure's own)
 *   option TAB prosody TAB rate="-10%"        (prosody attributes of the social part)
 *   option TAB scope TAB turn                 (prosody on the whole turn; the face still ends with the social part)
 *   option TAB listen TAB 0.6                 (strength of the listening expression)
 *   face TAB name TAB 12=0.5,6=0.4,f59=0.5    (action unit = intensity 0..1; fN = factor 0..1 on FAP channel N)
 *   turn TAB event_id TAB face name TAB social text
 *   listen TAB event_id TAB face name         (patient turn: the facilitator shows the face while listening)
 * The expression is added after Greta's lip blender, so jaw, lip opening and protrusion keep their values.
 */
final class FacilitatorWarmth {
    private static final String DEFAULT_PROSODY = "rate=\"-10%\"";
    private static final int DEFAULT_PAUSE = 400;
    private static String prosody = DEFAULT_PROSODY;
    private static int pause = DEFAULT_PAUSE;
    private static double listenStrength = .6;
    private static boolean wholeTurn;
    /** An XML comment: marks the end of the social part without changing the speech. */
    private static final String SOCIAL_END = "<!--social-end-->";
    static final int FRAME_MILLIS = 40;
    /** The listening face starts 1 s into the patient's turn and is skipped if less than 1 s would remain. */
    static final int LISTEN_DELAY_MILLIS = 1000, LISTEN_MIN_MILLIS = 1000, LISTEN_FADE_IN_FRAMES = 20;
    /** Fade in from speech start, or through the silent gap before it; fade out after the social part. */
    static final int FADE_IN_FRAMES = 10, GAP_FADE_IN_FRAMES = 20, GAP_DELAY_FRAMES = 2, FADE_OUT_FRAMES = 15, RELEASE_FRAMES = 10;
    /** Lip corners and width, lower eyelids, brows and cheeks (MPEG-4 FAP numbers). */
    static final List<Integer> CHANNELS = Arrays.asList(6, 7, 12, 13, 53, 54, 59, 60, 21, 22, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42);

    static final class Entry {
        final String face, social;
        Entry(String face, String social) { this.face = face; this.social = social; }
    }

    static final class Segment {
        final String event, face;
        final int start, fadeIn, fadeOut;
        final double strength;
        volatile int holdEnd = Integer.MAX_VALUE / 2;
        int applied;
        Segment(String event, String face, int start, int fadeIn) { this(event, face, start, fadeIn, FADE_OUT_FRAMES, 1); }
        Segment(String event, String face, int start, int fadeIn, int fadeOut, double strength) {
            this.event = event; this.face = face; this.start = start; this.fadeIn = fadeIn; this.fadeOut = fadeOut; this.strength = strength;
        }
        double weight(int frame) {
            return strength * Math.min(smooth((frame - start) / (double)fadeIn), 1 - smooth((frame - holdEnd) / (double)fadeOut));
        }
        boolean covers(int frame) { return frame >= start && frame <= holdEnd + fadeOut + RELEASE_FRAMES; }
    }

    private static final Map<String, Entry> TURNS = new LinkedHashMap<>();
    private static final Map<String, String> LISTEN = new LinkedHashMap<>();
    private static final Map<String, Map<Integer, Double>> FACES = new LinkedHashMap<>();
    private static final Map<String, Map<Integer, Double>> FACTORS = new LinkedHashMap<>();
    private static final Map<String, int[]> deltas = new LinkedHashMap<>();
    private static final List<Segment> segments = new ArrayList<>();
    static {
        String path = System.getenv("GRETA_GMIT_FACILITATOR_WARMTH");
        if (path != null && !path.trim().isEmpty()) {
            try {
                File file = new File(path);
                if (!file.isAbsolute()) throw new IOException("The warmth file must be absolute");
                parse(new String(Files.readAllBytes(file.toPath()), StandardCharsets.UTF_8));
            } catch (IOException error) { throw new IllegalArgumentException("Invalid facilitator warmth file", error); }
        }
    }

    private FacilitatorWarmth() { }

    static double smooth(double t) { t = Math.max(0, Math.min(1, t)); return t * t * (3 - 2 * t); }
    static boolean enabled() { return !TURNS.isEmpty() || !LISTEN.isEmpty(); }

    static void parse(String text) {
        TURNS.clear(); LISTEN.clear(); FACES.clear(); FACTORS.clear();
        prosody = DEFAULT_PROSODY; pause = DEFAULT_PAUSE; listenStrength = .6; wholeTurn = false;
        for (String line : text.split("\r?\n")) {
            if (line.trim().isEmpty() || line.startsWith("#")) continue;
            String[] cells = line.split("\t", -1);
            if ("option".equals(cells[0]) && cells.length == 3) {
                if ("pause".equals(cells[1]) && cells[2].matches("\\d{1,4}")) pause = Integer.parseInt(cells[2]);
                else if ("prosody".equals(cells[1]) && cells[2].matches("([a-z]+=\"[^\"<>&]+\" ?)+")) prosody = cells[2].trim();
                else if ("scope".equals(cells[1]) && cells[2].matches("social|turn")) wholeTurn = "turn".equals(cells[2]);
                else if ("listen".equals(cells[1]) && Double.parseDouble(cells[2]) > 0 && Double.parseDouble(cells[2]) <= 1) listenStrength = Double.parseDouble(cells[2]);
                else throw new IllegalArgumentException("Invalid warmth option: " + line);
            } else if ("listen".equals(cells[0]) && cells.length == 3 && FACES.containsKey(cells[2])) {
                if (LISTEN.put(cells[1], cells[2]) != null) throw new IllegalArgumentException("Duplicate listening turn " + cells[1]);
            } else if ("face".equals(cells[0]) && cells.length == 3) {
                Map<Integer, Double> units = new LinkedHashMap<>(), factors = new LinkedHashMap<>();
                for (String item : cells[2].split(",")) {
                    String[] pair = item.split("=");
                    double value = Double.parseDouble(pair[1]);
                    if (!(value >= 0 && value <= 1)) throw new IllegalArgumentException("Action unit outside [0,1]: " + item);
                    String name = pair[0].trim();
                    if (name.startsWith("f")) {
                        int channel = Integer.parseInt(name.substring(1));
                        if (!CHANNELS.contains(channel)) throw new IllegalArgumentException("Not an expression channel: " + item);
                        factors.put(channel, value);
                    } else units.put(Integer.valueOf(name), value);
                }
                FACES.put(cells[1], units);
                FACTORS.put(cells[1], factors);
            } else if ("turn".equals(cells[0]) && cells.length == 4 && FACES.containsKey(cells[2]) && !cells[3].trim().isEmpty()) {
                if (TURNS.put(cells[1], new Entry(cells[2], cells[3])) != null) throw new IllegalArgumentException("Duplicate warmth turn " + cells[1]);
            } else throw new IllegalArgumentException("Invalid warmth line: " + line);
        }
    }

    /** Returns {@code document} unchanged unless the event is listed. Every word bookmark is kept. */
    static String style(String eventId, String document) {
        Entry entry = TURNS.get(eventId);
        if (entry == null) return document;
        int from = document.indexOf('>', document.indexOf("<voice ")) + 1;
        String wanted = entry.social.replaceAll("\\s+", "");
        int matched = 0, i = from;
        while (matched < wanted.length()) {
            if (i >= document.length()) throw new IllegalArgumentException("Social part not found in " + eventId);
            char c = document.charAt(i);
            if (c == '<') { i = document.indexOf('>', i) + 1; continue; }
            int next = i + 1;
            if (c == '&') {
                next = document.indexOf(';', i) + 1;
                c = entity(document.substring(i, next));
            }
            i = next;
            if (Character.isWhitespace(c)) continue;
            if (c != wanted.charAt(matched++)) throw new IllegalArgumentException("Social part does not match the speech of " + eventId);
        }
        if (wholeTurn) {
            int close = document.indexOf("</voice>", i);
            if (close < 0) throw new IllegalArgumentException("No voice end in " + eventId);
            return document.substring(0, from) + "<prosody " + prosody + ">" + document.substring(from, i)
                    + (pause > 0 ? "<break time=\"" + pause + "ms\"/>" : "") + SOCIAL_END + document.substring(i, close) + "</prosody>" + document.substring(close);
        }
        return document.substring(0, from) + "<prosody " + prosody + ">" + document.substring(from, i) + "</prosody>"
                + (pause > 0 ? "<break time=\"" + pause + "ms\"/>" : "") + document.substring(i);
    }

    private static char entity(String name) {
        switch (name) {
            case "&apos;": case "&#39;": return '\'';
            case "&quot;": return '"';
            case "&amp;": return '&';
            case "&lt;": return '<';
            case "&gt;": return '>';
            default: throw new IllegalArgumentException("Unexpected entity " + name);
        }
    }

    /** End of the social part in ms after speech start: the closing silence before the first task bookmark. */
    static long socialEndMillis(String ssml, String timing) {
        Matcher next = Pattern.compile("(?:</prosody>|" + SOCIAL_END + ")(?:<break [^>]*/>)?\\s*<bookmark mark=\"([^\"]+)\"/>").matcher(ssml);
        if (!next.find()) throw new IllegalStateException("No bookmark after the social part");
        Matcher time = Pattern.compile("<bookmark id=\"" + next.group(1) + "\" ticks=\"(\\d+)\"").matcher(timing);
        if (!time.find()) throw new IllegalStateException("No Azure time for " + next.group(1));
        long task = Long.parseLong(time.group(1)), silence = -1;
        // Azure adds its own sentence pause to the break, so use the last silence before the task.
        Matcher quiet = Pattern.compile("<viseme id=\"0\" ticks=\"(\\d+)\"").matcher(timing);
        while (quiet.find()) { long ticks = Long.parseLong(quiet.group(1)); if (ticks < task) silence = Math.max(silence, ticks); }
        if (silence <= 0) throw new IllegalStateException("No silence before the task part");
        return silence / 10000L;
    }

    static synchronized void install(Map<String, Object> objects) throws Exception {
        if (!enabled()) return;
        if (!System.getProperty("gmit.modiff.dir", "").trim().isEmpty()) throw new IllegalArgumentException("Facilitator warmth cannot run with MODIFF");
        Object au = objects.get("gmit-facilitator-au");
        if (au == null) throw new IllegalStateException("Missing gmit-facilitator-au");
        Class<?> frameType = au.getClass().getClassLoader().loadClass("greta.core.repositories.AUAPFrame");
        for (Map.Entry<String, Map<Integer, Double>> face : FACES.entrySet()) {
            Object input = frameType.getConstructor(int.class).newInstance(0);
            for (Map.Entry<Integer, Double> unit : face.getValue().entrySet())
                frameType.getMethod("setAUAPboth", int.class, double.class).invoke(input, unit.getKey(), unit.getValue());
            Object output = au.getClass().getMethod("toFAPFrame", frameType).invoke(au, input);
            Method value = output.getClass().getMethod("getValue", int.class);
            int[] delta = new int[CHANNELS.size()];
            boolean any = false;
            for (int i = 0; i < delta.length; i++) {
                Double factor = FACTORS.get(face.getKey()).get(CHANNELS.get(i));
                delta[i] = (int)Math.round(((Number)value.invoke(output, CHANNELS.get(i))).intValue() * (factor == null ? 1 : factor));
                any |= delta[i] != 0;
            }
            if (!any) throw new IllegalStateException("Expression has no visible channel: " + face.getKey());
            deltas.put(face.getKey(), delta);
            System.out.println("GMIT_WARMTH face=\"" + face.getKey() + "\" units=" + face.getValue() + " factors=" + FACTORS.get(face.getKey()) + " channels=" + CHANNELS + " delta=" + Arrays.toString(delta));
        }
    }

    /** A patient starts speaking: show the listening face from 1 s into the turn, released into the next turn. */
    static synchronized void listening(String eventId, long start, long end) {
        String face = LISTEN.get(eventId);
        if (face == null) return;
        boolean used = end - start >= LISTEN_DELAY_MILLIS + LISTEN_MIN_MILLIS;
        if (used) {
            Segment segment = new Segment(eventId, face, (int)((start + LISTEN_DELAY_MILLIS) / FRAME_MILLIS), LISTEN_FADE_IN_FRAMES, GAP_FADE_IN_FRAMES, listenStrength);
            // Same start and length as the fade-in of her own turn, so the same face grows without a dip.
            segment.holdEnd = (int)(end / FRAME_MILLIS) + GAP_DELAY_FRAMES;
            segments.add(segment);
        }
        System.out.println("GMIT_WARMTH listening event_id=" + eventId + " face=\"" + face + "\" used=" + used
                + " start_frame=" + (start + LISTEN_DELAY_MILLIS) / FRAME_MILLIS + " end_frame=" + end / FRAME_MILLIS + " strength=" + listenStrength);
    }

    /** The next utterance is listed: fade in during the silent gap after {@code previousEnd}. */
    static synchronized void upcoming(String eventId, long previousEnd) {
        Entry entry = TURNS.get(eventId);
        if (entry != null) segments.add(new Segment(eventId, entry.face, (int)(previousEnd / FRAME_MILLIS) + GAP_DELAY_FRAMES, GAP_FADE_IN_FRAMES));
    }

    static synchronized void started(String eventId, long start, File eventCache) throws IOException {
        Entry entry = TURNS.get(eventId);
        if (entry == null) return;
        if (eventCache == null) throw new IllegalStateException("Facilitator warmth needs the Azure event cache");
        Segment segment = null;
        for (Segment candidate : segments) if (candidate.event.equals(eventId)) segment = candidate;
        if (segment == null) segments.add(segment = new Segment(eventId, entry.face, (int)(start / FRAME_MILLIS), FADE_IN_FRAMES));
        File directory = new File(eventCache, eventId);
        long social = socialEndMillis(new String(Files.readAllBytes(new File(directory, "input.ssml").toPath()), StandardCharsets.UTF_8),
                new String(Files.readAllBytes(new File(directory, "timing.xml").toPath()), StandardCharsets.UTF_8));
        segment.holdEnd = (int)((start + social) / FRAME_MILLIS);
        System.out.println("GMIT_WARMTH scheduled event_id=" + eventId + " face=\"" + entry.face + "\" start_frame=" + segment.start
                + " speech_frame=" + start / FRAME_MILLIS + " social_end_frame=" + segment.holdEnd + " social_ms=" + social);
    }

    /** Adds the expression to a live facilitator frame coming out of the lip blender. */
    static synchronized void applyFace(String actor, Object frame) throws Exception {
        if (segments.isEmpty() || !"facilitator".equals(actor)) return;
        int number = ((Number)frame.getClass().getMethod("getFrameNumber").invoke(frame)).intValue();
        double[] sum = new double[CHANNELS.size()];
        boolean[] used = new boolean[sum.length];
        for (Segment segment : segments) {
            if (!segment.covers(number)) continue;
            double weight = segment.weight(number);
            int[] delta = deltas.get(segment.face);
            for (int i = 0; i < delta.length; i++) if (delta[i] != 0) { used[i] = true; sum[i] += delta[i] * weight; }
            if (weight > .99 * segment.strength) segment.applied++;
        }
        Method get = frame.getClass().getMethod("getValue", int.class);
        Method set = frame.getClass().getMethod("setMaskAndValue", int.class, boolean.class, int.class);
        for (int i = 0; i < sum.length; i++) if (used[i]) {
            int channel = CHANNELS.get(i);
            set.invoke(frame, channel, true, ((Number)get.invoke(frame, channel)).intValue() + (int)Math.round(sum[i]));
        }
    }

    static synchronized void verify() {
        for (Segment segment : segments) {
            if (segment.applied == 0) throw new IllegalStateException("The expression never reached the facilitator: " + segment.event);
            System.out.println("GMIT_WARMTH verified event_id=" + segment.event + " full_frames=" + segment.applied);
        }
    }
}
