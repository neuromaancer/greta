# Contract: FML → intentions (`FMLTranslator`, speech parsing)

Status: reviewed (2026-12-20, by the maintainer; answers proposed by the session "Rust 性能提升评估" and confirmed
by the maintainer directly). Rust core, stage 1.
Source: `core/Intentions/src/greta/core/intentions/FMLTranslator.java` (jar `Intentions.jar`), called by the
Cancelable FML Receiver (`CancelableFMLReceiver.java:116`); speech parsing in
`core/Util/src/greta/core/util/speech/Speech.java` (`readFromXML`, `:528-749`).
Used by supported configs: all five. Pitch accents and `certainty` added on 2026-12-22 (step 8).
Facts below come from reading the code (verified lines are cited) and from the 16 test files; a code survey helped
locate them.

## Role

Turns the parsed FML document into the list of intentions given to the Behavior Planner. Parsing only: no time is
resolved, nothing is random, no file is read.

## Inputs

| From | Mechanism | Notes |
|---|---|---|
| Cancelable FML Receiver | `FMLToIntentions(XMLTree fml, CharacterManager cm)`, static, synchronized (`:71`) | XML parsed namespace-aware, not validated (`CancelableFMLReceiver.java:87`) |
| `bin/Greta.ini` | `DEFAULT_FML_MODE` (`blend`), `FML_END_TAG_AS_DURATION` (`false`), read once (`:54-56`, `:63`) | |

## Output: the intention list, in document order

The root's own name is never checked; its element children are visited in order (`:73`).

**`<bml>` child** (`:75-91`): each `<speech>` child (case ignored) gives, in this order: a `PseudoIntentionSpeech`
(read by `Speech.readFromXML`), one `PseudoIntentionBoundary` per boundary of that speech, one
`PseudoIntentionPitchAccent` per pitch accent. Other children of `<bml>` are ignored.

**`<fml>` child** (`:92-188`): each element child without `id` is skipped with a warning (`:94-97`). Otherwise:
`start`/`end` attributes become unresolved time references (`:100-122`); `importance` defaults to 0.5 (`:123-126`).
By element name:

| Element | Intention | Notes |
|---|---|---|
| `emotion` | `EmotionIntention(id, type, start, end, importance, regulation, intensity)` | `regulation` from `stringToRegulation` (missing → felt); `intensity` default 1 (`:131-138`) |
| `certainty` | `CertaintyIntention` | `intensity` default 1 (`:139-144`) |
| `world` | `WorldIntention` | ref/prop/target attributes (`:145-153`) |
| `laugh` | `LaughIntention(id, start, end)` | `intensity` if present, default 0.5 (`Laugh.java:56`); `importance` attribute not used: always 0.5 (`LaughIntention.java:55`) (`:154-159`) |
| `ideationalunit` | `IdeationalUnitIntention` | `main` attribute (`:160-164`) |
| any other (performative, deictic, beat, iconic, …) | `BasicIntention(name, id, type, start, end, importance)` | only if `type` is not the empty string **by reference** (`f_type != ""`, `:170`); else `null` is added (**unverified** whether the XML library returns the interned `""`; no test file lacks `type`) |
| `deictic` | the `BasicIntention` above is **replaced** by an identical one with `target` = the `target` attribute (`""` if absent): the condition `targ != null \|\| targ != ""` is always true (`:174-181`) | one intention added, not two |

A `character` attribute is set on `BasicIntention`s only (`:184-186`).

Element names are compared case-insensitively (`XMLTree.isNamed`, `DefaultXMLTree.java:89-94`; `speech` with
`equalsIgnoreCase`), except `deictic` (`equals`, `:174`): a `<Deictic>` is a plain `BasicIntention` named `Deictic`,
without target. Only the "any other" functions can become `null` without `type`: a deictic without `type` is replaced
by one with the empty type (`:174-181`), and an emotion takes the empty type.

`getName()` / `getType()` / importance of the pseudo-intentions: speech `speech`/`speech`/0.5
(`PseudoIntentionSpeech.java:39-50`), boundary `boundary`/its type (`LL`)/0.5 (`PseudoIntentionBoundary.java:38-49`),
laugh `laugh`/`laugh`/0.5, pitch accent `pitchaccent`/its type (`Hstar`)/its own importance
(`PseudoIntentionPitchAccent.java`).

**Speech** (`Speech.readFromXML`): attributes `id`, `language` (default `english`), `text`, `start`, `end`;
`voice` and `type` are not read. Children, in order:
- text: appended; joined with `" "` to a preceding text element; runs of whitespace collapsed to one space
  (`Speech.java:921-934`, regex `\s+`, `:77`);
- `<tm id>`: a time marker, inserted before the speech's `end` marker; optional `time` sets its value (`:649-662`,
  `:918-919`);
- `<description>`: ignored (its `reference`, e.g. `tmp/from-fml-apml.pho`, is never opened);
- `<boundary>`: added after the `tm` its start names (`:894-917`, `:939-956`); type `L` = 0.3 s, others 0.5 s by
  default (`Boundary.java:38`); the text before it is left unchanged (the rewrite at `:909` is commented out).
  Boundaries are inserted after the loop, in document order, each right after its marker: two boundaries at the same
  marker end up in reverse order. A start naming no marker of this speech puts the boundary last (`:901`); a start
  without `:` throws (`:945`). Without `id` or `start` the boundary is skipped with an error log. Without `end` it
  ends at `<id>:start +` its `duration` attribute (ms) or the default. An unknown type reads as `LL`
  (`Boundary.java:200`). The SSML `<break time>` is `(int)(getDuration()*1000)` ms (`Speech.java:436-447`), read when
  the TTS runs, before the boundary is timed: the end's offset when the end names `<id>:start`, the difference of the
  offsets when start and end name the same marker (case ignored), else or when negative the default
  (`Boundary.java:102-126`); 500 ms in every test file.

