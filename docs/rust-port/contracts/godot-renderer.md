# Contract: the agent in Godot

Status: draft (2026-12-23), for the maintainer's review. Everything under "Proposals" waits for a yes.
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

## Proposals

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
same 100 ms, so lips and voice stay together.

**G6. The scene is that of the configuration**: grey, a camera on head and shoulders, 30°. A key shows the whole body.
No furniture, no wrinkles.

**G7. Characters: the nine with 144 bones**, Lena and Camille first. Not Franck (another skeleton, 91 bones, no roll
bones), and not the five old ones.

**G8. Java's known bugs in `ogre-player.md`**: the nostril (1) is repaired, which changes nothing in the frames we have.
The lower leg (2) stays as in Java, so that the bones can be compared; it can be repaired later in one line.

## What goes over the connection

Each message: 4 bytes of length (little-endian), 1 byte of kind, the rest.

| Kind | Content |
|---|---|
| hello | JSON: version, character, path of the `.glb`, the names of the bones in the order used below |
| pose | frame number; for each bone that moves: rotation, and place and size where they change; the agent's place |
| sound | JSON with the request, the format and the start on Greta's clock (s), then the PCM |
| stop | the request whose sound ends now (`stopped`) |

A client that connects late gets hello and the current pose first. The time is Greta's: a frame's is its number × 40 ms.
Godot finds the difference to its own clock from the messages that came fastest, so the two need no common clock.

## Rules for what can go wrong

| What | Then |
|---|---|
| The core is not there, or ends | the last pose stays; the bridge tries again |
| Godot is closed | the bridge waits for the next one |
| Godot is slow | poses are dropped, the newest counts; sound is never dropped |
| No `.glb` | the message names the command that makes it |
| A cancel (`stopped`) | the sound ends at once; the body goes on with what comes, as in Java |
| The port is taken | an error that names it, as for the core's other ports |

## How it is checked

No reference picture exists, and Ogre does not run on this Mac.

1. **Bones against Java, by number.** A probe compiles `AutodeskAgent`, `FapMapper` and `BapMapper` unchanged against
   stand-ins for the native classes, as `BodyProbe.java` and `FaceProbe.java` did for the core, and writes the bones for
   the frames of `tests/golden/`. Rust must agree within 1e-5. **Unverified** until it is built: that these three
   classes run without the native library.
2. **The converter**: vertices, triangles, weights and rest pose of the `.glb` equal the Ogre files; Khronos' glTF
   validator, if you allow its download, finds no error.
3. **The connection**: a client in Rust plays the 16 FML and gets every frame, in order, and every sound whole.
4. **Godot without a window** (`--headless`): the bones it holds equal the messages.
5. **By eye**: Godot's pictures of the 16 FML, for you to judge. A photograph of the Java window on Windows, if you can
   make one, would show differences in light and size.
6. **Lips and voice**: the time between the first open jaw and the first sound, as Godot plays them, against the same
   in `tests/golden/`: within one frame (40 ms).
7. The 16 reference tests stay as they are: the core is not touched.

## Order

a. Probe and mapping; b. converter; c. bridge; d. Godot client; e. sound and lips; f. acceptance on three systems.
a to c need nothing new. d needs Godot.

## Versions and downloads

- Godot **4.8** (`4.8-stable`, 2026-12-10, the newest release on GitHub on 2026-12-23), MIT. For this Mac
  `Godot_v4.8-stable_macos.arm64.zip`, 66 MB, from `github.com/godotengine/godot/releases`. **Only with your yes.**
- CI would download the Linux one (66 MB) for check 4. Also only with your yes.
- No new crate for a to c, if G3 is accepted.

## Questions for the maintainer

1. G1 to G8: accepted?
2. Do you know where the Autodesk characters come from, and under which terms? Until that is known, G1 keeps them where
   they are and adds none.
3. May Godot 4.8 be downloaded, here and in CI?

## Left out

Several agents in one window, the environment editor, video capture, the older characters, the Furhat robot, a web page.
