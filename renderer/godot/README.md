# Godot renderer (not started)

Thin GDScript client for Godot 4 that receives Greta's FAP/BAP frames and audio over a local WebSocket from the
Rust bridge in `rust/crates/greta-bus`, and plays them on a glTF character. It replaces the Unity/Thrift renderer
on Windows, Linux and macOS. No godot-rust.

Nothing is here until `docs/rust-port/plan.md` is approved (step 5 of the plan); the Godot version is pinned
when that step starts.
