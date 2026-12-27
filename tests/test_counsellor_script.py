"""bin/Common/Data/LLM/MICounselorRL/MICounselorIncrementalDA.py: what is left of an answer that the user interrupts.

The real script runs in a copy of its folder. Only what needs the network or PyTorch is replaced: the language model's
service, whose words wait for a file that the test makes, and the policy that chooses her act.
"""
from __future__ import annotations

import json
import queue
import shutil
import socket
import subprocess
import sys
import threading
import time
from pathlib import Path

import pytest

FOLDER = Path(__file__).resolve().parents[1] / "bin" / "Common" / "Data" / "LLM" / "MICounselorRL"
REAL = ["MICounselorIncrementalDA.py", "client_behavior_inference.py", "therapist_behavior_inference.py",
        "utils_mistral_online.py"]
STAND_INS = {
    "api_key.txt": "none",
    "openai.py": "OpenAI = None\n",
    "tqdm.py": "tqdm = None\n",
    "deep_translator.py": "GoogleTranslator = None\n",
    "pandas.py": '''
import csv
class read_csv:
    def __init__(self, path): self.rows = list(csv.DictReader(open(path, encoding="utf-8")))
    def iterrows(self): return enumerate(self.rows)
''',
    "RL_client.py": '''
class RL_client:
    def set_type(self, type): pass
    def update_therapist_text(self, text): pass
    def correct_therapist_text(self, text): pass
''',
    "mistralai/__init__.py": "",
    "mistralai/client.py": '''
import json, os, time
from types import SimpleNamespace as Some
def words():
    yield from ["I", " see", ".", " And"]
    while not os.path.exists("rest of the answer"): time.sleep(0.005)
    yield from [" now", "?"]
class Stream:
    def __init__(self): self.words = words()
    def __iter__(self): return (Some(data=Some(choices=[Some(delta=Some(content=word))])) for word in self.words)
    def close(self): self.words = iter(())
class Mistral:
    def __init__(self, api_key, server_url=None): self.chat = self
    def stream(self, model, messages):
        with open("prompts asked", "a") as file: file.write(json.dumps(messages) + "\\n")
        return Stream()
    def complete(self, model, messages): return Some(choices=[Some(message=Some(content="Changing"))])
''',
}


def free_port() -> int:
    with socket.socket() as s:
        s.bind(("localhost", 0))
        return s.getsockname()[1]


class Script:
    """The running script: what the core sends to it and hears from it."""

    def __init__(self, folder: Path):
        self.folder = folder
        for name in REAL:
            shutil.copy(FOLDER / name, folder)
        shutil.copytree(FOLDER / "prompts", folder / "prompts")
        (folder / "logs").mkdir()
        for name, text in STAND_INS.items():
            (folder / name).parent.mkdir(exist_ok=True)
            (folder / name).write_text(text, encoding="utf-8")
        main = folder / REAL[0]
        text = main.read_text("utf-8")
        for port in (5555, 5556, 50202):
            text = text.replace(f"DA_Server(port={port})", f"DA_Server(port={free_port()})")
        main.write_text(text, encoding="utf-8")
        with socket.create_server(("localhost", 0)) as server:
            server.settimeout(20)
            self.process = subprocess.Popen(
                [sys.executable, "-u", main, str(server.getsockname()[1])], cwd=folder, stdout=subprocess.PIPE,
                stderr=(folder / "errors.txt").open("w"), encoding="utf-8")
            self.core = server.accept()[0]
        self.lines: queue.Queue[str] = queue.Queue()
        threading.Thread(target=lambda: [self.lines.put(line.rstrip("\n")) for line in self.process.stdout],
                         daemon=True).start()

    def ask(self) -> None:
        fields = ["Online", "EN", "Baseline", "Open", "Drinking", "I will drink less.", ""]
        self.core.sendall(("#SEP#".join(fields) + "\n").encode("iso-8859-1"))

    def interrupt(self, heard: str) -> None:
        self.core.sendall(f"INTERRUPTED#SEP#{heard}\n".encode("iso-8859-1"))

    def says(self, seconds: float = 10.0) -> str:
        """The next line that is not empty."""
        while True:
            try:
                line = self.lines.get(timeout=seconds)
            except queue.Empty:
                pytest.fail(f"the script says nothing; its errors: {(self.folder / 'errors.txt').read_text()}")
            if line:
                return line

    def finishes_the_answer(self) -> None:
        (self.folder / "rest of the answer").touch()

    def log(self) -> str:
        return "".join(log.read_text("utf-8") for log in (self.folder / "logs").iterdir())

    def last_prompt(self) -> list[tuple[str, str]]:
        """Who said what in the last request for an answer, after the instructions."""
        lines = (self.folder / "prompts asked").read_text("utf-8").splitlines()
        return [(message["role"], message["content"]) for message in json.loads(lines[-1])[1:]]

    def stop(self) -> None:
        self.core.close()
        self.process.kill()
        self.process.wait()


@pytest.fixture
def script(tmp_path):
    running = Script(tmp_path)
    yield running
    running.stop()


def test_an_interrupted_answer_is_written_no_further(script):
    script.ask()
    assert script.says() == "START:I see."
    script.interrupt("I see.")
    time.sleep(0.2)  # it reads this while it waits for the next word
    script.finishes_the_answer()
    assert script.says() == "STOP"
    script.ask()
    assert [script.says(), script.says(), script.says()] == ["START:I see.", " And now?", "STOP"]
    user = ("user", "I will drink less.")
    assert script.last_prompt() == [user, ("assistant", "I see."), user]
    assert "\nInterrupted, heard: I see.\n" in script.log()


@pytest.mark.parametrize("heard", ["I see.", ""])
def test_it_remembers_only_what_was_heard_of_an_answer(script, heard):
    script.finishes_the_answer()
    script.interrupt("")  # as when it was started again: there is nothing to forget
    script.ask()
    assert [script.says(), script.says(), script.says()] == ["START:I see.", " And now?", "STOP"]
    script.interrupt(heard)
    script.ask()
    assert script.says() == "START:I see."
    user = ("user", "I will drink less.")
    assert script.last_prompt() == [user, *([("assistant", heard)] if heard else []), user]
