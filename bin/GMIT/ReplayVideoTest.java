import java.awt.image.BufferedImage;
import java.io.File;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import javax.imageio.ImageIO;

/** Headless recording checks for caption-free and captioned pixels. */
public final class ReplayVideoTest {
    private static void require(boolean condition, String message) {
        if (!condition) throw new AssertionError(message);
    }

    public static void main(String[] args) throws Exception {
        if (args.length == 1 && args[0].equals("sample-interval")) {
            ReplayVideo recorder = new ReplayVideo(Files.createTempDirectory("replay-video-interval-").toFile());
            recorder.frame(2, 2, new byte[12], 100, "");
            require(!recorder.isDue(179) && recorder.isDue(180), "configured capture samples are 80 ms apart");
            System.out.println("ReplayVideoTest PASS 80 ms sample interval");
            return;
        }
        java.util.List<SmokeProbe.Turn> turns = java.util.Arrays.asList(
                new SmokeProbe.Turn(1, "one", "facilitator", "", "", "Opening", "one", "1", 1, 1),
                new SmokeProbe.Turn(2, "two-1", "patient-b", "", "", "Part one", "two", "24", 1, 2),
                new SmokeProbe.Turn(3, "two-2", "patient-b", "", "", "Part two", "two", "24", 2, 2),
                new SmokeProbe.Turn(4, "four", "patient-a", "", "", "Closing", "four", "33", 1, 1));
        require(java.util.Arrays.equals(SmokeProbe.resolveVideoWindow(turns, "24:33"), new int[]{2, 4}),
                "source window keeps all chunks and original playback positions");
        try {
            SmokeProbe.resolveVideoWindow(turns, "25:33");
            throw new AssertionError("absent source boundaries must fail");
        } catch (IllegalArgumentException expected) { }
        System.clearProperty("gmit.video.burnSubtitles");
        System.clearProperty("gmit.video.fullHD");
        java.util.concurrent.CountDownLatch started = new java.util.concurrent.CountDownLatch(1);
        java.util.concurrent.CountDownLatch release = new java.util.concurrent.CountDownLatch(1);
        java.util.List<String> outputOrder = new java.util.ArrayList<>();
        try (SmokeProbe.RecordingFrameWorker worker = new SmokeProbe.RecordingFrameWorker()) {
            worker.request(() -> {
                started.countDown();
                require(release.await(5, java.util.concurrent.TimeUnit.SECONDS), "test must release the pending frame");
                outputOrder.add("first frame");
            });
            try {
                require(started.await(5, java.util.concurrent.TimeUnit.SECONDS), "frame capture must start independently");
                worker.request(() -> outputOrder.add("backlogged frame"));
                worker.audio(() -> outputOrder.add("audio"));
            } finally { release.countDown(); }
            worker.awaitFrame();
            worker.request(() -> outputOrder.add("second frame"));
        }
        require(outputOrder.equals(java.util.Arrays.asList("first frame", "audio", "second frame")),
                "pending capture must not backlog or drop the scheduled audio");
        IllegalStateException failure = new IllegalStateException("injected capture failure");
        boolean failedAsExpected = false;
        try (SmokeProbe.RecordingFrameWorker worker = new SmokeProbe.RecordingFrameWorker()) {
            worker.request(() -> { throw failure; });
        } catch (IllegalStateException expected) {
            require(expected.getCause() == failure, "encoder must see the worker failure");
            failedAsExpected = true;
        }
        require(failedAsExpected, "worker failure must prevent successful completion");
        File directory = Files.createTempDirectory("replay-video-test-").toFile();
        ReplayVideo recording = new ReplayVideo(directory);
        int width = 640, height = 240;
        byte[] rgb = new byte[width * height * 3];
        for (int i = 0; i < rgb.length; i += 3) {
            rgb[i] = 22;
            rgb[i + 1] = 70;
            rgb[i + 2] = 120;
        }
        recording.frame(width, height, rgb, 44, "Facilitator: These words are burned into the image.");
        require(!recording.isDue(83), "native readback must be skipped before the next 40 ms frame");
        require(recording.isDue(84), "the next frame becomes due on the Greta clock");
        recording.frame(width, height, rgb, 60, "must not create a second frame");
        require(!new File(directory, "video-frames/frame-000002.png").exists(), "cadence limit was ignored");

        BufferedImage image = ImageIO.read(new File(directory, "video-frames/frame-000001.png"));
        require((image.getRGB(0, 0) & 0xffffff) == 0x164678, "subtitle burn changed unrelated scene pixels");
        int changedPixels = 0;
        for (int y = 0; y < height; y++) for (int x = 0; x < width; x++) {
            int pixel = image.getRGB(x, y);
            if ((pixel & 0xffffff) != 0x164678) changedPixels++;
        }
        require(changedPixels == 0, "default recording must not draw caption pixels");

        boolean rejectedBackwards = false;
        try { recording.frame(width, height, rgb, 43, "bad time"); }
        catch (IllegalArgumentException expected) { rejectedBackwards = true; }
        require(rejectedBackwards, "backwards capture timestamps must be rejected");
        recording.audio("event\n\"one", "facilitator", "facilitator-1.wav", 50, 90);
        recording.finish(true, 91);
        String json = new String(Files.readAllBytes(new File(directory, "video-frames.json").toPath()),
                StandardCharsets.UTF_8);
        require(json.contains("\"schema_version\":1") && json.contains("\"status\":\"completed\""),
                "completed manifest has wrong schema or status");
        require(json.contains("\"greta_timer_millis\":44") && json.contains("\"capture_end_greta_timer_millis\":91"),
                "real capture endpoint must follow the last frame");
        require(json.contains("event\\n\\\"one"), "event metadata must remain valid escaped JSON");
        require(json.contains("\"subtitles_burned_in\":false"),
                "caption-free capture must report its pixel mode");

        boolean rejectedOverwrite = false;
        try { new ReplayVideo(directory); }
        catch (IllegalStateException expected) { rejectedOverwrite = true; }
        require(rejectedOverwrite, "a second recording must not overwrite an existing manifest");
        boolean rejectedClosed = false;
        try { recording.frame(width, height, rgb, 100, "closed"); }
        catch (IllegalStateException expected) { rejectedClosed = true; }
        require(rejectedClosed, "closed recording accepted new frames");

        File failedDirectory = Files.createTempDirectory("replay-video-finalizer-").toFile();
        ReplaySubtitles failedSubtitles = new ReplaySubtitles(failedDirectory);
        ReplayVideo failedVideo = new ReplayVideo(failedDirectory);
        failedSubtitles.schedule(1, "one", "patient-a", "A speaks.", null, null, 1, 1, 50, 90);
        failedVideo.frame(width, height, rgb, 44, "A: A speaks.");
        failedVideo.audio("one", "patient-a", "patient-a-1.wav", 50, 90);
        boolean finalizationFailed = false;
        try { ReplayVideo.finishTogether(failedSubtitles, failedVideo, true, 44); }
        catch (IllegalArgumentException expected) { finalizationFailed = true; }
        require(finalizationFailed, "the injected second-finalizer failure was not exercised");
        String failedSubtitleJson = new String(Files.readAllBytes(new File(failedDirectory, "subtitles.json").toPath()), StandardCharsets.UTF_8);
        String failedVideoJson = new String(Files.readAllBytes(new File(failedDirectory, "video-frames.json").toPath()), StandardCharsets.UTF_8);
        require(failedSubtitleJson.contains("\"status\": \"partial\"")
                        && failedVideoJson.contains("\"status\":\"partial\""),
                "a later finalizer failure must downgrade both artifacts");
        File hdDirectory = Files.createTempDirectory("replay-video-hd-clean-").toFile();
        System.setProperty("gmit.video.fullHD", "true");
        ReplayVideo hdClean = new ReplayVideo(hdDirectory);
        require(hdClean.diagnosticFrameReference() == null, "there is no source frame before capture");
        hdClean.frame(width, height, rgb, 44, "A: This must not be visible.");
        File producedFrame = new File(hdDirectory, "video-frames/frame-000001.ppm");
        require("file=video-frames/frame-000001.ppm video_greta_timer_millis=44".equals(hdClean.diagnosticFrameReference()),
                "diagnostic references the captured frame and its actual timestamp");
        byte[] fullFrame = Files.readAllBytes(producedFrame.toPath());
        byte[] header = ("P6\n" + width + " " + height + "\n255\n").getBytes(StandardCharsets.US_ASCII);
        require(fullFrame.length == header.length + width * height * 3, "complete RGB frame");
        int start = header.length;
        require(fullFrame[start] == 22 && fullFrame[start + 1] == 70 && fullFrame[start + 2] == 120,
                "HD preserves the three source color channels");
        for (int i = start; i < fullFrame.length; i += 3) {
            require(fullFrame[i] == 22 && fullFrame[i + 1] == 70 && fullFrame[i + 2] == 120,
                    "default Full HD recording must not draw caption pixels");
        }

        System.setProperty("gmit.video.burnSubtitles", "true");
        File captionDirectory = Files.createTempDirectory("replay-video-captioned-").toFile();
        ReplayVideo captioned = new ReplayVideo(captionDirectory);
        captioned.frame(width, height, rgb, 44, "Facilitator: These words are burned into the image.");
        require(captioned.diagnosticFrameReference() == null,
                "captioned frames cannot serve as clean diagnostics");
        byte[] captionedFrame = Files.readAllBytes(new File(captionDirectory, "video-frames/frame-000001.ppm").toPath());
        int brightPixels = 0;
        for (int index = start + width * (height / 2) * 3; index < captionedFrame.length; index += 3) {
            if ((captionedFrame[index] & 255) > 220 && (captionedFrame[index + 1] & 255) > 220
                    && (captionedFrame[index + 2] & 255) > 220)
                brightPixels++;
        }
        require(brightPixels > 20, "explicit caption mode must draw Full HD caption pixels");
        String captionedJson = new String(Files.readAllBytes(new File(captionDirectory, "video-frames.json").toPath()),
                StandardCharsets.UTF_8);
        require(captionedJson.contains("\"subtitles_burned_in\":true"),
                "captioned capture must report its pixel mode");
        System.clearProperty("gmit.video.burnSubtitles");
        System.clearProperty("gmit.video.fullHD");
        System.out.println("ReplayVideoTest PASS");
    }
}