- `<pitchaccent>` (`:614-640`): placed as a boundary is, but the accents of a speech are inserted before its boundaries
  (`:734-741`), so that a boundary at the same marker comes first. Without `id` or `start` it is skipped with an error
  log. `type` is `Lstar`, `LstarplusH`, `LplusHstar`, `HstarplusL`, `HplusLstar` or `Hstar`, or `L*`, `L*+H`, `L+H*`,
  `H*+L`, `H+L*`, `H*`, case ignored; anything else reads as `Hstar`. `level` is `none`, `weak` or `reduced`, `medium`
  or `moderate`, `strong`; anything else reads as `moderate`. `importance` defaults to 1. Without `end` it ends at
  `<id>:start +` 0.6 s for `Lstar`, 1 s for the others (`PitchAccent.java:44`).
  - **In the SSML** (`:399-475`) it is an `<emphasis level="…">` around what follows it, up to the marker its end names,
    itself outside. An end that does not begin with `<speech id>:`, case included, means the speech's `end` marker; one
    that names no marker of the speech is never reached, so the `end` marker is inside too. Another accent closes the
    one that is open. A `reduced` level is written `" reduced"`, with a space (known bug, kept).
  - **For the planner** it is an intention like any other. `lexicon_Camille.xml` has sets for `Hstar`, `LplusHstar` and
    `Lstar`: a head movement and a face.

Example (test 01): `[start, " ", tm1, "Hello, ", tm2, "my name is Camille. ", tm3, "Welcome! ", tm4, boundary, " ",
end]`, which matches its recorded SSML (`tests/tts/`: `Hello, … Welcome! <break time="500ms"/>`).

**Time references** are kept as strings parsed into target + summed offset (`"s1:tm1"`, `"s1:tm4+0.5"`,
`"s1:end+0.3"`, numbers; `before(`/`after(`/`around(` constraints, `SynchPoint.java:207-279`), resolved later by the
Planner's Temporizer.

**Mode**: `new Mode(DEFAULT_FML_MODE, blend)`: composition `blend`, reaction type/duration `NONE`, social attitude
`neutral`, `bml_id` null; the receiver overrides it from root attributes (contract of the receiver); no test file
sets any.

## What the 16 test files use

All but `10` have one `<bml><speech>` (attributes id, start, language, voice, type, `text=""`) with
`<description><reference>`, `<tm id>` marks without `time`, and one `<boundary type="LL">` from the last mark to
+0.5. `<fml>` functions, all with `importance="1.0"` except the laugh:

| File | Function |
|---|---|
| 01 | performative `greet` tm1→tm3 |
| 02, 13, 14 | none |
| 03 | deictic `youpoint` tm1→tm3 |
| 04, 11 | beat `pos` (11: tm1→tm5) |
| 05 | iconic `byebye` |
| 06–09 | emotion `joyStrong`, `sadness`, `surprise`, `small_anger` |
| 10 | laugh `l1`, start 0, end 3, intensity 0.8; no `<bml>` |
| 12 | two speeches: s1 (start 0.0), s2 (start `s1:end+0.3`) |
| 15 | performative `lookleft` |
| 16 | performative `trigger-head_nod` tm1→tm2 |

Never used by the tests, but by `bin/Examples`: pitch accents (45 files), certainty (1). Never used by either: `mark`,
regulation/intensity of emotions, `character`, `target`, world, ideational units. The Rust core supports what is used
and fails loudly on the rest.

## Rust core (`rust/crates/greta-core/src/fml.rs`)

Same intentions, in the same order, with Java's names, types and defaults; skips and logs the same elements (a function
without `id`, a boundary or an accent without `id` or `start`, a `tm` without `id`). A function that Java turns into
`null` is `FmlError::MissingType` (decision of 2026-12-20). Refused with `FmlError::Unsupported` (the request gets
`dead`) because no file uses them: `<mark>`, `<voice>`, any other element, comment or processing instruction inside a
speech, a `tm` with `time`, a speech `ref`, a boundary or an accent whose start has no `:` (Java throws), an accent that
ends at a time (Java throws when it writes the SSML), a boundary `duration`, `world`, `ideationalunit`, an emotion
regulation `fake` or `inhibited`, a `character` attribute, and time references with parentheses (`before(`, `after(`,
`around(`, `at(`). An attribute that should be a number and is not is `FmlError::Xml` (Java throws). Text is collapsed
with Java's `\s` (ASCII whitespace only).

Pitch accents, what starts at no marker, and `certainty` are compared with Greta's own classes: the SSML of the 16
speeches of `tests/fixtures/ssml/accents.xml` and its 48 intentions are the same. `the_examples_are_read` reads all 281
documents of the repository without a `<!DOCTYPE>`.

## State, side effects, randomness

None in the parse: no randomness, no file read; static `endAsDuration`. The request `ID` (static counter `IDProvider`)
is made by the receiver, not here.

## Observed by

Indirectly by every reference test (speech text decides the TTS key; marks and functions decide the timing).

## Known bugs (kept)

`f_type != ""` and `targ != null || targ != ""` compare references; whitespace-only text nodes become `" "` elements.

## Open questions / unverified

1. `null` intention when `type` is missing (depends on the XML library returning the interned `""`): a known bug.
   No test reaches it (only the laugh lacks `type`, and it has its own branch, `:154`). Java's behaviour then is not
   measured (probably an exception and a lost request). **Decided 2026-12-20:** out of stage 1; the Rust core logs an
   error and drops such a request (**unverified** against Java). This applies to the functions Java can turn into
   `null` only: a deictic or an emotion without `type` is kept with the empty type, as in Java.
