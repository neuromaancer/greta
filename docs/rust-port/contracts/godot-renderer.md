# Contract: the agent in Godot

Status: reviewed (2026-12-23, by the maintainer), G1 to G8 accepted. Task plan: `../plans/2026-12-23-godot-renderer.md`.
Replaces: `ogre-player.md`, and Unity with its Thrift modules for whoever moves over. Plan: step 5 (Q5).

## Role

A window that shows the agent and plays her voice, on Windows, Linux and macOS, without Java. It hears what
`greta-core` says on its STOMP topics, so nothing in the core changes, and it shows Java's headless Greta as well.

```
greta-core or Java ── STOMP: FAP, BAP, audio, feedback ──► greta-avatar (Rust) ── TCP, this machine ──► Godot
```

## Q5 is answered, but for the licence

The characters are in this repository, whole: meshes, skeletons, pictures, and the mapping from FAP and BAP to bones,
in Java (`ogre-player.md`). No Unity project and nobody's 3D work is needed. What is open is the right to pass them on.

## The parts

| Part | Does | Where |
|---|---|---|
| Converter | Ogre mesh and skeleton → one `.glb` for each character | `rust/crates/greta-avatar`, `greta-avatar convert LENA` |
| Bridge | subscribes; keeps the last value of every channel, as `mpeg4-animatable-bap.md` says; FAP and BAP → rotations, places and sizes of the bones; passes on sound | the same program, `greta-avatar` |
| Client | loads the `.glb`, sets the bones, plays the sound, camera and light | `renderer/godot/`, GDScript |

## Decisions

Proposed and accepted on 2026-12-23.

**G1. The characters are converted on the user's computer, and the result is not committed.** One command, a folder that
git ignores. The repository then holds no new copy of files whose licence is unknown.

**G2. The mapping is done in Rust, not in GDScript.** This changes the plan, in which Godot received FAP and BAP. The
arithmetic of `ogre-player.md` is where the mistakes will be. In Rust `cargo test` compares it with Java's on all three
systems; Godot only sets what it is told, and another renderer could take its place.

**G3. TCP with a length before each message, not a WebSocket.** Both ends run on one computer. Godot has
`StreamPeerTCP`, and it takes no new dependency (`tokio-tungstenite` would be one). A WebSocket is only needed to show
the agent in a web page, which nobody has asked for.

**G4. A program of its own**, not an option of `greta-core`: the core stays without a picture, and the picture can be
started, stopped and run twice while the core goes on.

**G5. The picture is 100 ms behind, and smooth.** `docs/choix-pont.md` measured that a renderer needs about 100 ms in
store: the core sends a frame when it plays it, and it arrives 0 to 80 ms late. Godot draws 60 times a second or more,
and frames come 25 times: between two it takes the way in the middle (Java stands still for 40 ms). The sound waits the
same 100 ms, so lips and voice stay together: at most 11 ms apart in every picture of 01 and 05 (macOS, 2026-12-23,
from what Godot says of its own player). What the loudspeaker adds after that, Godot tells on some systems; on macOS it
says 0, so there the voice is late by the loudspeaker's own delay, how much is **unverified**.

**G6. The scene is that of the configuration**: grey, a camera on head and shoulders, 30°. A key shows the whole body.
No furniture, no wrinkles. The light is reckoned as Ogre does it, with the numbers of the pictures as they are: Godot's
Compatibility renderer writes such a colour to the screen unchanged (measured with 4.8: 0.5 gives 128).

**G7. Characters: the nine with 144 bones**, Lena and Camille first. Not Franck (another skeleton, 91 bones, no roll
bones), and not the five old ones.

**G8. Java's known bugs in `ogre-player.md`**: the nostril (1) is repaired, which changes nothing in the frames we have.
The lower leg (2) stays as in Java, so that the bones can be compared; it can be repaired later in one line. The eyes (4)
turn by 45° at most (decided on 2026-12-23, after the first look at the window).

## What goes over the connection

The bridge listens on `127.0.0.1:9913`, Godot connects. Each message: the length of what follows (u32), its kind (u8),
the rest. All numbers are little-endian.

