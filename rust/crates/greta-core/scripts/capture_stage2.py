"""Capture the body frames of both cores for the same requests, for check_stage2.py.

    GRETA_TTS_REPLAY=tests/tts rust/target/debug/greta-launcher --wait minimal-headless-activemq &
    GRETA_TTS_REPLAY=tests/tts rust/target/release/greta-core &
    uv run python rust/crates/greta-core/scripts/capture_stage2.py --passes 5 --out <folder>

Plays every tests/fml/*.xml (or those of --fml), in name order, --passes times, with the pauses of
tests/test_reference.py. Each request goes to both cores: Greta answers on its own topics, greta-core on the
greta.shadow. ones. <folder>/<pass>/<fml>/ gets
- the Rust core's answer as tests/reference.py captures it (the format of tests/golden/);
- both.npz: for each core the body frames as they came (absolute number, mask, values, arrival in seconds on this
  program's clock), and on the core's own clock the start of its audio (nan without audio) and its end feedback;
- java.txt: Java's frames again, as text for tests/live_draws.rs: the start of the audio, then the messages.
"""
from __future__ import annotations

import argparse
import asyncio
import sys
import time
from pathlib import Path

import numpy as np

REPO = Path(__file__).resolve().parents[4]
sys.path[:0] = [str(REPO / "tests"), str(REPO / "clients" / "python")]
from greta_client import GretaClient, read_fml  # noqa: E402
from greta_client.client import DEFAULT_TOPICS  # noqa: E402
from greta_client.messages import parse_audio, parse_feedback, parse_frames, request_id_of  # noqa: E402

from reference import capture, save  # noqa: E402

PAUSE_S = 1.5  # tests/test_reference.py
OUTPUTS = ("fap", "bap", "audio", "feedback")
SHADOW = {kind: f"greta.shadow.{DEFAULT_TOPICS[kind]}" for kind in OUTPUTS}  # greta_bus::messages::Topics::shadow


class Recorder(GretaClient):
    """A client that also keeps the body, the audio and the feedback of every request, with the time of each message."""

    def __init__(self, **kwargs) -> None:
        super().__init__(**kwargs)
        self.came: list[tuple[float, str, dict, bytes]] = []
        self.last = ""

    def _from_thread(self, fn, *args) -> None:
        now = time.monotonic()  # on the thread that reads the socket
        if fn == self._handle:
            kind = self._kind_by_dest.get(args[0].get("destination", ""), "")
            if kind in ("bap", "audio", "feedback"):
                self.came.append((now, kind, *args))
        super()._from_thread(fn, *args)

    async def speak(self, fml: str, request_id: str | None = None) -> str:
        self.last = await super().speak(fml, request_id)
        return self.last

    def take(self, request_id: str) -> dict[str, np.ndarray]:
        """What came for a request."""
        mine = [(at, kind, headers, body) for at, kind, headers, body in self.came
                if request_id_of(headers.get("content-id", headers.get("feedback-id", ""))) == request_id]
        frames = [(at, frame) for at, kind, _, body in mine if kind == "bap"
                  for frame in parse_frames("bap", body.decode("utf-8"), request_id)]
        starts = [parse_audio(headers, body).start for _, kind, headers, body in mine if kind == "audio"]
        ends = [event.t for event in (parse_feedback(headers) for _, kind, headers, _ in mine if kind == "feedback")
                if event.type != "start"]
        width = frames[0][1].mask.size if frames else 0
        return {
            "arrival": np.array([at for at, _ in frames], np.float64),
            "frame": np.array([f.frame for _, f in frames], np.int32),
            "mask": np.array([f.mask for _, f in frames], bool).reshape(len(frames), width),
            "values": np.array([f.values for _, f in frames], np.int32).reshape(len(frames), width),
            "start": np.array(min(starts, default=np.nan)),
            "end": np.array(min(ends, default=np.nan)),
        }

    def body_text(self, request_id: str) -> str:
        """Its body messages, one after the other."""
        return "".join(body.decode("utf-8") for _, kind, headers, body in self.came
                       if kind == "bap" and request_id_of(headers.get("content-id", "")) == request_id)


async def run(files: list[Path], passes: int, out: Path) -> None:
    async with Recorder() as java, Recorder(topics=SHADOW) as rust:
        for p in range(1, passes + 1):
            for path in files:
                answer = await capture(rust, read_fml(path))
                await asyncio.sleep(PAUSE_S)
                folder = out / str(p) / path.stem
                save(answer, folder, {"fml": path.name})
                sides = {"java": java.take(rust.last), "rust": rust.take(rust.last)}
                np.savez_compressed(folder / "both.npz", **{f"{side}_{name}": array for side, arrays in sides.items()
                                                            for name, array in arrays.items()})
                text = f"{sides['java']['start']}\n{java.body_text(rust.last)}"
                (folder / "java.txt").write_text(text, encoding="utf-8")
                java.came.clear()
                rust.came.clear()
                counts = ", ".join(f"{side} {len(arrays['frame'])}" for side, arrays in sides.items())
                print(f"pass {p} {path.stem:24} {answer.end:8} body frames: {counts}", flush=True)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--passes", type=int, default=5)
    parser.add_argument("--out", type=Path, required=True, help="a folder that does not exist yet")
    parser.add_argument("--fml", nargs="+", metavar="NAME", help="only these files of tests/fml (without .xml)")
    args = parser.parse_args()
    files = sorted((REPO / "tests" / "fml").glob("*.xml"))
    if args.fml:
        unknown = set(args.fml) - {path.stem for path in files}
        if unknown:
            parser.error(f"not in tests/fml: {', '.join(sorted(unknown))}")
        files = [path for path in files if path.stem in args.fml]
    if args.out.exists():
        parser.error(f"{args.out} exists")
    asyncio.run(run(files, args.passes, args.out))


if __name__ == "__main__":
    main()
