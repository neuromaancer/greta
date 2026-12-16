import java.nio.charset.StandardCharsets;

/** Headless checks for the opt-in facilitator warmth: SSML styling, social end time and fade envelope. */
public final class FacilitatorWarmthTest {
    static final String DOC = "<speak><voice name=\"en-US-AvaNeural\"> <bookmark mark=\"tm0\"/>Laura<bookmark mark=\"tm1\"/>,<bookmark mark=\"tm2\"/> you<bookmark mark=\"tm3\"/>&apos;d miss it<bookmark mark=\"tm4\"/>.<bookmark mark=\"tm5\"/> What now?<bookmark mark=\"end\"/></voice></speak>";
    public static void main(String[] args) {
        require(FacilitatorWarmth.style("e1", DOC).equals(DOC) && !FacilitatorWarmth.enabled(), "off by default");
        FacilitatorWarmth.parse("# note\nface\twarm concern\t1=0.5,4=0.25,12=0.15\nturn\te1\twarm concern\tLaura, you'd miss it.\n");
        String styled = FacilitatorWarmth.style("e1", DOC);
        require(styled.contains("Neural\"><prosody rate=\"-10%\"> <bookmark mark=\"tm0\"/>Laura"), "slower from the first word");
        require(styled.contains("tm4\"/>.</prosody><break time=\"400ms\"/><bookmark mark=\"tm5\"/> What"), "pause before the task");
        require(styled.replaceAll("</?prosody[^>]*>|<break[^>]*>", "").equals(DOC), "words and bookmarks are kept");
        require(FacilitatorWarmth.style("other", DOC).equals(DOC), "unlisted turns are unchanged");
        require(FacilitatorWarmth.socialEndMillis(styled, "<viseme id=\"0\" ticks=\"500000\" /><viseme id=\"0\" ticks=\"22000000\" /><viseme id=\"0\" ticks=\"30000000\" /><bookmark id=\"tm5\" ticks=\"30000000\" />") == 2200, "social end");
        try { FacilitatorWarmth.style("e1", DOC.replace("miss", "want")); throw new AssertionError("different text accepted"); }
        catch (IllegalArgumentException expected) { }
        FacilitatorWarmth.Segment s = new FacilitatorWarmth.Segment("e1", "warm concern", 100, 10);
        require(s.weight(100) == 0 && s.weight(110) == 1 && s.weight(5000) == 1, "holds until the social end is known");
        s.holdEnd = 200;
        require(s.weight(200) == 1 && s.weight(215) == 0 && s.covers(225) && !s.covers(226), "fades out and releases");
        System.out.println("FacilitatorWarmthTest passed");
    }
    private static void require(boolean ok, String message) { if (!ok) throw new AssertionError(message); }
}
