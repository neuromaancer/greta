# Step 9: what only the maintainer can check

`greta-core` replaces the Java of the MODIFF_VQ configuration (`contracts/modiff-vq-config.md`). Everything that could
run without a key, a camera, a microphone or a model that is missing from the repository has been checked. What is left
is here: one program at a time, then all together. Each point says what to run, what must be seen, and which contract to
read when something else is seen. How each option works is in `BUILD.md`, "The configuration MODIFF_VQ without Java".

## Before you begin

**Three programs write what they hear or see into this repository, which is public, and git ignores none of it.** Look
at `git status` afterwards, and do not commit it:

- the counsellor writes each conversation into `bin/Common/Data/LLM/MICounselorRL/logs/`;
- `RealTimeGreta.py` records the user's voice as WAV files unless told otherwise, into `--record_dir`, by default
  `C:/Users/<somebody>/Documents/`; on macOS and Linux that is a folder `C:` beside the script. Give it a folder outside
  the repository, and `--record_csv_only` to keep no sound;
- `RealTimePipeVQ.py`, ended with Ctrl+C, writes `output_therapist_aus.csv` into the folder where it was started.

While DeepGram listens, the user's voice goes to its service; what the user says goes to the language model's.

What all of them need:

- the core: `cargo build --release --manifest-path rust/Cargo.toml -p greta-core`;
- a voice for sentences nobody has recorded: the key of Azure in `bin/Common/Data/AzureTTS/SPEECH_KEY.txt` (`BUILD.md`,
  "AzureTTS"). Without it the core says so and does not start. For 1 and 2, which say nothing,
  `GRETA_TTS_REPLAY=tests/tts` is enough;
- no other Greta: port 61613 must be free;
- something to watch with: the window (`BUILD.md`, "The agent in a window"; `--character lena`), or numbers. In a second
  terminal, once the core is ready:

  ```
  uv run python rust/crates/greta-core/scripts/watch_core.py --seconds 60
  ```

  A line a second: the frames of face and body, 25 each while they move, and how many parameters changed; and a line for
  each sound. `--wav <folder>` keeps the sounds, to be listened to. `--ask` sends a command, for 4 and 5.

The commands are for macOS and Linux, from the root of the repository. On Windows the core is
`rust\target\release\greta-core.exe`, and a variable is set first: `$env:GRETA_COUNSELLOR = "...\python.exe"`.

`LENA` below stands for `--character Common/Data/characters/Lena.ini`.

## 1. OpenFace

OpenFace publishes on port 5000. On macOS the system holds that port (AirPlay Receiver): use another one.

```
GRETA_TTS_REPLAY=tests/tts rust/target/release/greta-core LENA --openface
```

- [ ] The core says `OpenFace: waiting for localhost:5000`, and `OpenFace: connected` once OpenFace runs. In this order,
  because OpenFace may name its columns only once.
- [ ] No line `a message was skipped`. If there is one, it says why: `contracts/openface-reader.md`.
- [ ] **A minute of its messages for the fixtures.** Those of the tests are made up from Java's parser, none was
  captured from OpenFace. This writes them down, one per line:

  ```
  uv run --with pyzmq python - > openface-minute.txt <<'END'
  import time, zmq
  socket = zmq.Context().socket(zmq.SUB)
  socket.setsockopt(zmq.SUBSCRIBE, b"")
  socket.connect("tcp://localhost:5000")
  end = time.time() + 60
  while time.time() < end:
      if socket.poll(1000):
          print(socket.recv_string())
  END
  ```

  Start it before OpenFace, or the line `HEADER:` is missing. The numbers describe somebody's face: only with their
  consent, and it is your decision whether they go into the repository.

## 2. The listening face, MODIFF_VQ

```
GRETA_TTS_REPLAY=tests/tts rust/target/release/greta-core LENA --openface --modiff-vq
```

Then, in the environment of `bin/Common/Data/MODIFFVQ/env/greta_modiff_vqvae.yml`, in `bin/Common/Data/MODIFFVQ`:

```
python RealTimePipeVQ.py
```

- [ ] The core says `MODIFF_VQ: connected` and `OpenFace: passed on to localhost:5963`; the model says
  `[Input] Greta connected`.
- [ ] `watch_core.py`: 25 frames of face a second, none left out, parameters that move; no frames of the body.
- [ ] No line `a line was skipped`: `contracts/modiff-vq.md`.
- [ ] The model stopped and started again: the core says `the connection has ended`, then `connected`, and the face
  moves again. In Java it did not.
