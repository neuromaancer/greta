# The agent in Godot (step 5) Implementation Plan

> **For agentic workers:** Implement this plan task by task with the `test-driven-development` skill, and use `verification-before-completion` before marking a task done. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A window that shows the agent and plays her voice on Windows, Linux and macOS without Java, from what
`greta-core` (or Java's headless Greta) sends on its topics.

**Architecture:** A new program `greta-avatar` converts the characters from Ogre's files to `.glb`, turns FAP and BAP
into the bones of the character as Java's `AutodeskAgent` does, and passes bones and sound on over TCP. What it decides
is plain code without sockets. A thin Godot client in GDScript sets the bones it is told, 100 ms late and smoothly, and
plays the sound at the same distance.

**Tech Stack:** Rust 2024 workspace in `rust/`, new crate `greta-avatar`, **no new dependency** (`serde_json`, `tokio`,
`bytes` are there). Godot 4.8-stable, GDScript.

**Spec:** `docs/rust-port/contracts/godot-renderer.md` first, then `ogre-player.md`, both reviewed 2026-12-23;
`mpeg4-animatable-bap.md`, "The current frame".

## Global Constraints

- Branch `rust-port` only. Commit as `git -c core.hooksPath=tools/git-hooks commit`, Conventional Commits, no AI
  attribution. **Push `rust-port` at the end of each task**.
- Before each commit: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` (in `rust/`),
  `uv run pytest` (repo root).
- `greta-core`, `greta-bus`, the Java, `clients/python` and the `tests/` of the repository's root stay as they are.
- **No converted character is committed**, nor a picture or sound made from one (G1): `renderer/characters/` is ignored.
- Bones agree with Java's within 1e-5 (rotations; metres; sizes). Fixtures come from Java's own classes by
  `record.py`, never by hand.
- Nothing is downloaded without the maintainer's yes: Godot (66 MB) before Task 8, its Linux build for CI in Task 10.
- Tests run on Windows, Linux and macOS and take port 0. Those that need Godot are ignored unless asked for, and read
  its place from `GRETA_GODOT`.
- Only one Greta at a time (port 61613); stop only what you started, by its PID.
- A contradiction with a contract is written into the contract in the same commit.

## Decisions the contracts leave open

7 to 9 add to `godot-renderer.md`, which is changed with Task 7.

1. **Commands.** `greta-avatar convert <name>…` or `convert --all`; `greta-avatar` alone is the bridge, with
   `--character camille`, `--host localhost`, `--port 61613` (Greta's), `--listen 9913` (Godot's, on this machine only)
   and `--greta <checkout>` as in `greta-core`. A name is the `ASPECT` of the character's file, capitals or not.
   Camille is the default because she is `greta-core`'s. Nothing on the topics says who speaks, so a user who starts the
   core with Lena starts the bridge with her too; `BUILD.md` says so.
2. **Folder:** `renderer/characters/<name>.glb`, beside the Godot project and not in it, so Godot does not import it.
   It is written under another name first and then renamed.
3. **The `.glb`:** the bones as Ogre has them (T pose), one mesh with a primitive for each part, the JPEGs as they are,
   both sides visible. Bone names stay, and the client looks bones up by name.
4. **The skeleton for the mapping** is read from Ogre's file, not from the `.glb`.
5. **Which bones belong to a pose:** the face's 20, and for the body all the others that Java's mapping moves, with
   `master` for the agent's place (BAP 182, 181, 183 as X, Y, Z). No bone is in both.
6. **Before the first frame** the pose is Java's start pose with the number −1: shown at once, no use for the clock.
7. **A window that connects in the middle of a sentence** also gets the sounds that are not over, and plays them from
   where they should be. The contract names only hello and the poses.
8. **A slow window:** up to 25 poses of each part wait for it, then the oldest go. If it takes nothing for 30 s, the
   connection is closed; it can connect again. Several windows at once are served alike.
9. **When the core comes back**, all windows get a new hello, and the current frame begins again at 0. A window loads
   the character anew only when the path is another.
10. **The client's clock:** the smallest difference between arrival and frame time since hello. A pose more than 1 s
    away from it begins the clock again.
11. **Between two poses** `a < b`, the pose of `a` stays until frame `b − 1` and then goes over to `b` within one frame.
    So she does not drift through a pause in which no frames came. That leaves 60 ms for a frame to be late; the worst
    measured on this bus was 43 (`docs/choix-pont.md`).
12. **Light:** the formula of Ogre's fixed pipeline in a shader of our own (half the light from all sides + 0.8 × each
    lamp × cosine, times the picture, cut at 1), not Godot's lamps. So a photograph of the Java window can be compared.
    Renderer "Compatibility", which also runs on old computers.
13. **Sound** in another form than 16 bits, signed is left out with one line on the output; the picture goes on.
    Big-endian is turned round in the bridge.

## Review Focus

1. **The core is started again while the window is open.** Its frame numbers begin at 0 again; she must move, not wait
   for the old number. Task 7 `a_restarted_core_moves_her`, Task 8 `the_clock_begins_again`.
2. **The window is opened in the middle of a sentence.** She stands as she should at once, and the rest is heard in time
   with the lips. Task 7 `who_comes_late_gets_the_sound_too`, Task 9 `a_late_sound_begins_inside`.
3. **The checkout lies in a folder with spaces and accents**, or on another drive. Task 5 and Task 8 use
   `Gréta été/` as the folder; Task 7 `the_path_is_one_that_godot_opens` (no `\\?\`).
4. **The computer slept, or the window stood still for some seconds.** No fast motion, no voice that stays behind.
   Task 8 `after_a_pause_the_newest_counts`, Task 9 `a_late_sound_begins_inside`.
5. **`convert` is stopped half way, or the disk is full.** Never a broken `.glb` in the place of a good one. Task 5
   `a_failed_conversion_leaves_the_old_file`.

---

## Files

| File | Responsible for |
|---|---|
| `rust/crates/greta-avatar/src/ogre.rs` | Ogre's mesh, skeleton and material files |
| `src/figure/{mod,body,face}.rs` | the start pose; BAP → bones; FAP → bones |
| `src/glb.rs` | the `.glb` |
| `src/characters.rs` | names, places of the files, `convert` |
| `src/wire.rs` | the four messages |
| `src/bridge.rs`, `src/outbox.rs` | what the topics mean for a window; what waits for a window |
| `src/options.rs`, `src/main.rs` | options; sockets and the loop |
| `tests/fixtures/bones/` | `BoneProbe.java`, the stand-ins, `ogre.py`, `record.py`, `README.md`, what they wrote |
| `renderer/godot/` | the client: `project.godot`, `main.tscn`, `scripts/`, `shaders/`, `tests/` |

### Task 1: Java's bones as fixtures

**Files:** Create `rust/crates/greta-avatar/{Cargo.toml,src/lib.rs}` (empty library), `tests/fixtures/bones/…`.

**Produces**, in text, LF, numbers as Java writes them:
- `<character>.bones`: `start`, then the bones that Java has turned before the first frame. Then, for each frame,
  `frame <name> f<FAP>=<value>… b<BAP>=<value>…`, `agent x y z`, and the bones that are no longer as at the start.
  A line of a bone is its name and what has changed, relative to the parent: `r x y z w`, `p x y z` (place), `s x y z`
  (size). What has not changed is not listed, so the fixtures hold no copy of a skeleton (G1).
- `files.tsv`: for each character and part, what `ogre.py` reads: material, vertices, triangles, and the sums of places,
  normals, picture coordinates and weight × bone number.

- [x] **Step 1:** The probe: `AutodeskAgent`, `BapMapper`, `FapMapper`, `MPEG4Agent` compiled **unchanged**, stand-ins
  for `vib…natives.*`, `Ogre`, `OgreThread`, `Skeleton`, `WrinklesFapMapper` and `GretaFurhatRotationSender`. Each frame
  gets a new agent, so nothing is left from the one before.
- [x] **Step 2:** `record.py`: Camille and Lena: five frames of each FML of `tests/golden/`, spread over its length;
  each FAP and BAP that the mapping reads, alone, at two values of opposite sign; 20 frames with every channel at random
  (fixed seed); and `kept`, the frames of 05 one after the other on **one** agent. The other seven: `start` and three of
  the random frames. All files together under 2 MB.
- [x] **Step 3:** Record twice; the files must be identical (`shasum`). README as in `greta-core`'s fixtures: what runs,
  versions, sessions, format. Commit `test(greta-avatar): Java's bones for the frames we have`, push.

### Task 2: Ogre's files

**Files:** Create `src/ogre.rs`, `tests/ogre.rs`.

**Produces:**
```rust
pub struct Bone { pub name: String, pub parent: Option<usize>, pub turn: Quat, pub place: Vec3, pub size: Vec3 }
/// `[Serializer_v1.10]`; parents come before their children.
pub fn skeleton(file: &[u8]) -> Result<Vec<Bone>, String>;
pub struct Part {
    pub material: String,
    pub places: Vec<[f32; 3]>, pub normals: Vec<[f32; 3]>, pub picture: Vec<[f32; 2]>,
    pub triangles: Vec<[u32; 3]>,
    pub weights: Vec<[(u8, f32); 4]>,          // (0, 0.0) where a vertex has fewer
}
/// `[MeshSerializer_v1.40]`.
pub fn mesh(file: &[u8]) -> Result<Vec<Part>, String>;
/// Material → its picture (`diffuseMap`), relative to `media/`.
pub fn pictures(material_file: &str) -> HashMap<String, String>;
```
- Read by the kinds of the blocks, in order; **the lengths in the files are wrong in places** (contract).

- [x] **Step 1:** Tests: `the_nine_are_read` (each value of `files.tsv`; sums within 1e-6 of their size);
  `all_have_the_same_144_bones`; `a_file_cut_short_is_an_error` (Lena's two files cut at 200 places: an `Err` that names
  what was being read, never a panic); `another_version_is_refused` (Franck's files are read or refused, no panic).
- [x] **Step 2:** See them fail, implement, see them pass. Commit `feat(greta-avatar): read Ogre's characters`, push.

### Task 3: The body

**Files:** Create `src/figure/{mod,body}.rs`, `tests/common/bones.rs` (reads the fixtures), `tests/body.rs`.

**Consumes:** `ogre::{Bone, skeleton}`; `greta_core::math::{Quat, Vec3}`; `greta_core::body::joints::{joint, channels}`.

**Produces:**
```rust
#[derive(Clone, Copy)]
pub struct Place { pub turn: Quat, pub place: Vec3, pub size: Vec3 }      // relative to the parent
pub struct Figure;
impl Figure {
    /// An error names the first bone that is missing (Franck, the five old characters).
    pub fn new(bones: Vec<Bone>) -> Result<Figure, String>;
    pub fn bones(&self) -> &[Bone];                                       // the order of the messages
    pub fn start(&self) -> &[Place];                                      // Java's pose before the first frame
    /// `values[0]` is BAP 1, as in `ParamFrame`; `None` counts as 0.
    pub fn body(&self, values: &[Option<i32>]) -> Vec<(u16, Place)>;
}
```
- Every rule is in `ogre-player.md`, "Before the first frame" and "The body". The order of the operations is Java's.

- [x] **Step 1:** Tests: `the_start_is_javas` (all nine; what is not listed is as in Ogre's file); `the_body_is_javas`
  (every frame of the fixtures, the body's bones and the agent's place, 1e-5; `q` and `−q` are the same turn; the
  message names character, frame, bone and the difference); `nothing_else_moves` (bones the fixture does not list are as
  at the start); `joints_are_cut_to_whole_units` (two joints of the neck whose product is not a whole BAP);
  `the_lower_leg_stays_as_in_java` (known bug 2); `other_skeletons_are_refused`.
- [x] **Step 2:** See them fail, implement, see them pass. Commit `feat(greta-avatar): the body as Java moves it`, push.

### Task 4: The face

**Files:** Create `src/figure/face.rs`, `tests/face.rs`.

**Produces:** `impl Figure { pub fn face(&self, values: &[Option<i32>]) -> Vec<(u16, Place)>; }`, `values[0]` is FAP 1.

- [x] **Step 1:** Tests: `the_face_is_javas` (as for the body; the frames with the right nostril alone are left out by
  name); `the_right_nostril_alone_moves_the_nose` (G8: FAP 62 alone gives what 61 alone gives);
  `a_negative_nostril_counts` (the larger of those that are **set**); `face_and_body_share_no_bone`.
- [x] **Step 2:** See them fail, implement, see them pass. Commit `feat(greta-avatar): the face as Java moves it`; the
  nostril in a commit of its own, `fix(greta-avatar): the right nostril alone moves the nose`. Push.

### Task 5: The converter

**Files:** Create `src/{glb,characters,options,main}.rs`, `tests/convert.rs`, `tests/common/glb.rs` (reads a `.glb`);
modify `.gitignore` (`renderer/characters/`), `BUILD.md`.

**Produces:**
```rust
// glb.rs
/// `pictures`: material → JPEG. A material without one is the glass of the eyes.
pub fn write(bones: &[Bone], parts: &[Part], pictures: &HashMap<String, Vec<u8>>) -> Vec<u8>;
// characters.rs
pub const NAMES: [&str; 9] = ["alice", "camille", "eddy", "emma", "jack", "john", "laura", "lena", "tom"];
pub fn find(name: &str) -> Result<&'static str, String>;                  // the error lists the names
pub fn figure(repo: &Path, name: &str) -> Result<Figure, String>;
pub fn glb(repo: &Path, name: &str) -> PathBuf;                           // absolute
pub fn convert(repo: &Path, name: &str) -> Result<PathBuf, String>;
```
- glTF 2.0, binary: `JOINTS_0` u8, `WEIGHTS_0` f32, indices u32; inverse bind matrices from the T pose; a primitive's
  material has metal 0, roughness 1, `doubleSided`; the glass is named `eye_glass`, `BLEND`, alpha 0, so another viewer
  shows the eyes too.

- [x] **Step 1:** Tests: `a_glb_holds_what_ogre_holds` (the nine: vertices, normals, triangles, weights bit for bit;
  bones and parents; the JPEGs byte for byte); `at_rest_the_skin_is_the_mesh` (each vertex by bones and inverse matrices
  is where the file has it, 1e-5 m); `the_file_is_well_formed` (header, lengths, blocks at multiples of 4, `min` and
  `max` of the places, buffer views inside the buffer); `a_failed_conversion_leaves_the_old_file` (the picture is
  missing); `it_writes_into_a_folder_with_accents`; `an_unknown_name_lists_the_nine` (with exit code 2).
- [x] **Step 2:** See them fail, implement, see them pass. By hand: `greta-avatar convert --all`, and nothing new in
  `git status`. Commit `feat(greta-avatar): characters as glTF, made on the user's computer`, push.

### Task 6: The messages

**Files:** Create `src/{wire,outbox}.rs`, tests in both.

**Produces:**
```rust
// wire.rs: the table of the contract
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Half { Body = 0, Face = 1 }
pub enum Message {
    Hello { character: String, glb: String, bones: Vec<String> },
    Pose { half: Half, frame: i32, bones: Vec<(u16, Place)> },
    Sound { request: String, start: f64, rate: u32, channels: u16, pcm: Bytes },
    Stop { request: String },
}
impl Message {
    pub fn encode(&self) -> Bytes;                                        // with length and kind
    pub fn decode(kind: u8, rest: &[u8]) -> Result<Message, String>;
}
/// `None`: the other end has closed between two messages.
pub async fn read(from: &mut (impl AsyncRead + Unpin)) -> std::io::Result<Option<Message>>;
// outbox.rs: one for each window (decision 8)
pub struct Outbox;
impl Outbox {
    pub fn put(&mut self, message: &Message);
    pub fn take(&mut self) -> Option<Bytes>;                              // in the order in which they were put
}
```

- [x] **Step 1:** Tests: `each_message_byte_for_byte` (one of each kind, written out by hand from the contract, with an
  accent in the path); `they_come_back`; `a_message_in_pieces` (one byte at a time); `poses_give_way_and_sound_does_not`
  (1000 poses and 3 sounds with nobody reading: the newest 25 of each half, all sounds, in order);
  `a_new_hello_drops_what_waited`.
- [x] **Step 2:** See them fail, implement, see them pass. Commit `feat(greta-avatar): what goes to a window`, push.

### Task 7: The bridge

**Files:** Create `src/bridge.rs`, `tests/{bridge,program}.rs`; modify `src/{options,main}.rs`, `BUILD.md`,
`docs/rust-port/contracts/godot-renderer.md`. `greta-tts` becomes a dev-dependency, for the recorded voice in the tests.

**Consumes:** `BusClient`, `BusMessage`, `Topics`, `FeedbackKind::Stopped`, `ParamFrame`, `busy_ports` of `greta-bus`.

**Produces:**
```rust
// bridge.rs: no sockets
pub struct Bridge;
impl Bridge {
    pub fn new(character: &str, figure: Figure, glb: &Path) -> Bridge;
    /// For a window that has just connected: hello, both poses, the sounds that are not over.
    pub fn greeting(&self) -> Vec<Message>;
    /// For all windows.
    pub fn handle(&mut self, message: BusMessage) -> Vec<Message>;
    /// The core is there again: a new hello and the start pose (decision 9).
    pub fn restart(&mut self) -> Vec<Message>;
}
```
- The current frame, for face and body each: a channel keeps its last value; the same number is blended in; a smaller
  number is ignored. A message with several frames gives a pose for each.
- A sound is over when a frame's time is past its end, or at `stopped`.
- The core is tried once a second; the output says once that it is not there, and once that it is.
- Without the `.glb` the bridge does not start and names the command: `greta-avatar convert camille`.

- [x] **Step 1:** Tests of `Bridge`: `channels_keep_their_values`; `an_older_frame_changes_nothing`;
  `a_restarted_core_moves_her` (frame 900, `restart`, frame 2); `who_comes_late_gets_the_sound_too` (and not one that is
  over or `stopped`); `big_endian_is_turned_round`; `another_format_is_left_out`; `stopped_ends_the_sound` (`start` and
  `end` send nothing); `the_path_is_one_that_godot_opens`.
- [x] **Step 2:** Tests of the program, with `greta_bus::broker::Broker` in the test and a window in Rust:
  `every_frame_and_the_whole_sound_arrive` (01, 05 and 06 by `greta-core` as a library with `tests/tts`: every number on
  the topics comes as a pose, in order; the sound byte for byte); `it_waits_for_the_core_and_for_the_window` (both
  orders; the broker ends and comes back on the same port); `two_windows_see_the_same`;
  `a_window_that_reads_nothing_holds_up_nobody`; `a_taken_port_is_named`; `without_the_glb_it_names_the_command`.
- [x] **Step 3:** See them fail, implement, see them pass. Commit `feat(greta-avatar): bones and voice for a window`,
  push.

### Task 8: The window

**Before it: the maintainer's yes** to `Godot_v4.8-stable_macos.arm64.zip`, 66 MB, from
`github.com/godotengine/godot/releases`, checked against the release's `SHA512-SUMS.txt`, unpacked outside the
repository.

**Files:** Create `renderer/godot/{project.godot,main.tscn}`, `scripts/{link,clock,track,figure,main}.gd`,
`shaders/{skin,eye_glass}.gdshader`, `tests/run.gd`, `rust/crates/greta-avatar/tests/godot.rs`; rewrite
`renderer/godot/README.md` (it still speaks of a WebSocket); modify `.gitignore` (`renderer/godot/.godot/`), `BUILD.md`.

**Interfaces:**
```gdscript
# link.gd    TCP to 127.0.0.1; tries again twice a second; gives whole messages
func poll() -> Array[Dictionary]
# clock.gd   decision 10; seconds
func arrived(frame_time: float, now: float) -> void
func time(now: float) -> float                      # Greta's time to show now: 100 ms late
# track.gd   the poses of one half, decision 11
func add(frame: int, bones: Dictionary) -> void     # bone number → Transform parts
func at(time: float) -> Dictionary
# figure.gd  loads the .glb while running (GLTFDocument.append_from_file), finds bones by name, sets them
func show_character(path: String, bones: PackedStringArray) -> String   # empty, or why not
func set_bones(bones: Dictionary) -> void
```
- Options after `--`: `--port 9913`; `--log <file>`: a line of JSON for each picture (time, frame, bones as Godot holds
  them) and each sound; `--pictures <folder> --at 12,40`: PNG of these frames, then it ends. Both for the checks.
- Camera of the contract; key B: whole body and back; grey background; while it waits, a line says for what
  (`greta-avatar` on port 9913, or the core).
- The names of Godot's classes and functions here are from memory, **unverified**: look each up in the documentation of
  4.8 before using it.

- [x] **Step 1:** Tests in GDScript, `godot --headless --path renderer/godot --script tests/run.gd` (exit code 1 and the
  reason when one fails): `messages_in_pieces`; `the_clock_takes_the_fastest`; `the_clock_begins_again`;
  `half_way_between_two_frames`; `a_pause_does_not_drift`; `after_a_pause_the_newest_counts`.
- [x] **Step 2:** Test in Rust, ignored unless asked for: `godot_holds_the_bones_it_is_told` (`--headless`, Lena and
  Camille from `Gréta été/`, 05: for each picture that falls on a frame, all bones as in the pose, 1e-5; no line of an
  error on Godot's output).
- [x] **Step 3:** Implement. Then **look**: pictures of 05, 06 and 07 of both beside the throwaway pictures of
  2026-12-23; whole body; Alice's scaled bone. Send them to the maintainer.
- [x] **Step 4:** Commit `feat(renderer): the agent in Godot`, push.

### Task 9: Sound and lips

**Files:** Create `renderer/godot/scripts/voice.gd`; modify `scripts/main.gd`, `tests/run.gd`, `tests/godot.rs`.

**Interfaces:**
```gdscript
func add(request: String, start: float, rate: int, channels: int, pcm: PackedByteArray) -> void
func stop(request: String) -> void                  # also one that has not begun
func update(time: float) -> void                    # begins what is due
```
- What is heard at a moment is the sound that belongs to the picture shown then: the delay of the loudspeaker, which
  Godot tells, is taken off.

- [x] **Step 1:** Tests: `it_begins_at_its_time`; `a_late_sound_begins_inside` (2 s late: from second 2; later than its
  end: not at all); `stop_ends_it_and_what_waits`; `two_sentences_follow`; `a_new_hello_ends_all`.
- [x] **Step 2:** `lips_and_voice_stay_together` (Rust with Godot, 01 and 05: from first open jaw to first sound, as in
  the frames and `start` of the core, within 40 ms).
- [x] **Step 3:** Implement. By ear on this Mac: `greta-core` with recordings, `uv run python tests/play.py`, a cancel
  in the middle of a sentence. What a headless Godot cannot show about the loudspeaker is written down as **unverified**
  or as heard. Commit `feat(renderer): her voice, with the lips`, push.

### Task 10: Acceptance

**Files:** Modify `docs/rust-port/contracts/{godot-renderer,ogre-player}.md`, `docs/rust-port/plan.md`, `BUILD.md`,
`.github/workflows/rust.yml` (**the Linux download in CI only with the maintainer's yes**).

- [ ] **Step 1: all 16 FML** through the release builds: every frame and every sound arrives (the window in Rust), and
  Godot's log agrees with it. Then ten minutes of sentences: memory of both programs after ten minutes not above that
  after one by more than 10 %, the clock not more than one frame off.
- [ ] **Step 2: nothing else changed.** The 16 reference tests on `greta-core` while a window is connected; the jobs
  `rust` and `reference` of `rust.yml` on all three systems, which now also build and test `greta-avatar`.
- [ ] **Step 3: with Java.** Its headless Greta in place of the core: the same window, one sentence.
- [ ] **Step 4: Godot on the other systems.** With the yes, a job on Linux runs the tests that need Godot. Windows, and
  a real window on Linux, go on a list for the maintainer: command, what must be seen.
- [ ] **Step 5: the pictures of the 16 FML** for the maintainer to judge.
- [ ] **Step 6:** `BUILD.md`, "The agent in a window": convert, the three commands, the key, what to do when nothing
  moves. Results into the contracts and `plan.md`. Commit `docs(rust-port): acceptance of step 5`, push.

## Done when

Steps 1 to 3 of Task 10 hold, each with its command and result in `godot-renderer.md`, and the maintainer has seen the
pictures and has the list of step 4. What stays open then: the licence of the characters (they stay out of the
repository in the new form), Franck and the old characters, and a photograph of the Java window to compare with.
