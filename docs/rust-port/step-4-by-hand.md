# Step 4: what only a computer with CereProc can check

`greta-core` speaks with CereProc (`contracts/cereproc.md`). It was made on a Mac, where there is no library of
CereProc, and compared with Java on a pretend engine. What is left needs Windows, with the 64-bit library that is in
the repository. **The licences of the voices end on 2027-01-10.**

Needed: Rust (`x86_64-pc-windows-msvc`), Git Bash, JDK 8 in `JAVA_HOME`, the compiled jars (`ant -f build-all.xml`), and
the folders of the voices archive in `bin/Common/Data/CereProc/` (`fr-FR-Suzanne`, ...), which git does not see. All
commands in Git Bash, in the checkout.

## 1. She speaks

```
GRETA_TTS=cereproc cargo run --release --manifest-path rust/Cargo.toml -p greta-core
uv run python tests/play.py 01                       # in another terminal
```

- [ ] The first says `greta-core ready on ...: speech from CereProc's cerevoice_Suzanne_48k_standard`. If it ends with
  "CereProc's library calls JNI function <number>": please send the number. The library then wants something of Java
  that the crate does not have yet (`rust/crates/greta-tts-cereproc-sys/src/java.rs`).
- [ ] The same without `GRETA_TTS`: with the library and the voice there, CereProc is the default.
- [ ] With the window (`BUILD.md`, "The agent in a window"): the voice is heard, and the lips go with it.

## 2. The same as Java, on the real engine

First Java's own module, then Rust with the same voice, both on the 27 sentences of the tests:

```
voice="$PWD/bin/Common/Data/CereProc/fr-FR-Suzanne"
export CEREPROC_SDK_DIR="$(cygpath -am bin/Common/Lib/External/cereproc/Win64)"
export CEREPROC_VOICE="$(cygpath -am "$voice/cerevoice_Suzanne_48k_standard.voice")"
export CEREPROC_LICENSE="$(cygpath -am "$voice/Suzanne.lic")"
export GRETA_CEREPROC_JAVA="$(cygpath -am "$TEMP/java.tsv")"
rust/crates/greta-core/tests/fixtures/cereproc/record.sh "$TEMP/java.tsv" "$voice" "$CEREPROC_SDK_DIR/cerevoice_eng.dll"
cargo test --manifest-path rust/Cargo.toml -p greta-core --test cereproc -- --ignored --nocapture
```

- [ ] The test passes: markers, phonemes and audio are Java's. If only the SHA-256 of the audio differs, the engine may
  not say a sentence twice in the same way: run `record.sh` twice, and compare its two files.
- [ ] In `java.tsv` there are other phonemes than `pause`. If not, the engine calls its language something else than
  `fr-FR`, and Java drops its phones too.

`java.tsv` holds no sound, but it comes from a licensed voice, as do recordings with `GRETA_TTS_RECORD`: nothing of it
is to be committed.

## 3. The neural voice

Java never uses it. `CEREPROC_VOICE` names it: `.../cerevoice_Suzanne_24k_cerewave.voice`, with the same licence.

- [ ] Does she speak, and how long does it take until she begins? The notes in the archive say that these voices want
  the library and the jar of the SDK's `/cerevoice_eng/javalib64/` and `/javalib/`, not those in the repository.

## 4. To decide

- [ ] The proprietary DLLs and the jar have been in this public repository since before the port. May they be?
- [ ] The libraries for macOS and Linux: if your licence covers them, they go into
  `bin/Common/Lib/External/cereproc/macOS/libcerevoice_eng.dylib` and `Linux64/libcerevoice_eng.so`, and CereProc speaks
  there too, in Java and in Rust. They have to be the SDK's libraries for Java.
