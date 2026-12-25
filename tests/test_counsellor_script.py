"""bin/Common/Data/LLM/MICounselorRL/MICounselorIncrementalDA.py: what she waits for before she answers.

The real script runs in a copy of its folder. Only what needs the network or PyTorch is replaced: the language model's
service, whose words wait for files that the test makes, and the policy that chooses her act.
"""
from __future__ import annotations

import json
import os
import queue
import shutil
import socket
import struct
import subprocess
import sys
import threading
import time
from pathlib import Path

import pytest

FOLDER = Path(__file__).resolve().parents[1] / "bin" / "Common" / "Data" / "LLM" / "MICounselorRL"
REAL = ["MICounselorIncrementalDA.py", "client_behavior_inference.py", "therapist_behavior_inference.py",
        "clear_intent.py", "dialogue_acts.py", "listener_pause.py", "utils_mistral_online.py"]
INTENT = "Changing unhealthy behavior in the future"
STAND_INS = {
    "api_key.txt": "none",
    "openai.py": '''
import json
from types import SimpleNamespace as Some
from mistralai.client import Stream, words
class OpenAI:
    def __init__(self, base_url, api_key): self.service, self.chat = [base_url, api_key], Some(completions=self)
    def create(self, model, messages, stream=False, extra_body=None):
        with open("requests", "a") as file: file.write(json.dumps(self.service + [model, extra_body]) + "\\n")
        said = Some(content="".join(words(messages))) if not stream else None
        return Some(choices=[Some(message=said)]) if said else Pieces(words(messages))
class Pieces(Stream):
    def __iter__(self): return (event.data for event in super().__iter__())
''',
    "tqdm.py": "tqdm = None\n",
    "deep_translator.py": "GoogleTranslator = None\n",
    "pandas.py": '''
import csv
class read_csv:
    def __init__(self, path): self.rows = list(csv.DictReader(open(path, encoding="utf-8")))
    def iterrows(self): return enumerate(self.rows)
''',
    "RL_client.py": f'''
class RL_client:
    def set_type(self, type): pass
    def update_therapist_text(self, text): pass
    def correct_therapist_text(self, text): pass
    def step(self, question, da): return "Reflection" if da == {INTENT!r} else "Unknown"
''',
    "mistralai/__init__.py": "",
    "mistralai/client.py": '''
import json, os, time
from types import SimpleNamespace as Some
def wait_for(name):
    while not os.path.exists(name): time.sleep(0.005)
def words(messages):
    if "categorize patient's utterance" in messages[-1]["content"]:
        yield "Changing"
        wait_for("rest of the intent")
        yield " unhealthy behavior in the future"
    else:
        yield from ["I", " see", ".", " And"]
        wait_for("rest of the answer")
        yield from [" now", "?"]
class Stream:
    def __init__(self, words): self.words = words
    def __enter__(self): return self
    def __exit__(self, *error): self.close()
    def __iter__(self):
        for word in self.words: yield Some(data=Some(choices=[Some(delta=Some(content=word))]))
    def close(self): self.words = iter(())
class Mistral:
    def __init__(self, api_key, server_url=None): self.chat = self
    def stream(self, model, messages):
        with open("prompts asked", "a") as file: file.write(json.dumps(messages) + "\\n")
        return Stream(words(messages))
    def complete(self, model, messages): return Some(choices=[Some(message=Some(content="".join(words(messages))))])
''',
}


def free_port() -> int:
    with socket.socket() as s:
        s.bind(("localhost", 0))
        return s.getsockname()[1]


def without_a_choice() -> dict[str, str]:
    """The environment, but not the language model that whoever runs the tests has chosen."""
    return {name: value for name, value in os.environ.items() if name != "GRETA_LLM"}