| Kind | Content |
|---|---|
| 1 hello | JSON `version` (1), `character`, `glb` (the whole path), `bones` (names, in the order used below). Everything before it is forgotten |
| 2 pose | part (u8: 0 body, 1 face), frame (i32), count (u16), then for each bone its number (u16) and ten f32: rotation x y z w, place x y z, size x y z, relative to the bone's parent |
| 3 sound | length of the JSON (u32), JSON `request`, `start` (s, Greta's clock), `rate`, `channels`; then the PCM, signed, 16 bits |
| 4 stop | JSON `request`: its sound ends now (`stopped`) |

A pose holds every bone that its part can move, so none depends on the one before it. The agent's place is that of the
bone `master`, the root. A client that connects late gets hello, the current pose of both parts and the sounds that are
not over; it plays them from where they should be by then. Before the first frame the pose is Java's start pose, with the
number −1, which says nothing about the time. When the core comes back, its clock begins at 0 again: every client gets a
new hello and the start pose, and loads the character anew only if `glb` is another. (Settled on 2026-12-23, plan,
decisions 6, 7 and 9.)
The time is Greta's: a frame's is its number × 40 ms.
Godot finds the difference to its own clock from the messages that came fastest, so the two need no common clock.

## Rules for what can go wrong

| What | Then |
|---|---|
| The core is not there, or ends | the last pose stays; the bridge tries again |
| Godot is closed | the bridge waits for the next one |
| Godot is slow | up to 25 poses of each part wait for it, then the oldest are dropped; sound is never dropped. If it takes nothing for 30 s, the bridge closes the connection, and it can connect again |
| Several Godots | all get the same, and a slow one holds up nobody |
| No `.glb` | the message names the command that makes it |
| Sound that is not signed 16 bit PCM in one or two channels | left out, with a line on the output; the picture goes on. Big-endian is turned round |
| A cancel (`stopped`) | the sound ends at once; the body goes on with what comes, as in Java |
| The port is taken | an error that names it, as for the core's other ports |

## How it is checked

No reference picture exists, and Ogre does not run on this Mac.

1. **Bones against Java, by number.** A probe compiles `AutodeskAgent`, `FapMapper` and `BapMapper` unchanged against
   stand-ins for the native classes, as `BodyProbe.java` and `FaceProbe.java` did for the core, and writes the bones for
   the frames of `tests/golden/`. Rust must agree within 1e-5. Tried on 2026-12-23: the classes run without the native
   library (`ogre-player.md`, "Observed by").
2. **The converter**: vertices, triangles, weights and rest pose of the `.glb` equal the Ogre files, and Godot loads it.
3. **The connection**: a client in Rust plays the 16 FML and gets every frame, in order, and every sound whole.
4. **Godot without a window** (`--headless`): the bones it holds equal the messages.
5. **By eye**: Godot's pictures of the 16 FML, for you to judge. A photograph of the Java window on Windows, if you can
   make one, would show differences in light and size.
6. **Lips and voice**: the time between the first open jaw and the first sound, as Godot plays them, against the same
   in `tests/golden/`: within one frame (40 ms).
7. The 16 reference tests stay as they are: the core is not touched.

## Result

Accepted on 2026-12-23 on macOS (Apple M2), with the release builds. `GRETA_GODOT` names the program of Godot 4.8;
`check_window.py` is in `rust/crates/greta-avatar/scripts/`.

| What | Command | Result |
|---|---|---|
| Bones against Java (1) | `cargo test -p greta-avatar` | 633 poses each of Camille and Lena, 3 of each of the other seven, within 1e-5 |
| All 16 FML (3, 4) | `uv run python …/check_window.py` | 1,860 frames of the body, 1,884 of the face and 15 sounds sent, all of them at a window, in order and whole; 4,122 pictures in Godot, none otherwise than told (2.5e-6) |
| Ten minutes of sentences | `… check_window.py --minutes 10` | 128 sentences, 26,094 pictures: the window's clock moved by at most 4 ms (by 5 beside a full test run). Memory below |
| Lips and voice (6) | `GRETA_GODOT_SOUND=CoreAudio cargo test -p greta-avatar --test godot lips -- --ignored` | 01 and 05: at most 11 ms apart in every picture; the jaw opens 52 ms after the sound as sent, 56 ms in Godot |
| Nothing else changed (7) | `greta-core`, `greta-avatar` and the window on their usual ports, then `GRETA_REQUIRED=1 uv run pytest tests/test_reference.py` | 16 passed, the window still there |
| Java in place of the core | `GRETA_TTS_REPLAY=tests/tts ./run.sh minimal-headless-activemq`, then `… check_window.py --port 61613` | the same 16 FML: 1,865 + 1,732 frames, 15 sounds, 4,078 pictures, none otherwise than told |
| Core, then bridge ended and started again | by a script, once | the window stays, and the next sentence is whole |
| Linux, no screen | job `godot` of `rust.yml` | passes; `greta-avatar` also builds and passes its tests on Windows and Linux |

Found by the ten minutes, and repaired: the window read its own clock before it read the connection. When a busy
computer held it up in between, its clock jumped ahead (125 ms in one run beside all the tests, 5 ms since).

Memory in those ten minutes, median of the second and of the last: core 6.9 and 7.1 MB, Godot 150 and 163 MB, bridge
3.1 and 4.0 MB. For the bridge that is more than the 10 % of the plan, but it does not go on: 112 minutes of the same
messages, sent in 83 s, leave it between 3.1 and 3.7 MB, and Godot after 100 such minutes at 202 MB, from 209. Drawing
26,800 pictures as fast as it can, Godot changes between 147 and 163 MB. The script now goes by the lowest value.

Java's frames are not always in time: in one of four runs, beside other work, five came 116 to 222 ms late, more than the
window waits. The pictures in between keep the pose before; `check_window.py` counts them apart.

**Left for the maintainer** (`../step-5-by-hand.md`): how she looks and sounds, Windows, Linux with a screen.

## Order

a. Probe and mapping; b. converter; c. bridge; d. Godot client; e. sound and lips; f. acceptance on three systems.
a to c need nothing new. d needs Godot.

## Versions and downloads

- Godot **4.8** (`4.8-stable`, 2026-12-10, the newest release on GitHub on 2026-12-23), MIT. For this Mac
  `Godot_v4.8-stable_macos.arm64.zip`, 66 MB, from `github.com/godotengine/godot/releases`.
- CI downloads the Linux one (66 MB) for check 4, from the same place, and compares its SHA-512 sum.
- Both with the maintainer's yes of 2026-12-23.
- No new crate for a to c.

## Open questions

1. ~~G1 to G8: accepted?~~ **Yes, 2026-12-23.**
2. Do you know where the Autodesk characters come from, and under which terms? Until that is known, G1 keeps them where
   they are and adds none.
3. ~~May Godot 4.8 be downloaded, here and in CI?~~ **Yes, both, 2026-12-23.**

## Left out

Several agents in one window, the environment editor, video capture, the older characters, the Furhat robot, a web page.
