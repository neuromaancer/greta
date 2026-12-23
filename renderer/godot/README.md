# The agent's window (Godot 4.8)

Shows the agent and lets her move. It thinks nothing out: `greta-avatar` (`rust/crates/greta-avatar`) tells it which
bone stands how, and this client draws. How to start all of it: `BUILD.md`, "The agent's characters without Java".

    godot --path renderer/godot

No installation and no editor needed: nothing here is imported, so the project runs right after `git clone`.
`godot` is the program of Godot 4.8 (standard, not .NET), from <https://godotengine.org/download>.

| Key | |
|---|---|
| B | the whole body, and back to head and shoulders |

While there is nobody to be seen, a line at the bottom says what the window waits for.

## Files

| File | |
|---|---|
| `scripts/link.gd` | the connection to `greta-avatar` on port 9913, and its messages |
| `scripts/clock.gd` | Greta's time, from when her frames arrive; the picture is 100 ms behind |
| `scripts/track.gd` | the poses of body or face, and what is between two of them |
| `scripts/voice.gd` | her sounds, each at its time |
| `scripts/figure.gd` | the character: a `.glb` read while the program runs, and its bones |
| `scripts/main.gd`, `main.tscn` | puts them together; camera, key, options |
| `shaders/` | the light of the Ogre player. Not Godot's own: that would look different |

The messages and the reasons for all this: `docs/rust-port/contracts/godot-renderer.md`.

The scripts have no `class_name`: Godot finds those names only through a list that the editor makes.

## Tests

    godot --headless --path renderer/godot --script tests/run.gd
    cd rust && GRETA_GODOT=<the program> cargo test -p greta-avatar --test godot -- --ignored

The first needs only Godot. The second runs the first too, compares the bones that Godot holds with those it was told,
for Camille and Lena, and lips with voice. That is quiet, and then Godot plays about 4 % too slowly; with the name of a
driver in `GRETA_GODOT_SOUND` (`CoreAudio`, `WASAPI`, `PulseAudio`) she is heard, and all of the sound is checked.

Options for checks, after `--`: `--port <n>`, `--body` (begins with the whole body), `--log <file>` (a line of JSON for
each picture: Greta's time, where each sound is, all bones), `--pictures <folder> --at 12,40` (saves these frames, counted from the first
that comes, as PNG, then ends).
