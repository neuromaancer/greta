# Bone fixtures: what Greta's own classes make of FAP and BAP

`AutodeskAgent`, `BapMapper`, `FapMapper` and `MPEG4Agent` of the Ogre Player, compiled **unchanged**, run without Ogre
by `BoneProbe.java`: a FAP and a BAP frame → the bones of the character. `standins/` has what they need of Ogre's native
classes (vectors, quaternions, bones, in single precision like Ogre's) and does nothing where the real ones draw. No
port, no window. Never edited by hand; record again and say why in the commit message:

    JAVA_HOME=<JDK 8> uv run python rust/crates/greta-avatar/tests/fixtures/bones/record.py

Recorded 2026-12-23 on macOS (arm64) with Corretto 1.8.0_514 and the jars built on 2026-12-20. Recording twice gives
identical files. The result on Linux and Windows is **unverified**.

## Frames

Each on an agent of its own, so nothing is left from the one before, unless told otherwise. Camille and Lena have all of
them (633), the other seven characters only the first three of `random`.

| Frames | Content |
|---|---|
| `<fml>-<number>` | five of each of the 16 FML of `tests/golden/`, at a tenth, three tenths, … of its length: the current frame at that number, so every channel keeps its last value |
| `alone-f<n>+`, `alone-f<n>-`, `alone-b<n>+`, … | each FAP (1 to 69) and each BAP (1 to 186) by itself, one way and the other; also those that move nothing |
| `random-<i>` | 20 frames with every channel at random, far beyond what a body can do |
| `kept-<i>` | every fourth frame of 05, with only what that frame sets, one after the other on **one** agent: what one sets stays for the next |

## `<character>.bones`

Text, LF. `start` begins the bones that Java has turned before the first frame, compared with Ogre's file. Then for
each frame `frame <name>` with its channels, `f<FAP>=<value>` and `b<BAP>=<value>`; `agent <x> <y> <z>`, the place of the
whole figure in metres; and the bones that are no longer as at the start.

A line of a bone is its name and what has changed by more than a millionth, relative to its parent: `r <x> <y> <z> <w>`
(rotation), `p <x> <y> <z>` (place), `s <x> <y> <z>` (size). What has not changed is not listed, so there is no copy of
a skeleton here. Numbers as Java's `Float.toString` writes them.

Frames `alone-f62+` and `alone-f62-` show a bug of Java: only the right nostril is set, and the nose does not move
(`docs/rust-port/contracts/ogre-player.md`, known bug 1). The port repairs it.

## `files.tsv`

What `ogre.py`, a second reader of Ogre's files, reads from each character: a line `<character> bones <count>` with the
sums over parents (−1 for none), rotations, places and sizes; then a line for each part of the mesh: material, vertices,
triangles, and the sums over the triangles' vertices, places, normals, picture coordinates, and for each vertex
Σ (bone + 1) × weight. In every sum the value number `k` counts `k mod 97 + 1` times, so a change of the order shows.
