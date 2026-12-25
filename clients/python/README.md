# greta-client

Python client for Greta over ActiveMQ/STOMP: send an FML, get back the face (FAP), body (BAP) and audio Greta produces, be told when the speech starts and ends, stop it. Choice of the bridge: `docs/choix-pont.md`.

## Install

Python is managed with [uv](https://docs.astral.sh/uv/) only (no `pip install`). From the repository root:

```
uv sync          # creates .venv with the client, numpy and pytest (≈ 3 s)
```

## Greta side

Greta must run a config with the ActiveMQ modules (embedded broker, Cancelable FML Receiver, BML Callbacks Sender, FAP/BAP/audio senders):

```
run minimal-headless-activemq    # no rendering
run minimal-visual-activemq      # with Unity (gretaUnity in Play mode)
./run.sh minimal-headless-activemq   # Linux (WSL2 too): the demo and the tests work the same
```

Without an Azure key or network, start Greta with `GRETA_TTS_REPLAY=tests/tts`: the test FML then speak from recordings (other sentences give no audio). See `BUILD.md`, "Replayed TTS".

The broker listens on `localhost:61613` (STOMP) and `61616` (OpenWire). Wait for the AzureTTS worker to be ready (≈ 20 s after launch) before the first FML.

## Demo

```
uv run python -m greta_client.demo                          # bin/Examples/DemoEN/1-Welcome.xml
uv run python -m greta_client.demo tests/fml/04-geste-battement.xml --wav out.wav
uv run python -m greta_client.demo --stop-after 1.5         # stop Camille after 1.5 s
```

It prints the start and end events, the number of frames and the audio received.

To watch the test FML one by one in Unity: `uv run python tests/play.py` (see its docstring).

## API

```python
import asyncio
from greta_client import GretaClient, read_fml

async def main():
    async with GretaClient() as greta:            # host="localhost", port=61613
        greta.on_speech_start(lambda e: print("start", e.request_id))
        greta.on_speech_end(lambda e: print(e.type, e.request_id))   # "end" or "stopped"

        async def show_frames():
            async for f in greta.frames():         # Frame: kind "fap"/"bap", request_id, frame, t, mask, values
                ...

        task = asyncio.create_task(show_frames())
        rid = await greta.speak(read_fml("tests/fml/01-salutation.xml"))
        event = await greta.wait(rid, timeout=60)  # keep a timeout: TTS can hang
        task.cancel()

asyncio.run(main())
```

| Call | What it does |
|---|---|
| `await greta.speak(fml, request_id=None)` | Sends the FML (string), returns the request id (`gc-…`, or the one given). The id is written into the root element. |
| `await greta.stop(request_id=None)` | Stops one request, or every request still running. Face, body and audio stop; Camille goes back to rest. Returns the ids cancelled. |
| `await greta.wait(request_id, timeout=30)` | Waits for `end`, `stopped`, `dead` (stopped before it started) or `revoked`, returns a `SpeechEvent(request_id, type, t)`. |
| `await greta.propose(fml, request_id=None)` | Has a sentence made ahead, a unit, and says nothing yet. Returns its id. This and the next three are for `greta-core`; Java Greta does not answer. |
| `await greta.ready(request_id, timeout=30)` | Waits until the unit is made (`ready`), or never will be (`dead`, `revoked`). |
| `await greta.play(request_id)` | Says the unit after those played before it. It need not be ready yet. |
| `await greta.revoke(request_id)` | Takes back a unit whose turn has not come, without a trace. One that is about to start goes on: only `stop` ends it. |
| `on_speech_start(cb)`, `on_speech_end(cb)` | Callbacks (plain or `async` functions) with a `SpeechEvent`. |
| `on_event(cb)` | The same for every event of every request, `ready`, `revoked` and `dead` too. |
| `greta.frames()` | Async iterator of `Frame`. `mask` and `values` are numpy arrays indexed by the MPEG-4 parameter number (index 0 unused). `t` is on the Greta clock, 25 frames per second. |
| `greta.audio()` | Async iterator of `Audio(request_id, pcm, sample_rate, channels, sample_width, big_endian, start)`. One per speech; `start` is when Greta plays it. |
| `greta.dropped` | `{"frames": n, "audio": n}`: items thrown away because a reader was too slow (a warning is logged on the first one). |
| `read_fml(path)` | Reads an FML file as text (UTF-8). |
| `plain_fml(text, language)` | The FML of a sentence without gestures, for a text generator. `language`: `"french"` or `"english"`. |

Each iterator gets every item from the moment it starts; a slow reader loses the oldest items (counted in `dropped`) instead of slowing Greta down.

### Changing what comes next

```python
plan = [await greta.propose(fml) for fml in sentences]
for rid in plan:
    await greta.play(rid)
...                                         # the user frowns during the first sentence
for rid in plan[1:]:
    await greta.revoke(rid)                 # never heard; the first sentence goes on
await greta.play(await greta.propose(another))
```

More about units: [rust/README.md](../../rust/README.md).

### Several answers, several characters

A `Director` has several **writers** answer at once, has their sentences made ahead, and says one of the answers. The others are taken
back, and nobody hears them. A writer is any text generator: an `async` function that yields FML, sentence by sentence. It writes for
one character, so the **rule** that picks an answer also decides who speaks. An experiment changes the writers or the rule, and nothing
else. For `greta-core` only.

```python
import asyncio
from greta_client import Director, GretaClient, plain_fml, preferred, someone_else

async def model(prompt):                       # a language model, sentence by sentence
    async for sentence in ask_the_model(prompt):
        yield plain_fml(sentence, "french")

async def script(prompt):                      # stands in when the model is late or fails
    yield plain_fml("Je vous écoute.", "french")

async def main():
    async with GretaClient(port=61613) as camille, GretaClient(port=61614) as laura:
        with open("session.jsonl", "a", encoding="utf-8") as log:
            director = Director({"camille": camille, "laura": laura}, rule=someone_else(preferred), patience=1.5, log=log)
            director.add_writer("model", model, agent="camille")
            director.add_writer("script", script, agent="laura")
            turn = await director.answer("Bonjour")      # as soon as an answer is picked
            await turn.written()                         # the next one can be made while this one is said
            turn = await director.answer("Et vous ?")
            await turn.stop()                            # the user interrupts: what has not begun is left out
            await turn.over()
            print(turn.said.agent, turn.heard)           # what the user did hear

asyncio.run(main())
```

| Rule | Which answer is said |
|---|---|
| `preferred` (default) | That of the first writer, once it is ready |
| `fastest` | The first that is ready |
| `best(score)` | That with the highest `score(candidate, turn)`, once all are written; `score` may be `async`, to ask a model |
| `someone_else(rule)` | What `rule` picks among the characters that did not speak last |
| your own | `rule(candidates, turn)`, plain or `async`. It is asked again whenever something of the answers changes, and returns one of them, or `None` as long as it is too early to say |

- When the rule has not decided after `patience` seconds, the first answer that is ready is said, in the order of the writers. If none is,
  the first that comes. `turn.said` is `None` when all writers fail.
- A turn begins when the one before has ended, `pause` seconds later if another character speaks. What a character does while it listens
  (a nod, "oui") needs no turn: send it with its own client.
- `turn.stop()` lets the sentence that has begun go on to its end. `turn.stop(now=True)` cuts it, and takes back everything that was
  made ahead for the same character, also for later turns: ask for the next answer after it, not before.
- `log` gets a line of JSON for each prompt, sentence proposed, answer picked (by whom, and after how long) and event, with the time. It
  contains **all texts**, so treat it like a recording of the user.
- What nobody hears is paid for too: the writers of the other answers, and the voice of what they had written until one was picked.

## Notes

- Greta handles FML one after the other: a second `speak` waits for the first one to be prepared.
- A `<laugh>` alone ends without audio or animation: the minimal configs have no laugh synthesizer (its recorded data is not in the repository).
- Topics (`DEFAULT_TOPICS` in `client.py`): `greta.input.FML`, `greta.input.cancel`, `greta.input.propose`, `greta.input.play`, `greta.input.revoke`, `semaine.data.synthesis.lowlevel.video.FAP`, `BAP`, `audio`, `greta.output.feedback.BML`.

## Tests

```
uv run pytest                 # client unit tests, no Greta needed
uv run pytest tests/          # reference tests, need Greta (see BUILD.md)
uv run pytest tests/test_scene.py   # two characters, starts two greta-core itself
```
