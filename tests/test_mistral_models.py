"""The scripts in bin/Common/Data ask Mistral's service for models that it still has."""
from __future__ import annotations

import re
from pathlib import Path

DATA = Path(__file__).resolve().parents[1] / "bin" / "Common" / "Data"
# Chat models with a retirement date before 2026-12-24 in the table of https://docs.mistral.ai/models. A request for one
# of them fails, or another model answers it without a word.
RETIRED = re.compile(
    r"""["'](open-(mistral|mixtral|codestral)-[\w-]+|(mistral-(small|medium|large)|ministral-[38]b)-2[345]\d\d)["']""")
STILL_THERE = {"mistral-large-2512", "ministral-3b-2512", "ministral-8b-2512"}


def test_no_script_asks_for_a_retired_model():
    found = [(str(script.relative_to(DATA)), name[1]) for script in sorted(DATA.rglob("*.py"))
             for name in RETIRED.finditer(script.read_text("utf-8", errors="replace")) if name[1] not in STILL_THERE]
    assert found == []
