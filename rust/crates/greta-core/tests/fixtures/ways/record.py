"""Records what Greta's own classes do for the ways in of the MODIFF_VQ configuration (step 9 of the Rust port).

Compiles WaysProbe.java and ../body/BodyProbe.java against the compiled jars (`ant -f build-all.xml`; JDK 8 in
JAVA_HOME) and runs them from bin/, one JVM per part. README.md says what the parts are and how the files read. Never
edit the output by hand: record again and say why in the commit message. Stdlib only.

    JAVA_HOME=<JDK 8> uv run python rust/crates/greta-core/tests/fixtures/ways/record.py [part…]
"""

from __future__ import annotations

import os
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[5]
BIN = REPO / "bin"
CLASSPATH = os.pathsep.join(["Common/Lib/Internal/*", "Common/Lib/External/*"])
NODS = "Examples/DemoEN/backchannel"
WORDS = "Examples/DemoFR/backchannel/verbal_backchannel"
INTO_FRAME = "@13"  # as ../body/record.py


def sessions() -> dict[str, list[tuple[str, str, str, str]]]:
    """{session: [(name, when, FML file, mode)]}, as the lines of BodyProbe's LIST."""

    def nod(name: str, when: str) -> tuple[str, str, str, str]:
        return name, when, f"{NODS}/{name}.xml", "blend"

    return {
        "nods": [
            nod("woz_nod_short", INTO_FRAME),
            nod("woz_nod_long", INTO_FRAME),
            nod("woz_nod_long_twice", INTO_FRAME),
            nod("woz_nod_long", INTO_FRAME),
            nod("woz_nod_short", "+0.6"),
        ],
        "turnshift": [
            ("wave", INTO_FRAME, str(HERE / "wave.xml"), "blend"),
            ("silence", "+1", str(HERE / "silence.xml"), "halt"),
            ("wave", "+0.5", str(HERE / "wave.xml"), "append"),
        ],
    }


def documents() -> list[str]:
    """What the turn manager plays, relative to bin/."""
    nods = [f"{NODS}/woz_nod_{which}.xml" for which in ("short", "long", "long_twice")]
    words = sorted((BIN / WORDS).glob("*/*.xml"))
    return nods + [path.relative_to(BIN).as_posix() for path in words]


def blocks_with_hands(keyframes: Path) -> int:
    """How many requests of a session move a hand."""
    requests = keyframes.read_text(encoding="utf-8").split("request ")
    return sum("\nhand\t" in request for request in requests)


def record(chosen: list[str]) -> None:
    java_home = os.environ.get("JAVA_HOME")
    if not java_home:
        sys.exit("set JAVA_HOME to a JDK 8")
    with tempfile.TemporaryDirectory() as folder:
        tmp = Path(folder)
        sources = [
            str(HERE / "WaysProbe.java"),
            str(HERE.parent / "body" / "BodyProbe.java"),
        ]
        compiler = [
            f"{java_home}/bin/javac",
            "-encoding",
            "UTF-8",
            "-cp",
            CLASSPATH,
            "-d",
            str(tmp),
        ]
        subprocess.run([*compiler, *sources], cwd=BIN, check=True)

        def probe(*args: str) -> None:
            java = [
                f"{java_home}/bin/java",
                "-cp",
                f"{tmp}{os.pathsep}{CLASSPATH}",
                "WaysProbe",
            ]
            run = subprocess.run(
                [*java, *args],
                check=False,
                cwd=BIN,
                capture_output=True,
                text=True,
                timeout=600,
            )
            if run.returncode:
                sys.exit(f"WaysProbe {args[0]}: {run.stderr[-2000:]}")

        def listed(lines: list[str]) -> str:
            (tmp / "list").write_text(
                "".join(f"{line}\n" for line in lines), encoding="utf-8"
            )
            return str(tmp / "list")

        parts = {
            name: lambda name=name, requests=requests: probe(
                "session",
                listed(["\t".join(request) for request in requests]),
                str(HERE / name),
                "1",
            )
            for name, requests in sessions().items()
        }
        parts["documents"] = lambda: probe(
            "documents", listed(documents()), str(HERE / "documents.tsv")
        )
        unknown = set(chosen) - set(parts)
        if unknown:
            sys.exit(f"no such part: {', '.join(sorted(unknown))}")
        for name, run in parts.items():
            if not chosen or name in chosen:
                run()
                print(name)
        if not chosen or "turnshift" in chosen:
            waves = blocks_with_hands(HERE / "turnshift.kf")
            if waves != 2:
                sys.exit(
                    f"{waves} of 2 waves: the planner left a gesture out, by chance; record again"
                )


if __name__ == "__main__":
    record(sys.argv[1:])
