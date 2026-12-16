import java.awt.BorderLayout;
import java.awt.Font;
import java.awt.Frame;
import java.awt.GraphicsEnvironment;
import java.awt.Rectangle;
import java.awt.event.ComponentAdapter;
import java.awt.event.ComponentEvent;
import java.io.File;
import java.lang.reflect.*;
import java.util.*;
import java.util.concurrent.*;
import javax.swing.*;
import javax.xml.XMLConstants;
import javax.xml.parsers.DocumentBuilder;
import javax.xml.parsers.DocumentBuilderFactory;
import org.w3c.dom.Document;
import org.w3c.dom.Element;
import org.w3c.dom.Node;
import org.w3c.dom.NodeList;
import org.xml.sax.SAXException;

/** Bounded transcript replay; optional external MODIFF worker never generates dialogue. */
public final class SmokeProbe {
    private static final Map<String, Object> objects = new LinkedHashMap<>();
    private static final Map<String, List<Object>> audio = new ConcurrentHashMap<>();
    private static final Set<String> meaningPlans = new HashSet<>();
    private static final long MEANING_RESTORE_OBSERVATION_MILLIS = 100;
    private static final long MEANING_WATCHDOG_GRACE_MILLIS = 1000;
    private static File output;
    private static Object captureTarget;
    private static volatile Throwable failure;
    private static int diagnosticCaptureCount;
    private static long diagnosticCaptureMaxMillis;
    private static String activeProvenance = "Synthetic authored dialogue";
    private static ReplaySubtitles subtitles;
    private static ReplayVideo video;
    private static Method videoClock;
    private static RecordingFrameWorker frameWorker;
    private static int firstVideoTurn = 1, lastVideoTurn = Integer.MAX_VALUE;
    private static int partialWarmup = -1, playedFrom = 1, playedTo = 0;
    private static Turn upcomingTurn; // the scenario turn after the one being played (D-016 name pre-turn)
    private static String precedingActor; // speaker of the previous replay turn, played or skipped
    private static boolean insideVideoWindow = true;
    private static long videoWindowEnd = -1;
    private static String completionSummary;
    private static final String[] ACTORS = {"facilitator", "patient-a", "patient-b"};
    // Actors whose Azure speech is synthesized live receive the longer TTS wait.
    private static final Set<String> AZURE_SYNTHESIS = new java.util.HashSet<>();
    // RENDER_SPEC v2: all three actors replay from an event-ID Azure cache (no synthesis during playback).
    private static String azureEventCache;

    @FunctionalInterface
    interface RecordingTask {
        void run() throws Exception;
    }

    /** A slow Ogre readback or disk write must not hold up the actor scheduling thread. */
    static final class RecordingFrameWorker implements AutoCloseable {
        private final Queue<RecordingTask> audio = new ConcurrentLinkedQueue<>();
        private final ExecutorService executor = Executors.newSingleThreadExecutor(task -> {
            Thread worker = new Thread(task, "gmit-recording-frames");
            worker.setDaemon(true);
            return worker;
        });
        private Future<?> frame;

        void request(RecordingTask capture) throws Exception {
            // A capture starts only when its predecessor has finished. There is no frame backlog.
            if (frame != null && !frame.isDone()) return;
            awaitFrame();
            frame = executor.submit(() -> {
                drainAudio();
                capture.run();
                return null;
            });
        }

        void audio(RecordingTask task) { audio.add(task); }

        private void drainAudio() throws Exception {
            for (RecordingTask item; (item = audio.poll()) != null;) item.run();
        }

        void awaitFrame() throws Exception {
            if (frame == null) return;
            Future<?> pending = frame;
            try {
                pending.get(15, TimeUnit.SECONDS);
            } catch (ExecutionException failed) {
                throw new IllegalStateException("Recording frame worker failed", failed.getCause());
            } finally {
                if (pending.isDone()) frame = null;
            }
        }

        boolean stopped() { return executor.isTerminated(); }

        @Override public void close() throws Exception {
            try {
                awaitFrame();
                drainAudio();
            } finally {
                executor.shutdownNow();
                if (!executor.awaitTermination(2, TimeUnit.SECONDS))
                    throw new IllegalStateException("Recording frame worker did not stop");
            }
        }
    }

    static final class Turn {
        final int sequence;
        final String eventId;
        final String actor;
        final String stage;
        final String act;
        final String text;
        final String sourceEventId;
        final String sourceTurn;
        final int chunkIndex;
        final int chunkCount;
        String addressee; // optional D-016 addressee from the replay (v2 rendering)
        Turn(int sequence, String eventId, String actor, String stage, String act, String text) {
            this(sequence, eventId, actor, stage, act, text, null, null, 1, 1);
        }
        Turn(int sequence, String eventId, String actor, String stage, String act, String text, String sourceEventId, String sourceTurn, int chunkIndex, int chunkCount) {
            this.sequence = sequence;
            this.eventId = eventId;
            this.actor = actor;
            this.stage = stage;
            this.act = act;
            this.text = text;
            this.sourceEventId = sourceEventId; this.sourceTurn = sourceTurn;
            this.chunkIndex = chunkIndex; this.chunkCount = chunkCount;
        }
    }

    static final class Scenario {
        final String sessionId;
        final String title;
        final String provenance;
        final String condition;
        final List<Turn> turns;
        Scenario(String sessionId, String title, String provenance, String condition, List<Turn> turns) {
            this.sessionId = sessionId; this.title = title; this.provenance = provenance; this.condition = condition; this.turns = turns;
        }
    }