- [ ] Are all 17 action units wanted, as they are now? The experiment's boxes are not written down anywhere; `--units`
  takes a list.

## 3. The turn manager, Sam VAP

Its checkpoint is not in the repository. Start the core first: the model tries to connect once.

```
rust/target/release/greta-core LENA --openface --turn-manager
```

Then, in its environment, in `bin/Common/Data/TurnManagement`, with the options of `run_RealTimeGreta.bat` and:

```
python RealTimeGreta.py --checkpoint <file> <the options of the .bat> --record_csv_only --record_dir <elsewhere>
```

- [ ] The core says `turn manager: connected` and `OpenFace: passed on to localhost:5963`.
- [ ] Speak for a minute: requests `woz-nod-short`, `woz-nod-long`, `woz-nod-long-twice`, `continuer-…` and
  `assessment-…` start, and `watch_core.py` shows the body moving and the sound of each "oui".
- [ ] The model goes on after its first word: it waits for the core's `ok` after each.
- [ ] No line `not a word of this model`: `contracts/turn-management-model.md`.

## 4. The counsellor

In `bin/Common/Data/LLM/MICounselorRL`: `init_env.bat` makes the environment `greta_mistral`, `api_key.txt` holds the
key.

```
GRETA_COUNSELLOR=<...>/envs/greta_mistral/bin/python rust/target/release/greta-core LENA --counsellor
uv run python rust/crates/greta-core/scripts/watch_core.py --ask start --wav /tmp/greta
uv run python rust/crates/greta-core/scripts/watch_core.py --ask "send Je voudrais boire moins." --wav /tmp/greta
```

- [ ] The core says `counsellor: connected`, then `counsellor: asked to start`.
- [ ] Sounds `fml-mistral-midSentence-…` one after the other, in the order of the text, none twice; then `start` and
  `end` of `fml-endSentence-…`. Listen to them: whole sentences, in French, with their accents.
- [ ] The answer to the second command is about what was said.
- [ ] Nothing that is meant for the programmer is spoken, such as an error message: `contracts/mi-counselor.md`.

## 5. DeepGram

In `bin/Common/Data/DeepASR/DeepGram`: `init_env.bat` makes the environment `greta_deepgram`, `api_key.txt` holds the
key. First the microphone, in the same environment, in `bin/Common/Data/microphone`: `python mic_server.py`.

```
GRETA_COUNSELLOR=<...> GRETA_DEEPGRAM=<...>/envs/greta_deepgram/bin/python \
  rust/target/release/greta-core LENA --counsellor --deepgram
uv run python rust/crates/greta-core/scripts/watch_core.py --ask listen
```

- [ ] The core says `DeepGram: listens: what the microphone hears goes to the service`. Say a sentence: `listens no
  more`, then `counsellor: asked "<your sentence>"`, with its accents, and the answer.
- [ ] Again with `--listen-automatically`: after each answer she listens by herself, and never to her own voice.
- [ ] **A known fault of the script, not of the core**: in the second round, a sentence with a pause in it arrives with
  its first part twice, in the third round three times (`contracts/deepgram.md`, bug 9). Do you hear it in the answers?

## 6. Everything together

MODIFF_VQ and Sam VAP both listen on port 5963: start the first with `python RealTimePipeVQ.py --greta_in_port 5964`.

```
GRETA_COUNSELLOR=<...> GRETA_DEEPGRAM=<...> rust/target/release/greta-core LENA \
  --openface --pass-on localhost:5963 --pass-on localhost:5964 --modiff-vq --turn-manager \
  --counsellor --deepgram --listen-automatically --microsaccades
```

- [ ] Five minutes of conversation. `watch_core.py --seconds 300`: 25 frames of face in every second, nothing left out,
  nothing `AGAIN`. (The body may lose a single frame now and then: 1 request in 200, as in Java.)
- [ ] A `turnShift` of Sam VAP silences her. The sentences that the counsellor writes after that are still spoken, as in
  Java: is that what the experiment needs (`contracts/turn-management-model.md`, question 1)?

With programs that stand for all of these, a minute of it holds on macOS: `contracts/modiff-vq-config.md`, "Result".

## When you are done

Tell what was seen for each box, with the output of the core for those that failed. What holds then loses its
**unverified** in the contracts.
