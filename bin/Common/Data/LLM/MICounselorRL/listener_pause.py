"""Gives the models that listen on the script's ports time to take in what it sent."""
import time


def pause_for(server, seconds: float = 2.0, wait=time.sleep) -> None:
    """Waits only if a program is connected to `server`, a `DA_Server`: else an answer would come later for nobody."""
    if server.client_socket is not None:
        wait(seconds)
