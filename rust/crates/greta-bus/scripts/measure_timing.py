"""Measure the stage-1 observables of a running Greta: per request, feedback start/end times and the audio.

Basis of the stage-1 acceptance of the Rust core (docs/rust-port/contracts/behavior-realizer-timing.md).

    GRETA_TTS_REPLAY=tests/tts rust/target/debug/greta-launcher --wait minimal-headless-activemq &
    uv run python rust/crates/greta-bus/scripts/measure_timing.py --passes 3 --out <file.tsv>

Plays every tests/fml/*.xml, in name order, --passes times, with the reference timings (wait for end, stopped or
dead up to 60 s, settle 0.5 s, pause 1.5 s), over raw STOMP 1.2 (stdlib) so that every feedback type is seen.
Writes one TSV row per request: pass, fml, request id, feedback types in order, start and end feedback times (ms,
Greta's clock), audio "start at" (s) and audio bytes. Prints the spread of end - start per FML.
"""
from __future__ import annotations

import argparse
import socket
import sys
import time
import uuid
from pathlib import Path

REPO = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(REPO / "clients" / "python"))
from greta_client.messages import read_fml, set_fml_id  # noqa: E402

FEEDBACK = "/topic/greta.output.feedback.BML"
AUDIO = "/topic/audio"


class Stomp:
    def __init__(self, host: str, port: int) -> None:
        self.sock = socket.create_connection((host, port), timeout=0.5)
        self.buf = b""
        self.send("CONNECT", [("accept-version", "1.2"), ("host", host), ("heart-beat", "0,0")])
        if self.read(5.0) is None:
            sys.exit("no CONNECTED frame")
        for i, dest in enumerate((FEEDBACK, AUDIO)):
            self.send("SUBSCRIBE", [("id", f"m{i}"), ("destination", dest), ("ack", "auto")])

    def send(self, command: str, headers: list[tuple[str, str]], body: bytes = b"") -> None:
        head = command + "\n" + "".join(f"{k}:{v}\n" for k, v in headers) + "\n"
        self.sock.sendall(head.encode() + body + b"\0")

    def read(self, seconds: float):
        """(headers, body) of the next frame, or None after `seconds`. Honours content-length."""
        deadline = time.monotonic() + seconds
        while True:
            while self.buf[:1] == b"\n":
                self.buf = self.buf[1:]
            end = self.buf.find(b"\n\n")
            if end >= 0:
                lines = self.buf[:end].decode("utf-8", "replace").split("\n")
                headers = dict(line.split(":", 1) for line in lines[1:])
                start = end + 2
                stop = start + int(headers["content-length"]) if "content-length" in headers else self.buf.find(b"\0", start)
                if stop >= 0 and len(self.buf) > stop:
                    body, self.buf = self.buf[start:stop], self.buf[stop + 1:]
                    return headers, body
            if time.monotonic() > deadline:
                return None
            try:
                chunk = self.sock.recv(65536)
            except socket.timeout:
                continue
            if not chunk:
                sys.exit("broker closed the connection")
            self.buf += chunk


def play(bus: Stomp, fml: str, rid: str) -> dict:
    bus.send("SEND", [("destination", "/topic/greta.input.FML"), ("content-id", rid)], set_fml_id(fml, rid).encode())
    row = {"types": [], "start": "", "end": "", "audio_start": "", "audio_bytes": 0}

    def take(seconds: float, until_end: bool) -> None:
        deadline = time.monotonic() + seconds
        while time.monotonic() < deadline:
            frame = bus.read(deadline - time.monotonic())
            if frame is None:
                return
            h, body = frame
            if h.get("destination") == FEEDBACK and h.get("feedback-id") == rid:
                kind = h.get("feedback-type", "")
                row["types"].append(kind)
                if kind == "start":
                    row["start"] = h.get("feedback-time", "")
                if kind in ("end", "stopped", "dead"):
                    row["end"] = h.get("feedback-time", "")
                    if until_end:
                        return
            elif h.get("destination") == AUDIO and h.get("content-id", "").split("_")[0] == rid:
                row["audio_start"] = row["audio_start"] or h.get("start at", "")
                row["audio_bytes"] += len(body)

    take(60.0, True)
    take(0.5, False)  # settle, as tests/reference.py
    take(1.5, False)  # pause, as tests/test_reference.py
    return row


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--passes", type=int, default=3)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--host", default="localhost")
    parser.add_argument("--port", type=int, default=61613)
    args = parser.parse_args()
    files = sorted((REPO / "tests" / "fml").glob("*.xml"))
    bus = Stomp(args.host, args.port)
    rows = []
    for p in range(1, args.passes + 1):
        for path in files:
            rid = "mt" + uuid.uuid4().hex[:12]
            r = play(bus, read_fml(path), rid)
            rows.append((p, path.stem, rid, r))
            print(f"pass {p} {path.stem:24} {','.join(r['types']) or '-':16} start {r['start']:>8} end {r['end']:>8}")
    with args.out.open("w", encoding="utf-8") as f:
        f.write("pass\tfml\trequest_id\tfeedback\tstart_ms\tend_ms\taudio_start_s\taudio_bytes\n")
        for p, name, rid, r in rows:
            f.write(f"{p}\t{name}\t{rid}\t{','.join(r['types'])}\t{r['start']}\t{r['end']}\t{r['audio_start']}\t{r['audio_bytes']}\n")
    print("\nend - start (ms) per FML, and its spread:")
    for path in files:
        d = [int(r["end"]) - int(r["start"]) for _, n, _, r in rows if n == path.stem and r["start"] and r["end"]]
        print(f"  {path.stem:24} {d} spread {max(d) - min(d) if d else '-'}")


if __name__ == "__main__":
    main()
