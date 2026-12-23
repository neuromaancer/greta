# Step 5: what only the maintainer can check

The agent in Godot (`contracts/godot-renderer.md`) has been checked on macOS, with a window and without, and in CI on
Linux without one. What is left needs another computer, an ear, or somebody who knows how the agent looked before.
How everything is started: `BUILD.md`, "The agent in a window".

## 1. By eye and ear, on any system

- [ ] `uv run python tests/play.py --auto`, all 16 FML: does she look and move as you remember her from Java's window?
- [ ] Voice and lips belong together. On macOS Godot does not know how long the loudspeaker takes; with a Bluetooth
  headset the voice will be later than with the built-in one. Is that bearable?
- [ ] Ctrl+C in `play.py` while she speaks: the voice ends at once.
- [ ] The key B, there and back; the window made larger and smaller: she keeps her proportions.
- [ ] End the core with Ctrl+C and start it again while the window is open: the window waits, then goes on by itself.
  The same with `greta-avatar`, and with the window.

## 2. Windows

Godot is `Godot_v4.8-stable_win64.exe`, in `Godot_v4.8-stable_win64.exe.zip` on the release's page. In PowerShell:

```
cargo run --release --manifest-path rust/Cargo.toml -p greta-avatar -- convert camille
$env:GRETA_TTS_REPLAY = "tests/tts"; cargo run --release --manifest-path rust/Cargo.toml -p greta-core
cargo run --release --manifest-path rust/Cargo.toml -p greta-avatar -- --character camille
.\Godot_v4.8-stable_win64.exe --path renderer/godot
```

- [ ] The window shows Camille, and all of 1 above.
- [ ] The tests, with sound:

  ```
  $env:GRETA_GODOT = "C:\...\Godot_v4.8-stable_win64_console.exe"; $env:GRETA_GODOT_SOUND = "WASAPI"
  cargo test --manifest-path rust/Cargo.toml -p greta-avatar --test godot -- --ignored --nocapture --test-threads=1
  ```

- [ ] The whole chain, about 80 s: `uv run python rust/crates/greta-avatar/scripts/check_window.py`, with the same
  `GRETA_GODOT`, after `cargo build --release --manifest-path rust/Cargo.toml -p greta-core -p greta-avatar`.
- [ ] If you can start the Ogre player there: a photograph of its window beside this one, the same sentence. Is the
  light the same, and her size?

## 3. Linux with a screen

- [ ] The same as on Windows, with `Godot_v4.8-stable_linux.x86_64` and `GRETA_GODOT_SOUND=PulseAudio`.

## 4. To decide

- [ ] **The eyes in 15 (`lookleft`).** Java turns the eyeballs by 70°, further than an eye can go, so that only the
  white is left, and leaves them there (`contracts/ogre-player.md`, known bug 4). The window shows what it is told. It
  can be limited to what an eye can do, about 45°, in one line.
- [ ] **The characters.** Where do they come from, and may they be passed on? Until that is known no `.glb` is
  committed, and everybody makes them with `convert`.
