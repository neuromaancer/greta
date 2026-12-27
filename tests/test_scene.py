"""Two characters that take turns, on two real greta-core: which answer is said, and who speaks (greta_client.director).

Needs a built greta-core, else it is skipped; with GRETA_CORE, the path of the program, a missing one is an error:
    cargo build --release --manifest-path rust/Cargo.toml -p greta-core
    uv run pytest tests/test_scene.py
The voices are played from tests/tts, so it needs no service. It uses free ports, beside any Greta that runs.
"""
from __future__ import annotations

import asyncio
import os
import re
import subprocess
import sys
import time
from pathlib import Path

import pytest

from greta_client import Director, GretaClient, read_fml, someone_else

HERE = Path(__file__).resolve().parent
BUILT = HERE.parent / "rust" / "target" / "release" / ("greta-core.exe" if sys.platform == "win32" else "greta-core")
CORE = Path(os.environ.get("GRETA_CORE", BUILT)).resolve()
PATIENCE_S = 60

if "GRETA_CORE" in os.environ and not CORE.is_file():
    raise RuntimeError(f"no greta-core at {CORE}")

pytestmark = pytest.mark.skipif(not CORE.is_file(), reason="greta-core is not built")


class Character:
    """A greta-core of its own, and what it was heard to say: (request id, start, end) in seconds on the clock of the scene."""

    def __init__(self, name: str, time_zero: int):
        env = {k: v for k, v in os.environ.items() if not k.startswith("GRETA_TTS")} | {"GRETA_TTS_REPLAY": "tests/tts"}
        command = [CORE, "--port", "0", "--time-zero", str(time_zero), "--character", f"Common/Data/characters/{name}.ini"]
        self.process = subprocess.Popen(command, cwd=HERE.parent, env=env, stdout=subprocess.PIPE, text=True)
        self.sounds = []

    def port(self) -> int:
        for line in self.process.stdout:
            if ready := re.search(r"ready on \S+:(\d+)", line):
                return int(ready[1])
        raise RuntimeError("greta-core ended")

    async def listen(self, client: GretaClient) -> None:
        async for audio in client.audio():
            self.sounds.append((audio.request_id, audio.start, audio.start + audio.duration))


def writer(*names: str):
    """Answers with sentences of tests/fml, whatever it is asked: only those are recorded."""
    async def write(prompt):
        for name in names:
            yield read_fml(HERE / "fml" / f"{name}.xml")
    return write


async def take_turns(characters: dict[str, Character]):
    ports = {name: character.port() for name, character in characters.items()}
    async with GretaClient("127.0.0.1", ports["a"]) as a, GretaClient("127.0.0.1", ports["b"]) as b:
        clients = {"a": a, "b": b}
        listening = [asyncio.create_task(characters[name].listen(client)) for name, client in clients.items()]

        def in_order(candidates, turn):
            return candidates[0] if candidates[0].ready else None
        director = Director(clients, rule=someone_else(in_order), patience=PATIENCE_S)
        director.add_writer("a greets", writer("01-salutation", "02-phrase-neutre"), agent="a")
        director.add_writer("a nods", writer("16-hochement"), agent="a")
        director.add_writer("b greets", writer("01-salutation"), agent="b")
        turns = []
        for prompt in range(3):
            turns.append(await director.answer(prompt))
            # The next one is made while this one is said.
            await turns[-1].written()
        await turns[-1].over()
        await asyncio.sleep(0.2)
        for task in listening:
            task.cancel()
    return turns


def test_two_characters_take_turns():
    time_zero = int(time.time() * 1000)
    characters = {}
    try:
        for name, who in (("a", "Camille"), ("b", "Laura")):
            characters[name] = Character(who, time_zero)
        turns = asyncio.run(asyncio.wait_for(take_turns(characters), PATIENCE_S))
    finally:
        for character in characters.values():
            character.process.kill()
            character.process.communicate()

    assert [turn.said.writer for turn in turns] == ["a greets", "b greets", "a greets"]
    assert [[unit.state for unit in turn.said.units] for turn in turns] == [["end", "end"], ["end"], ["end", "end"]]
    dropped = [unit for turn in turns for c in turn.candidates if c is not turn.said for unit in c.units]
    assert len(dropped) == 2 + 3 + 2 and all(unit.state == "revoked" for unit in dropped)

    sounds = [(name, *sound) for name, character in characters.items() for sound in character.sounds]
    sounds.sort(key=lambda sound: sound[2])
    assert [name for name, *_ in sounds] == ["a", "a", "b", "a", "a"]
    assert [unit for _, unit, *_ in sounds] == [unit.id for turn in turns for unit in turn.said.units]
    silences = [after[2] - before[3] for before, after in zip(sounds, sounds[1:])]
    print("silences between the sentences:", [round(s, 2) for s in silences])
    # Not at once, and not long after each other, although each has a program of its own.
    assert all(-0.01 <= silence < 1.5 for silence in silences)
    now = time.time() - time_zero / 1000
    assert 0 < sounds[0][2] < sounds[-1][3] < now