class Script:
    """The running script: what the core sends to it and hears from it."""

    def __init__(self, folder: Path, **environment: str):
        self.folder = folder
        for name in REAL:
            if (FOLDER / name).exists():
                shutil.copy(FOLDER / name, folder)
        shutil.copytree(FOLDER / "prompts", folder / "prompts")
        (folder / "logs").mkdir()
        for name, text in STAND_INS.items():
            (folder / name).parent.mkdir(exist_ok=True)
            (folder / name).write_text(text, encoding="utf-8")
        main = folder / REAL[0]
        text = main.read_text("utf-8")
        self.ports = {port: free_port() for port in (5555, 5556, 50202)}
        for port, free in self.ports.items():
            assert text.count(f"DA_Server(port={port})\n") == 1 + (port != 50202)  # once more in a comment
            text = text.replace(f"DA_Server(port={port})", f"DA_Server(port={free})")
        main.write_text(text, encoding="utf-8")
        with socket.create_server(("localhost", 0)) as server:
            server.settimeout(20)
            self.process = subprocess.Popen(
                [sys.executable, "-u", main, str(server.getsockname()[1])], cwd=folder, stdout=subprocess.PIPE,
                stderr=(folder / "errors.txt").open("w"), encoding="utf-8", env=without_a_choice() | environment)
            self.core = server.accept()[0]
        self.lines: queue.Queue[str] = queue.Queue()
        threading.Thread(target=lambda: [self.lines.put(line.rstrip("\n")) for line in self.process.stdout],
                         daemon=True).start()

    def ask(self, condition: str) -> None:
        fields = ["Online", "EN", condition, "Open", "Drinking", "I will drink less.", ""]
        self.core.sendall(("#SEP#".join(fields) + "\n").encode("iso-8859-1"))

    def interrupt(self, heard: str) -> None:
        self.core.sendall(f"INTERRUPTED#SEP#{heard}\n".encode("iso-8859-1"))

    def says(self, seconds: float = 8.0) -> str:
        """The next line that is not empty."""
        while True:
            try:
                line = self.lines.get(timeout=seconds)
            except queue.Empty:
                pytest.fail(f"the script says nothing; its errors: {(self.folder / 'errors.txt').read_text()}")
            if line:
                return line

    def goes_on(self, what: str) -> None:
        (self.folder / what).touch()

    def log(self) -> str:
        """The conversation's log: written just after the last line."""
        for _ in range(400):
            texts = [log.read_text("utf-8") for log in (self.folder / "logs").iterdir()]
            if texts and "Agent: " in texts[0]:
                return texts[0]
            time.sleep(0.01)
        pytest.fail("no log")

    def last_prompt(self) -> list[tuple[str, str]]:
        """Who said what in the last request for an answer, after the instructions."""
        lines = (self.folder / "prompts asked").read_text("utf-8").splitlines()
        answers = [prompt for prompt in map(json.loads, lines) if prompt[0]["content"].startswith("[INST]")]
        return [(message["role"], message["content"]) for message in answers[-1][1:]]

    def requests(self) -> list[list]:
        """What went to a service with OpenAI's kind of requests: its address, the key, the model, what else."""
        return [json.loads(line) for line in (self.folder / "requests").read_text("utf-8").splitlines()]

    def stop(self) -> None:
        self.core.close()
        self.process.kill()
        self.process.wait()


@pytest.fixture
def script(tmp_path):
    running = Script(tmp_path)
    yield running
    running.stop()


def test_without_the_policy_her_first_sentence_does_not_wait_for_the_intent(script):
    script.ask("Baseline")
    assert script.says() == "START:I see."
    script.goes_on("rest of the intent")
    script.goes_on("rest of the answer")
    assert [script.says(), script.says()] == [" And now?", "STOP"]
    assert f"User: [{INTENT}]I will drink less.\n" in script.log()


def test_without_the_policy_a_listener_hears_the_intent_while_she_answers(script):
    with socket.create_connection(("localhost", script.ports[50202]), timeout=8) as listener:
        script.ask("Baseline")
        assert script.says() == "START:I see."
        script.goes_on("rest of the intent")
        with listener.makefile("rb") as heard:
            for _ in range(5):
                message = json.loads(heard.read(struct.unpack("!I", heard.read(4))[0]))
                if message[0]:
                    break
        assert message == [INTENT, "Baseline", [0, 0, 0, 0]]


