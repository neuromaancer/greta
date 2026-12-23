"""Tells the program that started the counsellor which dialogue act the next sentences perform."""
import os

GREETING = "Greeting or Closing"


def announce(act: str) -> None:
    """Prints a line for `act`, if GRETA_DIALOGUE_ACTS=1 asks for it: the Java Greta would speak that line."""
    if os.environ.get("GRETA_DIALOGUE_ACTS") == "1":
        print(f"ACT:{act}")
