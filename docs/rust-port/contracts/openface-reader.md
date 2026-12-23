# Contract: OpenFace2 Output Stream Reader (what the MODIFF_VQ configuration uses of it)

Status: reviewed (2026-12-23, by the maintainer; every proposal accepted)
Source: `auxiliary/OpenFaceFix/src/greta/auxiliary/openface2/`: `OpenFaceOutputStreamZeroMQReader.java` (`Z` below),
`OpenFaceOutputStreamAbstractReader.java` (`A`), `util/OpenFaceFrame.java` (`O`), window
`gui/OpenFaceOutputStreamReader.java` (`W`); Modular module `bin/Modular.xml:1000`.
Used by supported configs: MODIFF_VQ.

## Role

Reads what OpenFace sees of the user's face and **passes it on to the Python models**. The module can also make face and
body frames of it (mimicry), but in this configuration none of its outputs is connected. So only the passing on is
described and ported.

## Inputs

| From | Mechanism | Format |
|---|---|---|
| OpenFace (a modified one that publishes) | ZeroMQ, a `SUB` socket connected to `tcp://localhost:5000`, all topics (`Z:118-131`); host and port are parameters of the configuration | text messages |

- `HEADER:<names>`, separated by commas: which column is what (`Z:183-185`, `Z:202-208`).
- `DATA:<values>`: one frame (`Z:180-182`). Columns are found by name (`O:287-300`): frame, face id, timestamp,
  confidence, success, two gaze vectors, gaze angles, head position and rotation, then every `AUxx_r` (0 to 5).
- Anything else is logged and dropped (`Z:186-188`).

## Outputs

| To | Mechanism | Format |
|---|---|---|
| a Python model | TCP; Greta **connects** to `localhost:5963`, once, when "SamVap" is ticked (`W:985-988`, `O:377-390`) | one line per frame |

28 numbers separated by commas (`O:433-467`): the timestamp; 17 action units **divided by 5**, in the order of their
names (1, 2, 4, 5, 6, 7, 9, 10, 12, 14, 15, 17, 20, 23, 25, 26, 45); the two gaze angles; x and y of the first gaze
vector; head rotation x, y, z; head position x, y, z. Numbers as Java writes a `double`; both models read them with
`float()` (`RealTimePipeVQ.py:415`, `RealTimeGreta.py:757`), so the port has to give the same numbers, not the same
text.

Captured (2026-12-22, made-up input, AU 1 = 0.25, AU 2 = 0.5, …):

> `0.4,0.05,0.1,0.15,0.2,0.25,0.3,0.35,0.4,0.45,0.5,0.55,0.6,0.65,0.7,0.75,0.8,0.85,0.05,4.0E-5,0.11,0.12,0.1,0.2,0.3,10.5,20.25,600.0`

A frame that OpenFace marks as not successful is passed on as well (seen).

## Parameters

| Name | Where set | Default | Effect |
|---|---|---|---|
| `zeroMQHost`, `zeroMQPort` | the configuration | `localhost`, 5000 | |
| Connect | window | off | opens the ZeroMQ socket |
| Perform | window (`W:1157`) | off | **without it nothing is read, so nothing is passed on** (`A:150-151`) |
| SamVap | window | off | connects to 5963 |

## Timing and threads

One thread looks for a message every 10 ms and handles it at once (`Z:154-160`): one line out for each `DATA` in. After
more than 8 empty looks it makes an empty frame for the mimicry (`Z:196-198`); nothing is passed on for it.

## State, side effects, randomness

The columns of the last header. No random draw. The window starts other programs (`W:995-1012`), see below.

## Observed by

Nothing in `tests/golden`. Recorded from Java by a script, messages → lines passed on: `openface` of
`rust/crates/greta-core/tests/fixtures/ways/`.

## Known bugs, and what the port does (proposed)

| # | Bug | The port |
|---|---|---|
| 1 | **One target only**, while two models want the features (`modiff-vq-config.md`, "The ports") | **fixed**: any number of targets, `host:port` each |
| 2 | One attempt to connect: a model that is not listening yet never gets anything. Seen: refused, then nothing | **fixed**: tries again every 2 s, as the model does towards Greta (`bin/Common/Data/MODIFFVQ/Deps.py:211-219`) |
| 3 | When the model leaves, the passing on ends for good. Seen: after 2 lines | **fixed**: the same |
| 4 | `DATA` before the first `HEADER` cannot be read | the message is dropped, with one line on the output |

**Not ported**: action units and head movements made from OpenFace (mimicry), the CSV reader, OSC, the older MODIFF on
ports 5560 and 50150 (`W:878-974`), and the start of `bat_run_modiff_vq.bat`.

## Dependency

ZeroMQ. On 2026-12-22 `cargo search` and `cargo info` give `zeromq` 0.7.0 (written in Rust, MIT, wants Rust 1.89) and
`zmq` 0.10.0 (a binding to the C library, MIT or Apache-2.0). Taken: `zeromq`, no C library to install.
Checked on 2026-12-23: last release 2026-10-27, last change 2026-12-08, no open fault that matters to a subscriber. A
publisher made with libzmq (`pyzmq`), as OpenFace's is: read, and found again after it was closed for 3 s.

## Rust core: result (2026-12-23)

`ways/openface.rs` gives the 28 numbers of Java for the 50 recorded frames, equal as numbers (`tests/ways_openface.rs`).
From a libzmq publisher at 25 frames a second to a model: in order, without a gap, 0.6 ms later in the middle and 1.5 ms
at most.

- A message that cannot be read (no header yet, too few values, `nan`) is skipped, with one line on the output until
  the next header. In Java a value that is no number ends the reading for good.
- A column that OpenFace does not send is 0, as in Java.
- For a model that reads too slowly 64 lines wait, beside those that the system holds for the connection; then the
  oldest ones are lost. The others get theirs in time.
- What was gone before the core connected is lost, as in Java: 6 frames of a publisher that was there already.

## Open questions / unverified

- No OpenFace on this machine: the messages above are read from Java's parser, not captured from OpenFace. A recording
  of a minute from the maintainer's setup would settle it (`../step-9-by-hand.md`, 1).
