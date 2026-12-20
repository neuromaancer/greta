# Contract: run.sh / run.bat and the readiness check

Status: reviewed (2026-12-20, by the maintainer)
Source: `run.sh`, `run.bat` (repository root), `tests/wait_greta.py`; the CI's start and stop steps in
`.github/workflows/tests.yml`. Not a Modular module: what `greta-launcher` (plan step 2) replaces.
Observed on 2026-12-20 on macOS 27.3 arm64, Corretto 8u514, commit `ddd991ec` (observation O2 below).

## Role

Start Greta (Modular) with one configuration, from any directory, on the right Java; and, for tests and CI, know
when it is ready to answer. Nothing else: no supervision, no single-instance check, no stop.

## Inputs

| From | Mechanism | Format | Notes |
|---|---|---|---|
| User | first argument | alias, or path to a config | resolved in this order (`run.sh:29-39`, `run.bat:20-28`): `bin/Configurations/Minimal/<arg>.xml`; `bin/<arg>`; `<arg>` as given (made absolute) |
| Environment | `JAVA_HOME` | directory | `$JAVA_HOME/bin/java` (`run.bat`: `java.exe`), else `java` from the `PATH` (`run.sh:42-46`, `run.bat:31-32`) |
| Environment | `PATH` | | `uv` must be there for AzureTTS (`run.sh:55-58`, `run.bat:42-46`) |
| Environment | `GRETA_TTS_REPLAY`, `GRETA_TTS_RECORD` | path | not read by the scripts: inherited by Java, then by the TTS worker, which resolves a relative path against the repository root (`bin/Common/Data/AzureTTS/azuretts_server.py:48-53`) |
| Disk | `bin/Modular.jar` | | must exist (`run.sh:61-64`, `run.bat:49-52`) |

Other arguments are ignored (only `$1` / `%~1` is read).

## Outputs

| Case | Output | Exit code |
|---|---|---|
| No argument | `Usage: ./run.sh <alias> \| ./run.sh <config.xml>`, a blank line, `Available aliases:` and one `  <alias>` per `bin/Configurations/Minimal/*.xml` (O2: 4 aliases) | 1 |
| Unknown configuration | `Unknown configuration: <arg>`, a blank line, then the usage | 1 |
| Java is not 1.8 | `Warning: Greta targets JDK 8. Java in use:` + the version line + `Point JAVA_HOME to a JDK 8 (see BUILD.md).`; **continues** (`run.sh:47-52`) | — |
| No `uv` | `Warning: uv not found on the PATH (AzureTTS will not work). See BUILD.md.`; continues | — |
| No `Modular.jar` | `bin/Modular.jar is missing: compile first with  ant -f build-all.xml` | 1 |
| Otherwise | `Configuration: <absolute path>`, then Greta's own output on stdout/stderr | Java's |

Java is started in `bin/` as `java -Dfile.encoding=UTF-8 -jar Modular.jar <absolute config path>`
(`run.sh:67-68`, `run.bat:55-56`). `run.sh` **`exec`s** Java (the shell process becomes Java); `run.bat` waits for it
and returns its exit code (`run.bat:57`).

**Process tree** (O2): Java, whose child `uv run --project . python -u azuretts_server.py`, whose child is the Python
TTS worker. The worker exits when its stdin closes (`azuretts_server.py` docstring), i.e. when Java exits.

## Readiness (`tests/wait_greta.py`)

1. Wait until TCP `localhost:61613` accepts a connection (every 2 s).
2. Then send `tests/fml/01-salutation.xml` through the Python client, every 5 s after a failure, until a request
   ends with `end` **and** audio > 0.
3. Sleep 2 s ("return to rest"), exit 0. After `--timeout` seconds (default 300) in total: exit 1.

The port alone is not enough: it opens before the modules are ready (its docstring). O2: broker up after 4 s,
ready after 9 s (warm start, replayed TTS); a first launch on a new machine took 73 s (uv builds the worker's
environment), and its first request timed out (60 s) before a second one succeeded.

## Timing, threads, stop

- No supervision: the scripts start one process and stop being involved (`run.sh`) or wait (`run.bat`).
- **Stop** = kill Java. O2: `SIGTERM` stops it in under 1 s with exit code 143, and the worker goes with it (no
  process left, port 61613 free). The broker registers a JVM shutdown hook (`EmbeddedBroker.java:44`).
- CI start (`tests.yml`): Linux `nohup xvfb-run -a ./run.sh minimal-headless-activemq > greta.log 2>&1 &`; Windows
  `Start-Process cmd.exe /c 'run.bat minimal-headless-activemq > greta.log 2>&1'`. CI stop: Windows kills **every**
  `java.exe` of the machine, Linux `pkill -f Modular.jar`.

## State, side effects

- **No single-instance check.** O2: a second `./run.sh minimal-headless-activemq` while one runs keeps running, prints
  nothing about the busy ports on stdout (the broker's error goes to Greta's log window only, `BUILD.md`), and port
  61613 still has one listener, the first instance. `BUILD.md` ("Only one Greta at a time"): every capture is then
  doubled, because the second instance's ActiveMQ modules use the first one's broker (doubling not re-observed in O2).
- Greta writes `bin/output/headless/` (Frame Recorder) and logs; the scripts write nothing.

## Observed by

The CI job (`tests.yml`) and every local reference run start Greta this way; `tests/wait_greta.py` is the
readiness gate of the CI. Nothing tests the scripts themselves.

## Known behaviour to keep in mind

- A wrong Java only warns: Greta then runs on that Java (`BUILD.md`: "a JDK 23 there runs Greta on Java 23").
- `run.bat` and the CI's Windows stop are Windows-only; `run.sh` works on Linux, macOS (O2) and Git Bash.

## What greta-launcher keeps, adds, drops (for review)

**Keeps**: the same argument resolution, Java selection, warnings, `Modular.jar` check, exit code 1 for usage
errors, working directory `bin/`, the same Java command line, environment passed through unchanged, Greta's output on
the launcher's stdout/stderr (or a `--log` file), Java's exit code as its own.

**Adds** (planned in step 2):
1. **Refuses to start** when `localhost:61613` or `localhost:61616` already accepts connections, with a message
   naming the port (exit code 1).
2. `--wait`: the readiness check of `tests/wait_greta.py` (same three stages and defaults), done with `greta-bus`,
   printing how long it took.
3. **Supervision**: `Ctrl+C` / `SIGTERM` to the launcher stops Java (and so its worker) and the launcher exits with
   Java's code; when Java exits by itself, the launcher exits too. Rust modules of later steps are started and stopped
   the same way.

**Drops**: nothing; `run.sh` and `run.bat` stay until you retire them.

## Open questions / unverified

1. Refuse when the Java version is not 1.8, instead of warning? **Decided 2026-12-20: keep the warning.**
2. Refuse on 61616 too, or only on 61613? **Decided 2026-12-20: both.**
3. Windows: does killing Java also end its `uv`/Python children there? Observed only on macOS.
4. If the launcher itself is killed with `SIGKILL` (or its console closed on Windows), Java is left running: no
   portable way to prevent it without OS-specific code. **Accepted 2026-12-20** with the contract.
5. CI (Windows, Linux) needs `tests.yml` to start Greta with the launcher. **Decided 2026-12-20: verify on macOS only
   for now; Windows and Linux stay unverified; `tests.yml` unchanged.**
