import greta.core.behaviorplanner.Planner;
import greta.core.behaviorrealizer.Realizer;
import greta.core.intentions.FMLTranslator;
import greta.core.intentions.Intention;
import greta.core.signals.BMLTranslator;
import greta.core.signals.HeadSignal;
import greta.core.signals.Signal;
import greta.core.signals.SignalPerformer;
import greta.core.signals.SpeechSignal;
import greta.core.util.CharacterManager;
import greta.core.util.IniManager;
import greta.core.util.Mode;
import greta.core.util.audio.Audio;
import greta.core.util.environment.Environment;
import greta.core.util.id.ID;
import greta.core.util.id.IDProvider;
import greta.core.util.speech.Phoneme;
import greta.core.util.speech.Speech;
import greta.core.util.speech.TTS;
import greta.core.util.time.TimeMarker;
import greta.core.util.time.Timer;
import greta.core.util.xml.XML;
import greta.core.util.xml.XMLTree;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Paths;
import java.util.ArrayList;
import java.util.List;
import javax.sound.sampled.AudioFormat;

/**
 * Records what Greta's own classes do for the ways in of the MODIFF_VQ configuration, with the clock, the environment
 * and the sessions of BodyProbe. Started by record.py, from bin/; the formats are in README.md.
 *
 *   WaysProbe session LIST OUT EVERY   as BodyProbe session, but each file is an FML document, played as the turn
 *                                      manager does (TurnManagementModel.load): Planner → Realizer → body
 *   WaysProbe documents LIST OUT       the speeches that the planner hands on for each file of LIST, played so, and the
 *                                      heads, but for those that it draws itself
 */
public class WaysProbe {

    /**
     * Everything between two markers takes a second, spaces no time; each sound is silence. The phonemes are those that
     * AzureTTS gives a speech without any (AzureTTS.java:410-418), an empty one included.
     */
    static class Voice implements TTS {
        Speech speech;
        double end;

        public void setSpeech(Speech speech) {
            this.speech = speech;
        }

        public void compute(boolean times, boolean audio, boolean phonemes) {
            end = 0;
            for (Object element : speech.getSpeechElements()) {
                if (element instanceof TimeMarker) {
                    ((TimeMarker) element).setValue(speech.getStart().getValue() + end);
                } else if (!(element instanceof String) || !((String) element).trim().isEmpty()) {
                    end += 1;
                }
            }
        }

        public List<Phoneme> getPhonemes() {
            List<Phoneme> pauses = new ArrayList<Phoneme>();
            for (int i = 0; i < 3; i++) {
                pauses.add(new Phoneme(Phoneme.PhonemeType.pause, 0.1f));
            }
            return pauses;
        }

        public Audio getAudio() {
            return new Audio(new AudioFormat(16000f, 16, 1, true, false), new byte[(int) (end * 32000)]);
        }

        public boolean isInterruptionReactionSupported() {
            return false;
        }
    }

    /** TurnManagementModel.load, but for the files it writes; with HALT, its triggerHaltInterruption. */
    static class Load implements BodyProbe.Way {
        Planner planner;

        public void play(String what, Realizer realizer, CharacterManager cm, ID id, Mode mode) throws Exception {
            if (planner == null) {
                planner = new Planner(cm);
                planner.addSignalPerformer(realizer);
            }
            List<Intention> intentions = FMLTranslator.FMLToIntentions(parse(read(what)), cm);
            Mode own = FMLTranslator.getDefaultFMLMode();
            own.setCompositionType(mode.getCompositionType());
            own.setReactionType(mode.getReactionType());
            if (mode.getCompositionType().name().equals("replace")) {
                own.setReactionDuration("SHORT");
                own.setSocialAttitude("neutral");
                planner.performIntentions(intentions, id, own);
            } else {
                planner.performIntentions(intentions, id, own, BMLTranslator.BMLToSignals(parse(copy(what)), cm));
            }
        }
    }

    static XMLTree parse(String text) throws Exception {
        greta.core.util.xml.XMLParser parser = XML.createParser();
        parser.setValidating(false);
        return parser.parseBuffer(text);
    }

    static String read(String file) throws Exception {
        return new String(Files.readAllBytes(Paths.get(file)), StandardCharsets.ISO_8859_1);
    }

    /** What TurnManagementModel.FMLToBML writes: the lines of the BML part. */
    static String copy(String file) throws Exception {
        StringBuilder kept = new StringBuilder();
        for (String line : read(file).split("\r?\n")) {
            boolean left = false;
            for (String word : new String[] {"fml", "<?xml", "<rest", "<certainty", "<emotion", "<performative",
                "<iconic", "<deictic", "<beat"}) {
                left |= line.contains(word);
            }
            if (!left) {
                kept.append(line).append('\n');
                if (line.contains("<speech")) {
                    kept.append("<description level=\"1\" type=\"gretabml\"><reference>tmp/from-fml-apml.pho"
                            + "</reference></description>\n");
                }
            }
        }
        return kept.toString();
    }

    static void documents(String list, String out, CharacterManager cm) throws Exception {
        Planner planner = new Planner(cm);
        final List<String> lines = new ArrayList<String>();
        final String[] current = new String[1];
        final List<Signal> bml = new ArrayList<Signal>();
        planner.addSignalPerformer(new SignalPerformer() {
            public void performSignals(List<Signal> signals, ID id, Mode mode) {
                for (Signal signal : signals) {
                    String line = current[0] + "\t" + signal.getModality() + "\t" + signal.getId();
                    if (signal instanceof HeadSignal && bml.contains(signal)) {
                        lines.add(line + "\t" + ((HeadSignal) signal).getLexeme() + "\t"
                                + time(signal.getStart()) + "\t" + time(signal.getEnd()));
                    } else if (signal instanceof SpeechSignal) {
                        lines.add(line);
                    }
                }
            }
        });
        for (String file : Files.readAllLines(Paths.get(list), StandardCharsets.UTF_8)) {
            current[0] = file;
            bml.clear();
            bml.addAll(BMLTranslator.BMLToSignals(parse(copy(file)), cm));
            planner.performIntentions(FMLTranslator.FMLToIntentions(parse(read(file)), cm),
                    IDProvider.createID("probe"), FMLTranslator.getDefaultFMLMode(), new ArrayList<Signal>(bml));
        }
        BodyProbe.write(out, lines);
    }

    /** A number, as long as it names no marker. */
    static double time(TimeMarker marker) {
        BodyProbe.check(marker.concretizeByReferences(), marker + ": no time of its own");
        return marker.getValue();
    }

    public static void main(String[] args) throws Exception {
        IniManager.getGlobals().setDefinition("./Configurations/Minimal/deterministic.ini");
        BodyProbe.Clock clock = new BodyProbe.Clock();
        Timer.setTimeController(clock);
        Environment environment = new Environment();
        CharacterManager cm = new CharacterManager(environment);
        BodyProbe.check(cm.getValueString("GESTUARY").endsWith("gestuary_camille.xml"), "the character is not Camille");
        cm.setTTS(new Voice());
        if (args[0].equals("documents")) {
            documents(args[1], args[2], cm);
        } else {
            BodyProbe.session(args[1], args[2], Integer.parseInt(args[3]), clock, environment, cm, new Load());
        }
        System.exit(0); // Greta's threads never stop
    }
}