    private static final class Caption {
        private final JDialog frame;
        private final JTextArea text;
        private final Frame player;
        private final ComponentAdapter playerListener;
        private volatile boolean cancelled;
        private javax.swing.Timer subtitleTicker;
        private String shownSubtitle = "";
        Caption(final String title) throws Exception {
            final JDialog[] holder = new JDialog[1];
            final JTextArea[] area = new JTextArea[1];
            final Frame[] owner = new Frame[1];
            final ComponentAdapter[] listener = new ComponentAdapter[1];
            SwingUtilities.invokeAndWait(() -> {
                Frame player = (Frame)objects.get("gmit-player");
                JDialog value = new JDialog(player, "GMIT | Group MI replay", false);
                value.setDefaultCloseOperation(WindowConstants.DO_NOTHING_ON_CLOSE);
                value.setLayout(new BorderLayout(8, 8));
                JLabel label = new JLabel(title);
                label.setFont(label.getFont().deriveFont(Font.BOLD, 16f));
                label.setBorder(BorderFactory.createEmptyBorder(8, 8, 0, 8));
                JTextArea body = new JTextArea(4, 52);
                body.setEditable(false);
                body.setLineWrap(true);
                body.setWrapStyleWord(true);
                body.setFont(body.getFont().deriveFont(20f));
                body.setBorder(BorderFactory.createEmptyBorder(8, 8, 8, 8));
                JButton stop = new JButton("Stop run");
                stop.addActionListener(event -> { cancelled = true; stopTicker(); value.dispose(); });
                value.add(label, BorderLayout.NORTH);
                value.add(new JScrollPane(body), BorderLayout.CENTER);
                value.add(stop, BorderLayout.SOUTH);
                value.pack();
                Rectangle screen = GraphicsEnvironment.getLocalGraphicsEnvironment().getMaximumWindowBounds();
                Rectangle playerBounds = player == null ? screen : player.getBounds();
                place(value, playerBounds, screen);
                if (player != null) {
                    ComponentAdapter reposition = new ComponentAdapter() {
                        @Override public void componentMoved(ComponentEvent event) { place(value, player.getBounds(), screen); }
                        @Override public void componentResized(ComponentEvent event) { place(value, player.getBounds(), screen); }
                    };
                    player.addComponentListener(reposition);
                    listener[0] = reposition;
                }
                value.setVisible(true);
                holder[0] = value;
                area[0] = body;
                owner[0] = player;
            });
            frame = holder[0];
            text = area[0];
            player = owner[0];
            playerListener = listener[0];
        }
        private static void place(JDialog dialog, Rectangle playerBounds, Rectangle screen) {
            int x = playerBounds.x + (playerBounds.width - dialog.getWidth()) / 2;
            x = Math.max(screen.x, Math.min(x, screen.x + screen.width - dialog.getWidth()));
            int y = playerBounds.y + playerBounds.height - dialog.getHeight() - 24;
            y = Math.max(screen.y, Math.min(y, screen.y + screen.height - dialog.getHeight()));
            dialog.setLocation(x, y);
        }
        void startSubtitleTicker(final Method clock) throws Exception {
            SwingUtilities.invokeAndWait(() -> {
                if (subtitleTicker != null || subtitles == null) return;
                subtitleTicker = new javax.swing.Timer(40, event -> {
                    try {
                        String value = subtitles.textAt(((Number)clock.invoke(null)).longValue());
                        if (!value.equals(shownSubtitle)) {
                            text.setText(value);
                            shownSubtitle = value;
                        }
                    } catch (Throwable subtitleFailure) {
                        stopTicker();
                        if (failure == null) failure = subtitleFailure;
                        log("subtitle_ticker_failed " + subtitleFailure);
                    }
                });
                subtitleTicker.start();
            });
        }
        private void stopTicker() {
            if (subtitleTicker != null) subtitleTicker.stop();
            subtitleTicker = null;
        }
        void close() throws Exception {
            SwingUtilities.invokeAndWait(() -> {
                stopTicker();
                if (player != null && playerListener != null) player.removeComponentListener(playerListener);
                frame.dispose();
            });
        }
        void checkCancelled() {
            if (cancelled) throw new CancelledException("Group MI run stopped by user");
        }
    }
    private static final class CancelledException extends RuntimeException {
        CancelledException(String message) { super(message); }
    }
    private static Object call(Object o, String name, Class<?>[] types, Object... args) throws Exception {
        return o.getClass().getMethod(name, types).invoke(o, args);
    }
    private static Object call(Object o, String name) throws Exception {
        return call(o, name, new Class<?>[0]);
    }
    private static void log(String value) { System.out.println("GMIT_PROBE " + value); }
    private static void title(String value) throws Exception {
        final Frame player = (Frame)objects.get("gmit-player");
        SwingUtilities.invokeAndWait(() -> player.setTitle("GMIT | " + value));
    }
    private static String speakerLabel(String actor) {
        if ("facilitator".equals(actor)) return "Facilitator";
        if ("patient-a".equals(actor)) return "A";
        if ("patient-b".equals(actor)) return "B";
        throw new IllegalArgumentException("Unsupported actor: " + actor);
    }
    private static String readerFor(String actor) {
        if ("facilitator".equals(actor)) return "gmit-facilitator-open-reader";
        if ("patient-a".equals(actor)) return "gmit-patient-a-reader";
        if ("patient-b".equals(actor)) return "gmit-patient-b-reader";
        throw new IllegalArgumentException("Unsupported actor: " + actor);
    }
    private static boolean isKnownActor(String actor) {
        for (String known : ACTORS) if (known.equals(actor)) return true;
        return false;
    }
    private static String requiredAttribute(Element element, String name) {
        String value = element.getAttribute(name);
        if (value == null || value.trim().isEmpty()) throw new IllegalArgumentException("Missing " + name + " on " + element.getTagName());
        return value;
    }
    private static Element oneDirectChild(Element parent, String name) {
        Element result = null;
        NodeList children = parent.getChildNodes();
        for (int i = 0; i < children.getLength(); i++) {
            Node child = children.item(i);
            if (child.getNodeType() != Node.ELEMENT_NODE) continue;
            if (!name.equals(child.getNodeName())) throw new IllegalArgumentException("Unsupported child " + child.getNodeName() + " in " + parent.getTagName());
            if (result != null) throw new IllegalArgumentException("Duplicate " + name + " in " + parent.getTagName());
            result = (Element) child;
        }
        if (result == null) throw new IllegalArgumentException("Missing " + name + " in " + parent.getTagName());
        return result;
    }
    private static String plainText(Element textElement) {
        StringBuilder value = new StringBuilder();
        NodeList children = textElement.getChildNodes();
        for (int i = 0; i < children.getLength(); i++) {
            Node child = children.item(i);
            if (child.getNodeType() == Node.TEXT_NODE || child.getNodeType() == Node.CDATA_SECTION_NODE) value.append(child.getNodeValue());
            else if (child.getNodeType() == Node.ELEMENT_NODE) throw new IllegalArgumentException("Nested markup is not allowed in text");
            else if (child.getNodeType() != Node.COMMENT_NODE) throw new IllegalArgumentException("Unsupported text node type");
        }
        return value.toString();
    }
    private static String optionalAttribute(Element element, String name) { String value = element.getAttribute(name); return value == null || value.trim().isEmpty() ? null : value; }
    private static int optionalPositive(Element element, String name, int fallback) {
        String value = optionalAttribute(element, name); if (value == null) return fallback;
        try { int parsed = Integer.parseInt(value); if (parsed < 1) throw new NumberFormatException(value); return parsed; }
        catch (NumberFormatException bad) { throw new IllegalArgumentException("Invalid " + name, bad); }
    }
    static Scenario readScenario(File scenarioFile) throws Exception {
        if (!scenarioFile.isFile()) throw new IllegalArgumentException("Scenario does not exist: " + scenarioFile);
        DocumentBuilderFactory factory = DocumentBuilderFactory.newInstance();
        factory.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, true);
        factory.setFeature("http://apache.org/xml/features/disallow-doctype-decl", true);
        factory.setFeature("http://xml.org/sax/features/external-general-entities", false);
        factory.setFeature("http://xml.org/sax/features/external-parameter-entities", false);
        factory.setXIncludeAware(false);
        factory.setExpandEntityReferences(false);
        try {
            factory.setAttribute(XMLConstants.ACCESS_EXTERNAL_DTD, "");
            factory.setAttribute(XMLConstants.ACCESS_EXTERNAL_SCHEMA, "");
        } catch (IllegalArgumentException unsupported) {
            throw new IllegalStateException("Secure XML parser attributes are unavailable", unsupported);
        }
        DocumentBuilder builder = factory.newDocumentBuilder();
        builder.setEntityResolver((publicId, systemId) -> { throw new SAXException("External XML resolution is disabled"); });
        Document document = builder.parse(scenarioFile);
        Element root = document.getDocumentElement();
        if (!"gmit-session".equals(root.getTagName())) throw new IllegalArgumentException("Expected gmit-session root");
        if (!"1".equals(requiredAttribute(root, "schema_version"))) throw new IllegalArgumentException("Unsupported schema_version");
        String provenance = requiredAttribute(root, "provenance");
        String floorMode = requiredAttribute(root, "floor_mode");
        boolean synthetic = "synthetic-authored".equals(provenance) && "scripted-f-a-b".equals(floorMode);
        boolean replay = ("gmit-generated".equals(provenance) || "transcript-import".equals(provenance)) && "recorded".equals(floorMode);
        if (!synthetic && !replay) throw new IllegalArgumentException("Unsupported provenance/floor_mode combination");
        String condition = optionalAttribute(root, "condition");
        if (condition != null && !"pure".equals(condition) && !"rl".equals(condition) && !"unknown".equals(condition)) throw new IllegalArgumentException("Unsupported condition");
        String sessionId = requiredAttribute(root, "session_id");
        String title = requiredAttribute(root, "title");
        List<Turn> turns = new ArrayList<>();
        Set<String> eventIds = new HashSet<>();
        int expectedSequence = 1;
        NodeList children = root.getChildNodes();
        for (int i = 0; i < children.getLength(); i++) {
            Node child = children.item(i);
            if (child.getNodeType() != Node.ELEMENT_NODE) continue;
            if (!"turn".equals(child.getNodeName())) throw new IllegalArgumentException("Unsupported element in scenario: " + child.getNodeName());
            Element turn = (Element)child;
            int sequence;
            try { sequence = Integer.parseInt(requiredAttribute(turn, "sequence")); }
            catch (NumberFormatException invalid) { throw new IllegalArgumentException("Invalid turn sequence", invalid); }
            if (sequence != expectedSequence++) throw new IllegalArgumentException("Turn sequences must be contiguous from 1");
            String eventId = requiredAttribute(turn, "event_id");
            if (!eventId.matches("[A-Za-z0-9][A-Za-z0-9._-]*") || !eventIds.add(eventId)) throw new IllegalArgumentException("Invalid or duplicate event_id: " + eventId);
            String actor = requiredAttribute(turn, "actor_id");
            if (!isKnownActor(actor)) throw new IllegalArgumentException("Unsupported actor_id: " + actor);
            String stage = requiredAttribute(turn, "stage");
            String act = requiredAttribute(turn, "act");
            String text = plainText(oneDirectChild(turn, "text"));
            if (text == null || text.trim().isEmpty() || text.length() > 300) throw new IllegalArgumentException("Turn text must contain 1..300 characters");
            String sourceEventId = optionalAttribute(turn, "source_event_id");
            String sourceTurn = optionalAttribute(turn, "source_turn");
            int chunkIndex = optionalPositive(turn, "chunk_index", 1), chunkCount = optionalPositive(turn, "chunk_count", 1);
            if (chunkIndex > chunkCount) throw new IllegalArgumentException("chunk_index exceeds chunk_count");
            Turn parsed = new Turn(sequence, eventId, actor, stage, act, text, sourceEventId, sourceTurn, chunkIndex, chunkCount);
            String addressee = optionalAttribute(turn, "addressee");
            if (addressee != null) {
                boolean valid = "facilitator".equals(actor) ? ("patient-a".equals(addressee) || "patient-b".equals(addressee))
                        : ("patient-a".equals(actor) && "patient-b".equals(addressee)) || ("patient-b".equals(actor) && "patient-a".equals(addressee));
                if (!valid) throw new IllegalArgumentException("Invalid addressee " + addressee + " for " + actor + " in " + eventId);
                parsed.addressee = addressee;
            }
            // v2 (D-016) fails closed when a peer-addressed act reaches playback without its addressee.
            if ("v2".equals(System.getProperty("gmit.nonverbal")) && !"facilitator".equals(actor) && addressee == null
                    && ("PEER_UPTAKE".equals(act) || "PEER_QUESTION".equals(act) || "PEER_BUILD".equals(act) || "PEER_SHARE".equals(act)))
                throw new IllegalArgumentException("v2 replay lacks the D-016 addressee of " + act + " turn " + eventId);
            turns.add(parsed);
        }
        if (synthetic) {
            if (turns.size() < 4 || turns.size() > 16) throw new IllegalArgumentException("Scenario must contain 4..16 turns");
            if (turns.size() % 3 != 1) throw new IllegalArgumentException("scripted-f-a-b requires F,A,B cycles followed by a final facilitator turn");
            for (int i = 0; i < turns.size(); i++) if (!ACTORS[i % ACTORS.length].equals(turns.get(i).actor)) throw new IllegalArgumentException("scripted-f-a-b actor order mismatch at turn " + (i + 1));
        } else if (turns.isEmpty() || turns.size() > 256) {
            throw new IllegalArgumentException("Recorded replay must contain 1..256 chunks");
        } else {
            for (int i = 0; i < turns.size(); i++) {
                Turn turn = turns.get(i);
                if (turn.chunkCount > 1) {
                    if (turn.sourceEventId == null) throw new IllegalArgumentException("Chunked replay turn requires source_event_id");
                    if (turn.chunkIndex == 1 && i + turn.chunkCount > turns.size()) throw new IllegalArgumentException("Incomplete chunk sequence");
                    if (turn.chunkIndex > 1) {
                        if (i == 0) throw new IllegalArgumentException("Replay cannot begin with a later chunk");
                        Turn previous = turns.get(i - 1);
                        if (!turn.actor.equals(previous.actor) || !turn.sourceEventId.equals(previous.sourceEventId) || turn.chunkIndex != previous.chunkIndex + 1 || turn.chunkCount != previous.chunkCount) throw new IllegalArgumentException("Replay chunks must be consecutive for one actor and source event");
                    }
                }
            }
        }
        return new Scenario(sessionId, title, provenance, condition, turns);
    }
    private static String escapeXml(String value) {
        return value.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;").replace("\"", "&quot;").replace("'", "&apos;");
    }
    private static File writeBml(Turn turn) throws Exception {
        File result = new File(output, String.format("scenario-%03d-%s.xml", turn.sequence, turn.actor));
        String xml = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n"
            + "<bml>\n"
            + "  <speech id=\"scenario_" + turn.sequence + "\" start=\"0.0\" language=\"english\" voice=\"marytts\" type=\"SAPI4\" text=\"\">\n"
            + "    <description level=\"1\" type=\"gretabml\"><reference>tmp/from-fml-apml.pho</reference></description>\n"
            + "    <tm id=\"t1\"/>\n"
            + "    " + escapeXml(turn.text) + "\n"
            + "    <tm id=\"t2\"/>\n"
            + "  </speech>\n"
            + "</bml>\n";
        java.nio.file.Files.write(result.toPath(), xml.getBytes("UTF-8"));
        return result;
    }
    private static void assertAudioCounts(Map<String, Integer> expected) {
        for (String actor : ACTORS) {
            int actual = audio.get(actor).size();
            if (actual != expected.get(actor)) throw new IllegalStateException("Unexpected audio count for " + actor + ": " + actual + " expected " + expected.get(actor));
        }
    }
    private static void sampleFaces(int sequence, String speaker) throws Exception {
        SeatedScene.checkHealthy();
        SeatedScene.verifyPose();
        ListenerGaze.verify();
        GazeModiffAdapter.checkHealthy();
        for (String actor : audio.keySet()) {
            Object frame = call(objects.get("gmit-"+actor+"-avatar"),"getCurrentFAPFrame");
            int jaw = (Integer)call(frame,"getValue",new Class<?>[]{int.class},3);
            if (!actor.equals(speaker) && jaw != 0) throw new IllegalStateException("Inactive actor jaw moved: " + actor);
            log("fap sequence="+sequence+" actor="+actor
                +" jaw="+jaw
                +" eyelid_l="+call(frame,"getValue",new Class<?>[]{int.class},19)
                +" eyelid_r="+call(frame,"getValue",new Class<?>[]{int.class},20));
        }
    }
    private static void capture(String name) throws Exception {
        // Keep the bounded Meaning arm window ahead of an expensive readback.
        // This is a no-op outside a bound MeaningMiner turn.
        SeatedScene.observeMeaningGesture();
        if (video != null && !insideVideoWindow) return;
        long captureStarted = System.currentTimeMillis();
        if (video != null && !name.equals("00-scene") && (frameWorker != null
                || "1".equals(System.getenv("GRETA_GMIT_VIDEO_REUSE_DIAGNOSTICS")))) {
            String reference = video.diagnosticFrameReference();
            if (reference != null) {
                log("diagnostic_frame name=" + name + " " + reference);
                diagnosticCaptureCount++;
                diagnosticCaptureMaxMillis = Math.max(diagnosticCaptureMaxMillis, System.currentTimeMillis() - captureStarted);
                return;
            }
        }
        if (captureTarget == null) {
            Object player = objects.get("gmit-player");
            if (player == null) throw new IllegalStateException("Ogre player failed to load");
            final Frame playerFrame = (Frame)player;
            SwingUtilities.invokeAndWait(() -> { playerFrame.toFront(); playerFrame.repaint(); });
            long readyBy = System.currentTimeMillis()+30000;
            Object camera = call(player, "getCamera");
            while (camera == null && System.currentTimeMillis()<readyBy) {
                if (failure != null) throw new IllegalStateException("Renderer initialization failed",failure);
                Thread.sleep(250); camera = call(player,"getCamera");
            }
            if (camera == null) throw new IllegalStateException("Ogre camera not initialized");
            // Capture the existing scene and camera using Greta's own offscreen target.
            // Window back-buffer capture can return black when the window is occluded.
            Class<?> texture = player.getClass().getClassLoader().loadClass("greta.auxiliary.player.ogre.OgreRenderTexture");
            captureTarget = texture.getConstructor(camera.getClass()).newInstance(camera);
            boolean fullHD = Boolean.getBoolean("gmit.video.fullHD");
            int captureWidth = fullHD ? 1920 : Integer.getInteger("gmit.capture.width", 920);
            int captureHeight = fullHD ? 1080 : (int)Math.round(captureWidth * 576.0 / 920.0);
            if (captureWidth < 640 || captureWidth > 2560) throw new IllegalArgumentException("Capture width must be 640 to 2560");
            call(captureTarget,"setSize",new Class<?>[]{int.class,int.class},captureWidth,captureHeight);
            call(captureTarget,"prepareCapture");
            Thread.sleep(300);
            log("capture=OgreRenderTexture same_player_camera=true desktop_visibility=unverified");
        }
        int w = (Integer) call(captureTarget, "getCaptureWidth");
        int h = (Integer) call(captureTarget, "getCaptureHeight");
        byte[] rgb = (byte[]) call(captureTarget, "getCaptureData");
        if (w <= 0 || h <= 0 || rgb.length != w * h * 3) throw new IllegalStateException("Invalid render buffer");
        if (Boolean.getBoolean("gmit.video.fullHD"))
            ReplayVideo.writePpm(new File(output, name + ".ppm"), w, h, rgb, null);
        else
            ReplayVideo.writeFrame(ReplayVideo.sceneImage(w, h, rgb), new File(output, name + ".png"));
        diagnosticCaptureCount++;
        diagnosticCaptureMaxMillis = Math.max(diagnosticCaptureMaxMillis, System.currentTimeMillis() - captureStarted);
    }
    private static void recordVideoFrame(Method clock) throws Exception {
        if (video == null || !insideVideoWindow) return;
        if (frameWorker != null) {
            frameWorker.request(() -> captureVideoFrame(clock));
            return;
        }
        if (!video.isDue(((Number)clock.invoke(null)).longValue())) return;
        SeatedScene.observeMeaningGesture();
        captureVideoFrame(clock);
    }
    private static void captureVideoFrame(Method clock) throws Exception {
        if (!video.isDue(((Number)clock.invoke(null)).longValue())) return;
        long readStarted = System.nanoTime();
        int w=(Integer)call(captureTarget,"getCaptureWidth"), h=(Integer)call(captureTarget,"getCaptureHeight");
        byte[] rgb=(byte[])call(captureTarget,"getCaptureData");
        long readMillis = (System.nanoTime() - readStarted) / 1000000;
        long now=((Number)clock.invoke(null)).longValue();
        long writeStarted = System.nanoTime();
        video.frame(w,h,rgb,now,frameWorker != null || subtitles == null ? "" : subtitles.textAt(now));
        long writeMillis = (System.nanoTime() - writeStarted) / 1000000;
        if (readMillis + writeMillis >= 200)
            log("slow_video_frame greta_timer_millis=" + now + " read_ms=" + readMillis + " write_ms=" + writeMillis);
    }
    private static void recordVideoFrame() throws Exception { if (video != null) recordVideoFrame(videoClock); }
    private static void observeAudio(final String actor) throws Exception {
        audio.put(actor, new CopyOnWriteArrayList<>());
        Object performer = objects.get("gmit-" + actor + "-audio");
        Method add = null;
        for (Method m : performer.getClass().getMethods()) if (m.getName().equals("addAudioPerformer")) add = m;
        if (add == null) throw new IllegalStateException("Missing audio observer API");
        Class<?> iface = add.getParameterTypes()[0];
        Object listener = Proxy.newProxyInstance(iface.getClassLoader(), new Class<?>[]{iface}, (p,m,args) -> {
            if (m.getName().equals("performAudios")) {
                for (Object a : (List<?>) args[0]) {
                    audio.get(actor).add(a);
                    log("audio_scheduled actor=" + actor + " duration_ms=" + call(a,"getDurationMillis"));
                    call(a, "save", new Class<?>[]{File.class}, new File(output, actor + "-" + audio.get(actor).size() + ".wav"));
                }
            } else if (m.getName().equals("hashCode")) return System.identityHashCode(p);
            else if (m.getName().equals("equals")) return p == args[0];
            else if (m.getName().equals("toString")) return "GMIT audio observer " + actor;
            return null;
        });
        add.invoke(performer, listener);
        if (Boolean.getBoolean("gmit.audio.muted")) {
            Object avatar = objects.get("gmit-" + actor + "-avatar");
            call(performer, "removeAudioPerformer", new Class<?>[]{iface}, avatar);
            log("audio_output_muted actor=" + actor + " synthesis_and_observation=true");
        }
    }
    private static void playTurn(int ordinal, int total, String actor, String readerId, File bml,
                                 Map<String, Integer> expected, int turnGap, Caption caption, Turn scenarioTurn,
                                 String nextSpeaker) throws Exception {
        assertAudioCounts(expected);
        if (caption != null) caption.checkCancelled();
        Method clock = objects.get("gmit-player").getClass().getClassLoader()
                .loadClass("greta.core.util.time.Timer").getMethod("getTimeMillis");
        if (video != null) {
            boolean included = firstVideoTurn <= ordinal && ordinal <= lastVideoTurn;
            if (insideVideoWindow && !included) {
                if (frameWorker != null) frameWorker.awaitFrame();
                videoWindowEnd = ((Number)clock.invoke(null)).longValue();
            }
            insideVideoWindow = included;
        }
        recordVideoFrame(clock);
        if (frameWorker != null) frameWorker.awaitFrame();
        title("Turn " + ordinal + "/" + total + ": " + speakerLabel(actor));
        boolean meaningTurn = scenarioTurn != null && meaningPlans.contains(scenarioTurn.eventId);
        log("dispatch sequence=" + ordinal + " actor=" + actor + " route="
                + (meaningTurn ? "meaningminer-planner" : "bml-reader") + " file=" + bml.getName());
        if (scenarioTurn != null) log("scenario_event event_id=" + scenarioTurn.eventId + " source_sequence=" + scenarioTurn.sequence + " source_event_id=" + scenarioTurn.sourceEventId + " source_turn=" + scenarioTurn.sourceTurn + " chunk=" + scenarioTurn.chunkIndex + "/" + scenarioTurn.chunkCount + " stage=" + scenarioTurn.stage + " act=" + scenarioTurn.act);
        if (azureEventCache != null) AzurePatientSpeech.expectEvent(actor, scenarioTurn.eventId);
        if (meaningTurn) MeaningMinerBridge.dispatch(actor, scenarioTurn.eventId);
        else call(objects.get(readerId), "load", new Class<?>[]{String.class}, bml.getPath());
        long until = System.currentTimeMillis()
                + (AZURE_SYNTHESIS.contains(actor) ? 35000 : 10000);
        Map<String, Integer> scheduled = new HashMap<>(expected);
        scheduled.put(actor, expected.get(actor) + 1);
        while (audio.get(actor).size() == expected.get(actor) && System.currentTimeMillis() < until) {
            if (caption != null) caption.checkCancelled();
            if (failure != null) throw new IllegalStateException("Playback thread failed", failure);
            for (String other : ACTORS) if (!other.equals(actor) && audio.get(other).size() != expected.get(other))
                throw new IllegalStateException("Audio routed to wrong actor: " + other);
            if (audio.get(actor).size() > scheduled.get(actor)) throw new IllegalStateException("Duplicate audio for " + actor);
            Thread.sleep(meaningTurn ? 10 : 100);
        }
        assertAudioCounts(scheduled);
        Object a = audio.get(actor).get(expected.get(actor));
        long duration = ((Number)call(a,"getDurationMillis")).longValue();
        if (duration <= 0 || duration > 15000) throw new IllegalStateException("Unexpected generated audio duration: " + duration);
        // Greta Timer-domain schedule bounds, not a claim of physical speaker playback.
        long start = ((Number)call(a,"getTimeMillis")).longValue();
        long end = ((Number)call(a,"getEndMillis")).longValue();
        if (meaningTurn) SeatedScene.bindMeaningTurn(actor, scenarioTurn.eventId, start, end);
        if (scenarioTurn != null && subtitles != null && insideVideoWindow) {
            subtitles.schedule(scenarioTurn.sequence, scenarioTurn.eventId, scenarioTurn.actor, scenarioTurn.text,
                    scenarioTurn.sourceEventId, scenarioTurn.sourceTurn, scenarioTurn.chunkIndex,
                    scenarioTurn.chunkCount, start, end);
            log("subtitle_scheduled event_id=" + scenarioTurn.eventId + " actor=" + scenarioTurn.actor
                    + " start_greta_ms=" + start + " end_greta_ms=" + end);
            if (video != null) {
                String audioFile = actor + "-" + (expected.get(actor) + 1) + ".wav";
                RecordingTask event = () -> video.audio(scenarioTurn.eventId, scenarioTurn.actor, audioFile, start, end);
                if (frameWorker == null) event.run();
                else frameWorker.audio(event);
            }
        }
        String gazePeer = ListenerGaze.answerPeer(gazePeer(actor, ordinal), actor, precedingActor,
                scenarioTurn == null ? null : scenarioTurn.addressee, ListenerGaze.individualists());
        long gazeSeed = Long.getLong("gmit.gaze.seed", 711L).longValue()
                ^ (scenarioTurn == null ? ordinal : scenarioTurn.eventId.hashCode());
        List<ListenerGaze.Mention> mentions = nameMentions(scenarioTurn);
        String preTurn = null;
        List<ListenerGaze.Mention> upcoming = nameMentions(upcomingTurn);
        if (!upcoming.isEmpty()) {
            ListenerGaze.Mention first = upcoming.get(0);
            for (ListenerGaze.Mention m : upcoming) if (m.offsetMillis < first.offsetMillis) first = m;
            if (ListenerGaze.nameNeedsPreTurn(first.offsetMillis)) preTurn = first.target;
        }
        ListenerGaze.scheduleSpeech(actor, gazePeer, nextSpeaker, start, end, gazeSeed,
                scenarioTurn == null ? null : scenarioTurn.addressee, mentions, preTurn);
        if (scenarioTurn != null) FacilitatorWarmth.started(scenarioTurn.eventId, start, azureEventCache == null ? null : new File(azureEventCache));
        if (scenarioTurn != null) FacilitatorWarmth.listening(scenarioTurn.eventId, start, end);
        if (upcomingTurn != null) FacilitatorWarmth.upcoming(upcomingTurn.eventId, end);
        if (caption != null) caption.startSubtitleTicker(clock);
        long engineNow = ((Number)clock.invoke(null)).longValue();
        long remaining = end-engineNow;
        if (remaining < 0 || remaining > 15000) throw new IllegalStateException("Unexpected audio schedule");
        long stop = System.currentTimeMillis() + remaining + turnGap * 1000L
                + MeaningGesture.MAX_DIRECT_RESTORE_AFTER_AUDIO_MILLIS
                + MEANING_RESTORE_OBSERVATION_MILLIS + MEANING_WATCHDOG_GRACE_MILLIS;
        int frame = 0;
        boolean capturedSpeakerShift = false;
        boolean capturedHandoff = false;
        int meaningCapture = 0;
        while (true) {
            long restoreEnd = meaningTurn ? SeatedScene.meaningRestoreMillis(actor, scenarioTurn.eventId) : 0;
            if (restoreEnd > end + MeaningGesture.MAX_DIRECT_RESTORE_AFTER_AUDIO_MILLIS)
                throw new IllegalStateException("MeaningMiner return exceeds the bounded post-speech interval");
            long observedEnd = Math.max(end + turnGap * 1000L,
                    restoreEnd == 0 ? 0 : restoreEnd + MEANING_RESTORE_OBSERVATION_MILLIS);
            if (((Number)clock.invoke(null)).longValue() >= observedEnd) break;
            if (caption != null) caption.checkCancelled();
            if (System.currentTimeMillis()>stop) throw new IllegalStateException("Greta audio clock stopped progressing");
            if (failure != null) throw new IllegalStateException("Playback thread failed", failure);
            assertAudioCounts(scheduled);
            SeatedScene.observeMeaningGesture();
            recordVideoFrame(clock);
            if ("Synthetic authored dialogue".equals(activeProvenance)) capture(String.format("%02d-%s-%03d", ordinal, actor, frame++));
            else if ((ordinal <= 3 || ordinal == total || ordinal % 25 == 0) && frame++ == 0) capture(String.format("%03d-%s", ordinal, actor));
            if (scenarioTurn != null && frame == 12) capture(String.format("gaze-%03d-%s", ordinal, actor));
            if (meaningTurn && meaningCapture < 3
                    && ((Number)clock.invoke(null)).longValue() >= start + duration * (25 + meaningCapture * 30) / 100) {
                capture(String.format("meaning-%03d-%s-%d", ordinal, actor, meaningCapture++));
            }
            if (scenarioTurn != null && duration >= 3500 && !capturedSpeakerShift
                    && ((Number)clock.invoke(null)).longValue() >= start + duration / 2 + 1300) {
                capture(String.format("speaker-shift-%03d-%s", ordinal, actor));
                capturedSpeakerShift = true;
            }
            if (nextSpeaker != null && !nextSpeaker.equals(actor) && !capturedHandoff
                    && ((Number)clock.invoke(null)).longValue() >= end + 160) {
                capture(String.format("handoff-%03d-%s-to-%s", ordinal, actor, nextSpeaker));
                capturedHandoff = true;
            }
            sampleFaces(ordinal,actor); Thread.sleep(video == null ? 100 : 10);
        }
        assertAudioCounts(scheduled);
        expected.put(actor, scheduled.get(actor));
        SeatedScene.verifyPose();
        if (meaningTurn) {
            capture(String.format("meaning-restored-%03d-%s", ordinal, actor));
            SeatedScene.finishMeaningTurn(actor, scenarioTurn.eventId);
        }
        log("schedule_elapsed sequence="+ordinal+" buffer_position="+call(a,"getPlayingBufferPos")+" physical_playback=unverified");
    }

    /** Alternate valid listener targets across successive speaking turns. */
    private static String gazePeer(String speaker, int ordinal) {
        List<String> peers = new ArrayList<>();
        for (String actor : ACTORS) if (!actor.equals(speaker)) peers.add(actor);
        return peers.get((ordinal - 1) % peers.size());
    }
    private static void hideAutomaticReaderFrames() throws Exception {
        for (String actor : ACTORS) {
            Object reader = objects.get(readerFor(actor));
            if (reader instanceof Frame) {
                final Frame frame = (Frame)reader;
                SwingUtilities.invokeAndWait(() -> frame.setVisible(false));
                log("reader_frame hidden=" + readerFor(actor));
            } else {
                log("reader_frame unavailable=" + readerFor(actor));
            }
        }
    }
    public static void main(String[] args) {
        int status = 1;
        try { run(args); status = 0; }
        catch (CancelledException cancelled) { log("CANCELLED " + cancelled.getMessage()); }
        catch (Throwable e) { log("FAILED " + e); e.printStackTrace(); }
        finally {
            try {
                if (frameWorker != null) frameWorker.close();
            } catch (Throwable e) {
                log("FAILED recording_frame_cleanup " + e);
                status = 1;
            }
            try {
                MeaningMinerBridge.close();
                GazeModiffAdapter.close();
                ListenerGaze.close();
                SeatedScene.close();
                SeatedScene.checkHealthy();
                ListenerGaze.checkHealthy();
                GazeModiffAdapter.checkHealthy();
                MeaningMinerBridge.checkHealthy();
            } catch (Throwable e) {
                log("FAILED seated_cleanup " + e);
                status = 1;
            }
            try {
                long videoEnd = video == null ? 0 : videoWindowEnd >= 0
                        ? videoWindowEnd : ((Number)videoClock.invoke(null)).longValue();
                // A stuck daemon must not race the manifest finalizer.
                ReplayVideo finishedVideo = frameWorker == null || frameWorker.stopped() ? video : null;
                ReplayVideo.finishTogether(subtitles, finishedVideo, status == 0, videoEnd);
                if (subtitles != null) {
                    log("subtitles_export srt=" + subtitles.getSrtFile().getName()
                            + " json=" + subtitles.getJsonFile().getName()
                            + " cues=" + subtitles.size()
                            + " status=" + (status == 0 ? "completed" : "partial")
                            + " timing=GretaTimer_audio_schedule physical_audio_completion=false");
                }
            } catch (Throwable e) {
                log("FAILED subtitle_cleanup " + e);
                status = 1;
            }
            if (status == 0 && completionSummary != null) log(completionSummary);
            System.exit(status);
        }
    }
    private static void run(String[] args) throws Exception {
        if (args.length == 2 && "--validate".equals(args[0])) {
            Scenario scenario = readScenario(new File(args[1]));
            StringBuilder order = new StringBuilder();
            for (Turn turn : scenario.turns) {
                if (order.length() > 0) order.append(',');
                order.append(turn.actor);
            }
            log("VALID mode=" + ("synthetic-authored".equals(scenario.provenance) ? "synthetic_group_mi" : "recorded_replay") + " provenance=" + scenario.provenance + " session_id=" + scenario.sessionId + " count=" + scenario.turns.size() + " order=" + order);
            return;
        }
        if (args.length != 2 && args.length != 5 && args.length != 6) throw new IllegalArgumentException("Usage: SmokeProbe config.xml output-directory [start-delay turn-gap end-hold [scenario.xml]] or --validate scenario.xml");
        int startDelay = args.length == 5 ? Integer.parseInt(args[2]) : 0;
        int turnGap = args.length == 5 ? Integer.parseInt(args[3]) : 1;
        int endHold = args.length == 5 ? Integer.parseInt(args[4]) : 0;
        if (args.length == 6) {
            startDelay = Integer.parseInt(args[2]);
            turnGap = Integer.parseInt(args[3]);
            endHold = Integer.parseInt(args[4]);
        }
        if (startDelay<0 || startDelay>15 || turnGap<1 || turnGap>5 || endHold<0 || endHold>15) throw new IllegalArgumentException("Observation delays out of bounds");
        Scenario scenario = args.length == 6 ? readScenario(new File(args[5])) : null;
        if (Boolean.getBoolean("gmit.meaningminer.enabled")
                && (scenario == null || !Boolean.parseBoolean(System.getProperty("gmit.pose.arms", "true")))) {
            throw new IllegalArgumentException("MeaningMiner requires a seated scenario with tabletop arms enabled");
        }
        if (scenario != null) activeProvenance = "synthetic-authored".equals(scenario.provenance) ? "Synthetic authored dialogue" : "Recorded offline replay — " + scenario.provenance + (scenario.condition == null ? "" : " / " + scenario.condition);
        output = new File(args[1]);
        if (!output.isDirectory()) throw new IllegalArgumentException("Output directory must exist");
        Thread.setDefaultUncaughtExceptionHandler((t,e) -> { failure = e; log("thread_failed " + t.getName() + " " + e); });
        Class<?> entry = Class.forName("greta.application.modular.Modular");
        log("entry class=" + entry.getName() + " from=" + entry.getProtectionDomain().getCodeSource().getLocation());
        entry.getMethod("main", String[].class).invoke(null, (Object)new String[]{args[0]});
        long deadline = System.currentTimeMillis() + 60000;
        Object graph = null;
        while (graph == null && System.currentTimeMillis() < deadline) {
            if (failure != null) throw new IllegalStateException("Startup failed", failure);
            for (Frame f : Frame.getFrames()) if (f.getClass().getName().equals("greta.application.modular.ModularWindow")) graph = call(f, "getGraph");
            Thread.sleep(200);
        }
        if (graph == null) throw new IllegalStateException("Modular window startup timeout");
        // Wait for the event queue to finish graph creation before inspecting it.
        SwingUtilities.invokeAndWait(() -> {});
        if (failure != null) throw new IllegalStateException("Graph startup failed", failure);
        Method modules = graph.getClass().getDeclaredMethod("getModules"); modules.setAccessible(true);
        for (Object m : (List<?>) modules.invoke(graph)) {
            String id = (String)call(m,"getId"); Object value = call(m,"getObject"); objects.put(id,value);
            log("loaded id=" + id + " class=" + value.getClass().getName() + " from=" + value.getClass().getProtectionDomain().getCodeSource().getLocation());
        }
        Set<Object> managers = Collections.newSetFromMap(new IdentityHashMap<>());
        for (String actor : ACTORS) {
            Object manager = objects.get("gmit-" + actor + "-manager");
            if (manager == null || !managers.add(manager)) throw new IllegalStateException("Missing or shared character manager");
            boolean blinking = ((Boolean)call(objects.get("gmit-"+actor+"-face"),"isBlinking")).booleanValue();
            log("blinking actor=" + actor + " enabled=" + blinking);
            if (!blinking) throw new IllegalStateException("Blinking disabled for " + actor);
            observeAudio(actor);
        }
        hideAutomaticReaderFrames();
        String azurePython = System.getProperty("gmit.azure.python");
        String azureReplay = System.getProperty("gmit.azure.replayFrom");
        azureEventCache = System.getProperty("gmit.azure.cacheDir");
        if (azureEventCache != null) {
            if (scenario == null || Boolean.getBoolean("gmit.preview") || azurePython != null || azureReplay != null
                    || System.getProperty("gmit.azure.voiceReplayFrom") != null)
                throw new IllegalArgumentException("The Azure event cache is the only speech source of a spoken scenario");
            Map<String, String> cachedVoices = AzurePatientSpeech.parseVoices(System.getProperty("gmit.azure.voices"), true);
            if (cachedVoices.size() != 3) throw new IllegalArgumentException("The Azure event cache needs voices for all three actors");
            for (Map.Entry<String, String> voice : cachedVoices.entrySet()) {
                call(objects.get("gmit-" + voice.getKey() + "-manager"), "setTTS",
                        new Class<?>[]{greta.core.util.speech.TTS.class},
                        AzurePatientSpeech.cached(voice.getKey(), voice.getValue(), azureEventCache, output.toPath()));
                log("voice actor=" + voice.getKey() + " backend=azure voice=" + voice.getValue() + " source=event-cache");
            }
        }
        Map<String, String> azureVoices = azureEventCache != null ? new HashMap<String, String>()
                : AzurePatientSpeech.parseVoices(System.getProperty("gmit.azure.voices"));
        String voiceReplay = System.getProperty("gmit.azure.voiceReplayFrom");
        if ((azurePython != null || azureReplay != null || !azureVoices.isEmpty())
                && (scenario == null || Boolean.getBoolean("gmit.preview")))
            throw new IllegalArgumentException("Azure Speech requires a spoken GMIT scenario");
        if (azurePython != null && azureReplay != null && azureVoices.isEmpty())
            throw new IllegalArgumentException("Choose one Jenny speech source");
        if (voiceReplay != null && azureVoices.isEmpty())
            throw new IllegalArgumentException("Azure voice replay requires facilitator/patient-a voices");
        // Pilot voices for the facilitator and patient A. Patient B keeps its
        // own Jenny source below; a recorded Jenny cache takes precedence.
        for (Map.Entry<String, String> voice : azureVoices.entrySet()) {
            String python = voiceReplay == null ? azurePython : null;
            call(objects.get("gmit-" + voice.getKey() + "-manager"), "setTTS",
                    new Class<?>[]{greta.core.util.speech.TTS.class},
                    new AzurePatientSpeech(voice.getKey(), voice.getValue(), python, voiceReplay, output.toPath()));
            if (python != null) AZURE_SYNTHESIS.add(voice.getKey());
            log("voice actor=" + voice.getKey() + " backend=azure voice=" + voice.getValue()
                    + " source=" + (python != null ? "synthesis" : "replay"));
        }
        if (azureEventCache != null) {
            // All three voices are already assigned to the event cache above.
        } else if (azurePython != null || azureReplay != null) {
            String python = azureReplay == null ? azurePython : null;
            call(objects.get("gmit-patient-b-manager"), "setTTS",
                    new Class<?>[]{greta.core.util.speech.TTS.class},
                    new AzurePatientSpeech("patient-b", AzurePatientSpeech.JENNY, python, azureReplay, output.toPath()));
            if (python != null) AZURE_SYNTHESIS.add("patient-b");
            log("voice actor=patient-b backend=azure voice=en-US-JennyNeural");
        } else {
            call(objects.get("gmit-patient-b-cereproc"), "setRateAndPitch",
                    new Class<?>[]{double.class, double.class}, 0.0, -17.0);
        }
        boolean videoEnabled = Boolean.getBoolean("gmit.video.enabled");
        boolean subtitlesHidden = Boolean.getBoolean("gmit.subtitles.hidden");
        Caption caption = scenario == null || videoEnabled || subtitlesHidden ? null : new Caption(scenario.title);
        if (scenario != null) { SeatedScene.install(objects); ListenerGaze.install(objects); FacilitatorWarmth.install(objects); }
        if (scenario != null && ListenerGaze.v2()) {
            // D-017: the facilitator condition comes from the session ID (C1-C3 task + social, C4-C6 task only).
            java.util.regex.Matcher condition = java.util.regex.Pattern.compile("(?i)-C([1-6])-").matcher(scenario.sessionId);
            if (!condition.find()) throw new IllegalArgumentException("v2 needs a C1-C6 session ID for the facilitator condition: " + scenario.sessionId);
            ListenerGaze.setTaskSocialFacilitator(Integer.parseInt(condition.group(1)) <= 3);
        }
        if (System.getProperty("gmit.modiff.dir") != null) {
            if (scenario == null) throw new IllegalArgumentException("MODIFF requires the seated scenario");
            GazeModiffAdapter.install(objects, output);
        }
        if (Boolean.getBoolean("gmit.meaningminer.enabled")) {
            Thread.sleep(2000);
            SeatedScene.verifyPose();
            SeatedScene.prepareHandSafety(output);
            if (Boolean.getBoolean("gmit.meaningminer.geometryOnly")) {
                log("COMPLETE mode=hand_geometry_capture speech=false");
                return;
            }
            title("Preparing MeaningMiner gestures for all three speakers");
            MeaningMinerBridge.install(objects, output);
            for (Turn turn : scenario.turns) {
                if (caption != null) caption.checkCancelled();
                MeaningMinerBridge.prepare(turn.actor, turn.eventId, turn.text);
                meaningPlans.add(turn.eventId);
            }
            log("meaningminer_prepared turns=" + meaningPlans.size() + " actors=3"
                    + " dialogue_changed=false speech_generated=false");
        }
        Thread.sleep(2000);
        SeatedScene.verifyPose();
        capture("00-scene");
        if (scenario != null && Boolean.getBoolean("gmit.preview")) {
            title("Seated group MI preview — no speech");
            Thread.sleep(3000);
            capture("01-seated-preview");
            if (Boolean.getBoolean("gmit.meaningminer.enabled")) log("meaningminer_preview semantic_analysis_only=true use_muted_playback_for_realized_gestures=true");
            for (String actor : ACTORS) {
                ListenerGaze.focus(actor);
                Thread.sleep(1800);
                SeatedScene.verifyPose();
                ListenerGaze.verify();
                capture("02-gaze-" + actor);
            }
            SeatedScene.checkHealthy();
            GazeModiffAdapter.verify();
            log("COMPLETE mode=seated_preview speech=false");
            return;
        }
        for (int seconds=startDelay; seconds>0; seconds--) {
            if (caption != null) caption.checkCancelled();
            String runLabel = scenario == null ? "Synthetic F-A-B-F" : activeProvenance;
            title(runLabel + " starts in " + seconds + " seconds"); Thread.sleep(1000);
        }
        if (scenario != null) subtitles = new ReplaySubtitles(output);
        String sourceWindow = System.getenv("GRETA_GMIT_VIDEO_SOURCE_WINDOW");
        if (sourceWindow != null && !sourceWindow.isEmpty()) {
            if (scenario == null || !videoEnabled || !Boolean.getBoolean("gmit.audio.muted")
                    || Boolean.getBoolean("gmit.video.burnSubtitles"))
                throw new IllegalArgumentException("A video source window requires muted, uncaptioned scenario recording");
            int[] range = resolveVideoWindow(scenario.turns, sourceWindow);
            firstVideoTurn = range[0];
            lastVideoTurn = range[1];
            partialWarmup = Integer.getInteger("gmit.replay.warmup", -1);
            if (partialWarmup > 5) throw new IllegalArgumentException("At most five warm-up turns");
            if (partialWarmup >= 0 && (azureEventCache == null || !ListenerGaze.v2()))
                throw new IllegalArgumentException("A window-only replay requires the Azure event cache and the v2 nonverbal profile");
            insideVideoWindow = firstVideoTurn == 1;
            log("video_source_window range=" + sourceWindow + " first_sequence=" + firstVideoTurn
                    + " last_sequence=" + lastVideoTurn);
        }
        if (scenario != null && videoEnabled) {
            video = new ReplayVideo(output);
            videoClock = entry.getClassLoader().loadClass("greta.core.util.time.Timer").getMethod("getTimeMillis");
            if ("1".equals(System.getenv("GRETA_GMIT_VIDEO_ASYNC_CAPTURE"))) {
                if (!Boolean.getBoolean("gmit.video.fullHD") || !Boolean.getBoolean("gmit.audio.muted")
                        || Boolean.getBoolean("gmit.video.burnSubtitles"))
                    throw new IllegalArgumentException("Asynchronous capture requires muted, uncaptioned Full HD recording");
                frameWorker = new RecordingFrameWorker();
                log("recording_frames async=true pending_limit=1");
            }
            recordVideoFrame(videoClock);
            if (frameWorker != null) frameWorker.awaitFrame();
        }
        Map<String,Integer> expected = new HashMap<>(); for (String actor : ACTORS) expected.put(actor, 0);
        String scenarioOrder = null;
        try {
            if (scenario == null) {
                String[] turns = {"facilitator-open","patient-a","patient-b","facilitator-close"};
                for (int i = 0; i < turns.length; i++) {
                    String turn = turns[i];
                    String actor = turn.startsWith("facilitator") ? "facilitator" : turn;
                    String next = i + 1 < turns.length ? turns[i + 1] : null;
                    if (next != null && next.startsWith("facilitator")) next = "facilitator";
                    playTurn(i + 1, turns.length, actor, "gmit-" + turn + "-reader", new File("./Examples/GMIT/" + turn + ".xml"), expected, turnGap, null, null, next);
                }
                if (failure != null) throw new IllegalStateException("Runtime thread failed",failure);
                assertAudioCounts(expected);
                recordVideoFrame();
                title("Synthetic F-A-B-F finished");
            } else {
                StringBuilder order = new StringBuilder();
                int playFrom = 1, playTo = scenario.turns.size();
                if (partialWarmup >= 0) {
                    // Window-only replay: warm-up turns before the video window, then the window itself.
                    playFrom = Math.max(1, firstVideoTurn - partialWarmup);
                    playTo = lastVideoTurn;
                    ListenerGaze.seedNodCounts(simulatedNodCounts(scenario, playFrom));
                    log("partial_replay first_sequence=" + playFrom + " last_sequence=" + playTo
                            + " warmup=" + (firstVideoTurn - playFrom) + " window_first=" + firstVideoTurn);
                }
                for (int i = playFrom - 1; i < playTo; i++) {
                    Turn turn = scenario.turns.get(i);
                    if (order.length() > 0) order.append(',');
                    order.append(turn.actor);
                    String next = i + 1 < scenario.turns.size() ? scenario.turns.get(i + 1).actor : null;
                    upcomingTurn = i + 1 < scenario.turns.size() ? scenario.turns.get(i + 1) : null;
                    precedingActor = i > 0 ? scenario.turns.get(i - 1).actor : null;
                    playTurn(i + 1, scenario.turns.size(), turn.actor, readerFor(turn.actor), writeBml(turn), expected, turnGap, caption, turn, next);
                }
                if (partialWarmup >= 0 && video != null && insideVideoWindow) {
                    // A full replay closes the window when the next turn starts; close it at the same point.
                    if (frameWorker != null) frameWorker.awaitFrame();
                    videoWindowEnd = ((Number)objects.get("gmit-player").getClass().getClassLoader()
                            .loadClass("greta.core.util.time.Timer").getMethod("getTimeMillis").invoke(null)).longValue();
                    insideVideoWindow = false;
                }
                playedFrom = playFrom; playedTo = playTo;
                scenarioOrder = order.toString();
                if (failure != null) throw new IllegalStateException("Runtime thread failed",failure);
                assertAudioCounts(expected);
                title(activeProvenance + " finished");
            }
            long holdUntil = System.currentTimeMillis() + endHold * 1000L;
            do {
                if (caption != null) caption.checkCancelled();
                if (failure != null) throw new IllegalStateException("Runtime thread failed", failure);
                SeatedScene.checkHealthy();
                GazeModiffAdapter.checkHealthy();
                assertAudioCounts(expected);
                recordVideoFrame();
                long remaining = holdUntil - System.currentTimeMillis();
                if (remaining > 0) Thread.sleep(Math.min(100L, remaining));
            } while (System.currentTimeMillis() < holdUntil);
            GazeModiffAdapter.verify();
            FacilitatorWarmth.verify();
            log("diagnostic_capture_summary count=" + diagnosticCaptureCount + " max_ms=" + diagnosticCaptureMaxMillis);
            if (scenario == null) completionSummary = "COMPLETE synthetic_sequence=F,A,B,F physical_audio_and_lips_require_observation";
            else if (partialWarmup >= 0) completionSummary = "COMPLETE mode=recorded_replay_partial provenance=" + scenario.provenance + " session_id=" + scenario.sessionId + " count=" + (playedTo - playedFrom + 1) + " first_sequence=" + playedFrom + " last_sequence=" + playedTo + " total=" + scenario.turns.size() + " order=" + scenarioOrder + " physical_audio_and_lips_require_observation";
            else completionSummary = "COMPLETE mode=" + ("synthetic-authored".equals(scenario.provenance) ? "synthetic_group_mi" : "recorded_replay") + " provenance=" + scenario.provenance + " session_id=" + scenario.sessionId + " count=" + scenario.turns.size() + " order=" + scenarioOrder + " physical_audio_and_lips_require_observation";
        } finally {
            if (caption != null) caption.close();
        }
    }

    /**
     * D-016 addendum: patient names spoken by the facilitator, timed by the Azure word bookmark that
     * precedes each name in the cached SSML. Empty outside v2 event-cache playback or for other speakers.
     */
    static List<ListenerGaze.Mention> nameMentions(Turn turn) throws Exception {
        List<ListenerGaze.Mention> mentions = new ArrayList<>();
        if (turn == null || azureEventCache == null || !ListenerGaze.v2() || !"facilitator".equals(turn.actor)) return mentions;
        Map<String, String> names = new HashMap<>();
        for (String entry : System.getProperty("gmit.gaze.names", "patient-a=Eddy,patient-b=Laura").split(",")) {
            String[] pair = entry.split("=");
            names.put(pair[1].trim(), pair[0].trim());
        }
        File dir = new File(azureEventCache, turn.eventId);
        String ssml = new String(java.nio.file.Files.readAllBytes(new File(dir, "input.ssml").toPath()), java.nio.charset.StandardCharsets.UTF_8);
        String timing = new String(java.nio.file.Files.readAllBytes(new File(dir, "timing.xml").toPath()), java.nio.charset.StandardCharsets.UTF_8);
        java.util.regex.Matcher m = java.util.regex.Pattern.compile("<bookmark mark=\"(tm\\d+)\"/>\\s*([A-Z][a-z]+)(?![A-Za-z])").matcher(ssml);
        while (m.find()) {
            String target = names.get(m.group(2));
            if (target == null) continue;
            java.util.regex.Matcher t = java.util.regex.Pattern.compile("<bookmark id=\"" + m.group(1) + "\" ticks=\"(\\d+)\"").matcher(timing);
            if (!t.find()) throw new IllegalStateException("No Azure bookmark time for the name " + m.group(2) + " in " + turn.eventId);
            mentions.add(new ListenerGaze.Mention(Long.parseLong(t.group(1)) / 10000L, target, m.group(2)));
        }
        return mentions;
    }

    /** Nod-opportunity counts a full replay has accumulated before {@code firstPlayed}, from cached durations. */
    static Map<String, Integer> simulatedNodCounts(Scenario scenario, int firstPlayed) throws Exception {
        List<String[]> skipped = new ArrayList<>();
        long base = Long.getLong("gmit.gaze.seed", 711L).longValue();
        for (int i = 0; i < firstPlayed - 1; i++) {
            Turn turn = scenario.turns.get(i);
            String next = i + 1 < scenario.turns.size() ? scenario.turns.get(i + 1).actor : null;
            File wav = new File(azureEventCache, turn.eventId + File.separator + "speech.wav");
            long frames;
            try (javax.sound.sampled.AudioInputStream input = javax.sound.sampled.AudioSystem.getAudioInputStream(wav)) {
                frames = input.getFrameLength();
            }
            String peer = ListenerGaze.answerPeer(gazePeer(turn.actor, i + 1), turn.actor,
                    i > 0 ? scenario.turns.get(i - 1).actor : null, turn.addressee, ListenerGaze.individualists());
            skipped.add(new String[]{turn.actor, peer, next, Long.toString(frames * 1000L / 48000L),
                    Long.toString(base ^ turn.eventId.hashCode()), turn.addressee, ListenerGaze.encodeMentions(nameMentions(turn))});
        }
        return ListenerGaze.simulateNodCounts(skipped, ListenerGaze.individualists());
    }

    static int[] resolveVideoWindow(List<Turn> turns, String window) {
        if (!window.matches("[1-9][0-9]*:[1-9][0-9]*"))
            throw new IllegalArgumentException("Expected a source window as first:last");
        String[] parts = window.split(":");
        int first = Integer.parseInt(parts[0]), last = Integer.parseInt(parts[1]);
        int from = 0, to = 0, previous = 0;
        for (Turn turn : turns) {
            int source = Integer.parseInt(turn.sourceTurn);
            if (source < previous) throw new IllegalArgumentException("Replay source turns are not ordered");
            previous = source;
            if (source == first && from == 0) from = turn.sequence;
            if (source == last) to = turn.sequence;
        }
        if (from == 0 || from > to) throw new IllegalArgumentException("Both source window boundaries must be spoken");
        return new int[]{from, to};
    }
}
