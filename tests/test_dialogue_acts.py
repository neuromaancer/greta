"""bin/Common/Data/LLM/MICounselorRL/dialogue_acts.py: the line that tells the core the act of an answer."""
from __future__ import annotations

import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "bin" / "Common" / "Data" / "LLM" / "MICounselorRL"))
import dialogue_acts  # noqa: E402


def test_the_core_hears_the_act(monkeypatch, capsys):
    monkeypatch.setenv("GRETA_DIALOGUE_ACTS", "1")
    dialogue_acts.announce("Give Solution")
    assert capsys.readouterr().out == "ACT:Give Solution\n"


@pytest.mark.parametrize("value", [None, "", "0"])
def test_java_hears_nothing_new(value, monkeypatch, capsys):
    """Java speaks every line that it does not know."""
    monkeypatch.delenv("GRETA_DIALOGUE_ACTS", raising=False)
    if value is not None:
        monkeypatch.setenv("GRETA_DIALOGUE_ACTS", value)
    dialogue_acts.announce("Give Solution")
    assert capsys.readouterr().out == ""
