"""bin/Common/Data/LLM/MICounselorRL/listener_pause.py: the pause for the models that listen on the script's ports."""
from __future__ import annotations

import socket
import sys
import time
from pathlib import Path
from types import SimpleNamespace

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "bin" / "Common" / "Data" / "LLM" / "MICounselorRL"))
import listener_pause  # noqa: E402


def seconds_of(client: socket.socket | None) -> float:
    """How long the pause lasts for a port of the script where `client` is connected."""
    before = time.perf_counter()
    listener_pause.pause_for(SimpleNamespace(client_socket=client), 0.2)
    return time.perf_counter() - before


def test_a_model_that_listens_gets_its_time():
    ours, theirs = socket.socketpair()
    with ours, theirs:
        assert seconds_of(ours) >= 0.19


def test_nobody_listens_so_the_answer_does_not_wait():
    assert seconds_of(None) < 0.1