def test_the_policy_gets_the_intent_as_soon_as_it_is_clear(script):
    script.ask("RL")
    assert script.says() == "START:I see."
    script.goes_on("rest of the answer")
    assert [script.says(), script.says()] == [" And now?", "STOP"]
    log = script.log()
    assert f"User: [{INTENT}]I will drink less.\n" in log
    assert "Agent: [Reflection]" in log


def test_an_interrupted_answer_is_written_no_further(script):
    script.goes_on("rest of the intent")
    script.ask("Baseline")
    assert script.says() == "START:I see."
    script.interrupt("I see.")
    time.sleep(0.2)  # it reads this while it waits for the next word
    script.goes_on("rest of the answer")
    assert script.says() == "STOP"
    script.ask("Baseline")
    assert [script.says(), script.says(), script.says()] == ["START:I see.", " And now?", "STOP"]
    user = ("user", "I will drink less.")
    assert script.last_prompt() == [user, ("assistant", "I see."), user]
    assert "\nInterrupted, heard: I see.\n" in script.log()


@pytest.mark.parametrize("heard", ["I see.", ""])
def test_it_remembers_only_what_was_heard_of_an_answer(script, heard):
    script.goes_on("rest of the intent")
    script.goes_on("rest of the answer")
    script.interrupt("")  # as when it was started again: there is nothing to forget
    script.ask("Baseline")
    assert [script.says(), script.says(), script.says()] == ["START:I see.", " And now?", "STOP"]
    script.interrupt(heard)
    script.ask("Baseline")
    assert script.says() == "START:I see."
    user = ("user", "I will drink less.")
    assert script.last_prompt() == [user, *([("assistant", heard)] if heard else []), user]


@pytest.mark.parametrize("condition", ["Baseline", "RL"])
def test_groq_has_one_model_for_her_answer_and_one_for_the_intent(tmp_path, condition):
    # Its free limit counts for each model alone, and one turn with a single model is already more than a minute's share.
    (tmp_path / "Groq").mkdir()
    (tmp_path / "Groq" / "api_key.txt").write_text("a key\n", encoding="utf-8")
    (tmp_path / "MICounselorRL").mkdir()
    script = Script(tmp_path / "MICounselorRL", GRETA_LLM="groq")
    try:
        script.goes_on("rest of the intent")
        script.goes_on("rest of the answer")
        script.ask(condition)
        assert [script.says(), script.says(), script.says()] == ["START:I see.", " And now?", "STOP"]
        assert f"User: [{INTENT}]I will drink less.\n" in script.log()
        service = ["https://api.groq.com/openai/v1", "a key"]
        little_thinking = {"reasoning_effort": "low", "include_reasoning": False}
        assert sorted(script.requests()) == [service + ["openai/gpt-oss-120b", little_thinking],
                                             service + ["openai/gpt-oss-20b", little_thinking]]
    finally:
        script.stop()


def test_a_local_server_answers_when_it_is_chosen(tmp_path):
    script = Script(tmp_path, GRETA_LLM="local")
    try:
        script.goes_on("rest of the intent")
        script.goes_on("rest of the answer")
        script.ask("Baseline")
        assert [script.says(), script.says(), script.says()] == ["START:I see.", " And now?", "STOP"]
        script.log()
        assert script.requests() == [["http://localhost:11434/v1", "ollama", "mistral-nemo", None]] * 2
    finally:
        script.stop()


def test_an_unknown_language_model_is_refused_with_the_names_that_there_are(script):
    ended = subprocess.run([sys.executable, "-c", "import utils_mistral_online"], cwd=script.folder, encoding="utf-8",
                           capture_output=True, env=without_a_choice() | {"GRETA_LLM": "grok"}, timeout=20)
    assert ended.returncode != 0
    assert "GRETA_LLM is 'grok': it can be mistral, local, groq" in ended.stderr
