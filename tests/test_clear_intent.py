"""bin/Common/Data/LLM/MICounselorRL/clear_intent.py: the category that a language model has begun to say."""
from __future__ import annotations

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "bin" / "Common" / "Data" / "LLM" / "MICounselorRL"))
from clear_intent import clear_intent  # noqa: E402

ENGLISH = ["Sharing personal information or Describe past event", "Changing unhealthy behavior in the future",
           "Sharing negative feeling or emotion", "Sharing positive feeling or emotion", "Backchannel", "unknown"]
FRENCH = ["Modifier les comportements malsains à l'avenir", "Compréhension ou nouvelle perspective", "inconnu"]


def read(categories: list[str], *said: str) -> tuple[str, list[str]]:
    """The category found, and what was not read any more."""
    pieces = iter(said)
    return clear_intent(pieces, categories), list(pieces)


def test_the_rest_of_a_clear_category_is_not_waited_for():
    assert read(ENGLISH, "Chang", "ing", " unhealthy") == (
        "Changing unhealthy behavior in the future", ["ing", " unhealthy"])


def test_categories_that_begin_alike_are_told_apart():
    assert read(ENGLISH, "Sharing", " p", "ositive", " feeling") == (
        "Sharing positive feeling or emotion", [" feeling"])


def test_one_letter_is_not_yet_a_category():
    """Else `Catégorie` would be `Compréhension` after its first letter."""
    assert read(FRENCH, "C", "atégorie", " : ", "Modifier") == ("Catégorie : Modifier", [])


def test_signs_and_capitals_do_not_matter():
    assert read(ENGLISH, "[", "back", "channel", "]") == ("Backchannel", ["channel", "]"])
