# Contract: Ogre Player (the agent's picture)

Status: reviewed (2026-12-23, by the maintainer)
Source: `auxiliary/OgrePlayer/src/greta/auxiliary/player/ogre/` (`A/` below: its folder `agent/`; `AA`:
`A/autodesk/AutodeskAgent.java`), jar `OgrePlayer.jar`; Modular module `Ogre Player`
Used by supported configs: MODIFF_VQ. The Unity player of `minimal-visual` shows the same characters with a mapping of
its own (`docs/evaluation-unity.md`); it is not in this repository and not described here.
Replacement: `godot-renderer.md`.

## Role

The last module: it reads the agent's current face and body frame, turns them into positions of the character's bones,
draws the character and plays the sound. Nothing in Greta waits for it.

## Inputs

| From | Mechanism | Format | Notes |
|---|---|---|---|
| MPEG4 Animatable | a thread per agent asks for the current frames every 5 ms (`A/MPEG4Agent.java:111`, `:121`) | FAP frame (70 columns), BAP frame (296 columns), as in `tests/golden/` | the current frame keeps the last value of every channel (`mpeg4-animatable-bap.md`, "The current frame") |
| MPEG4 Animatable | its audio node | PCM | heard from the head's place in the scene |
| Files | `bin/Player/Data/agentList.xml`, `media/` | Ogre mesh 1.40, skeleton 1.10, JPEG | the character's `ASPECT` (`lena`, `camille`, …) names the agent |

## Outputs

The window and the loudspeaker. Besides:

- the head's place and direction, for the sound and the scene (`A/MPEG4Agent.java:202-214`);
- the head's rotation for the Furhat robot, on the topic `greta.furhat.Rotation` (`:82`). Not ported (Q15).

## The characters

Ten characters have the type `autodesk`, Camille with two more outfits; the others (`greta`, `poppy`, `spike`,
`prudence`, `obadiah`) are older, made of parts, with faces moved point by point, and are used by no supported
configuration.

Read with a throwaway parser on 2026-12-23:

| | alice, camille, emma, laura | eddy, jack, john, lena, tom | franck |
|---|---|---|---|
| Vertices | 37,251 to 39,969 | 32,319 to 32,531 | 60,738 |
| Triangles | 69,040 to 71,488 | 59,644 | 85,916 |
| Bones | 144, the same names | 144, the same names | 91 |
| Roll bones in arms and legs | yes | yes | none |
| Bones for a vertex | 1 to 4 | 1 to 4 | 1 to 4 |
| Pictures | skin and clothes, hair (2048 × 2048) | one | two |

- **The face has no shapes to blend: 20 bones move it.** All ten characters have all of them.
- They stand in a T, 1.7 m high, Y up, in metres, looking along +Z.
- Two of the parts are the glassy front of the eyes (`_Eye_trans`), transparent.
- The lengths in the files are wrong in places: a submesh says less than it holds, a bone leaves out its name. A reader
  goes by the kinds of the blocks, not by the lengths.

## Before the first frame

The arms go down (`AA:200-216`): shoulders by π/20, upper arms by π/2 − π/20, about the Y axis of the bone's parent
frame, and the first thumb bone by −33°, 20° and 15° about Z, Y and X. What a frame says is added to this pose.

## The body: `A/autodesk/BapMapper.java`

A bone's rotation is `P⁻¹ · R · P · Q`: `P` the parent's rotation in the whole figure before the first frame, `Q` the
bone's own then, `R` the joint's from the frame. So the angles are about the axes of the room, not of the bone.
`R = Rz · Ry · Rx`, without the turns a joint does not have; the BAP value / 100,000 in radians.

Where joints are multiplied into one, the product goes back into three BAP values: its angles X, Y, Z in radians
(`getEulerAngleXYZ`) × 100,000, cut to whole numbers toward zero (`BAP.java:56`).

| Bones | Joints | Remark |
|---|---|---|
| Hips | HumanoidRoot | its place moves the whole agent, value / 1000 in metres (`A/MPEG4Agent.java:128-130`) |
| Spine, 1, 2, 3, 4, Neck, Neck1, Head | vl5, vl3, vl1, vt12, vt6, vc7, vc5, skullbase | the joints between two of them are multiplied into the upper one, the lowest first (`ConcatenateJoints.java`); sacroiliac is left out |
| SpineV, Spine1V, Spine2V | vl5, vl3, vl1, each of the three angles × −0.5 | they keep the volume of the waist |
| Shoulder, Arm, ForeArm, Hand | sternoclavicular, shoulder with acromioclavicular, elbow, wrist | |
| UpLeg, Leg, Foot, ToeBase | hip, knee, ankle, midtarsal | subtalar is left out |
| fingers | thumb 1–3, index 0–3, middle 1–3, ring 1–3, pinky 0–3 | |
| ArmRoll, UpLegRoll | half of the turn about Y of shoulder and hip | taken from the main bone, their parent (`:240-287`) |
| ForeArmRoll | three quarters of the wrist's turn about Y | taken from the hand, its child |
| LegRoll | nothing | known bug 2 |

A roll bone lies between two main bones, so what it takes over changes the skin of the upper arm, thigh and forearm, not
where the next bone points. The turn about Y is the first of three in the order Y, X, Z.

## The face: `A/autodesk/FapMapper.java`

Distances of the resting face give the scale (`AA:72-103`): `es` between the eyes, `ens` eyes to nostrils, `mw` between
the corners of the mouth, `mns` mouth to nostrils. A value of 1024 moves a bone by one of them, in the frame of the
bone's parent:

| Bones | FAPs | Movement for 1024 |
|---|---|---|
| UpperLid, LowerLid | close_t, close_b | the distance between the two lids |
| BrowInner | raise_i; squeeze | `ens` up; `es` inwards and `es`/2 forwards |
| BrowOuter; Cheek | raise_o; lift | `ens` up (the brow also `es`/4 back); `ens` up |
| LipCorner | stretch_o, raise_o | `mw` outwards, `mns` up |
| LipUpper, LipLower | lower_t_lip_o or raise_b_lip_o, push, stretch_o | `mns`, `mns` forwards, `mw`/4 outwards |
| Jaw | thrust | `mns` forwards |
| Nostrils | stretch_nose, the larger of those that are set | size 1 + value · `ens` / 32, / 256, / 512 along X, Y, Z |

Rotations: the eyes by value / 100,000 rad, yaw after pitch; the jaw by 0.0008 rad a unit, open and shift; the lip
bones by 0.0008 rad a unit of the inner-lip FAPs.

Not moved by anything: the tongue (its bones TongueF and TongueR are there), the ears, puffed cheeks, the chin, the
middle of the brows, `head_pitch`, `head_yaw` and `head_roll` (the head moves by the body's joints).

## Scene

Camera of the MODIFF_VQ configuration: at (0.0106, 1.5946, 0.70), straight ahead, 30° high (`Camera.java:65`): a head
and shoulders. Grey (0.5, 0.5, 0.5) behind. The wrinkles of the forehead are switched off (`bin/Greta.ini:62`).

Lights of the default environment (`bin/Environments/Empty.xml`): from all sides (0.7, 0.6, 0.5); lamps at
(−200, 200, 200) with 0.4, at (200, 1.5, 200) with 0.7, at (0, 500, −1500) with 0.2 and at (0, 1.5, 1) with 0.1. The
skin takes half of the first and 0.8 of the lamps, and does not shine; both sides of a triangle are drawn
(`Shaders/Basic/base.material`). The Java sets no way of drawing shadows. The glass of the eyes adds a grey of 0.14 and
its shine, exponent 127 (the same file, `base/alpha/eye`; read from the script, not seen).

## Timing and threads

No clock of its own: what is current when it draws is on the screen, in steps of 40 ms, however often it draws.

## State, side effects, randomness

The last pose. No draw, no file.

## Observed by

**Nothing** in Java. No test looks at the picture; the frames that reach it are in `tests/golden/`.
Its native libraries are here for Windows and for Linux on Intel (Ogre 1.9), none for macOS, so its picture cannot be
seen on the maintainer's Mac.

What the files and the tables above give was tried on 2026-12-23 with a throwaway drawing program: frames of
`05-geste-iconique`, `06-emotion-joie` and `07-emotion-tristesse` on Camille and Lena. The raised hand, the smile, the
open mouth and the sad brows look right.

The same day `AutodeskAgent`, `BapMapper`, `FapMapper` and `MPEG4Agent` ran **unchanged** on macOS, with stand-ins for
the native classes that they use. For Camille and Lena, four FML of `tests/golden/` and a sweep over every FAP and BAP,
a second implementation written from the tables above agrees with Java: rotations within 7e-6, places and sizes within
1.2e-7. What is left is the cut to whole BAP values.

## Known bugs

1. With only the right nostril's FAP set, the nose does not move: its value is read and dropped
   (`A/autodesk/FapMapper.java:251`). In `tests/golden/` both are set together or neither is (1,508 frames).
2. The roll bone of the lower leg is meant to take half of the ankle's twist (`AA:243`), but the ankle has two turns,
   and for two turns the roll bone is left out without a word (`AA:376-377`). The foot takes the whole twist.
3. The inner brow is moved in every frame, even when neither of its FAPs is set (`TwoDOF`,
   `A/autodesk/FapMapper.java:203`); the others only when they are. With the current frame, whose channels keep their
   values, there is no difference to see.
4. The eyes go where they are told, also where no eye can go. For `15-regard` ("Look over there, on your left") the
   Realizer turns both by 70° (FAP 23 and 24 at 121,500, in `tests/golden/`) and leaves them there: only the white is to
   be seen. **Not kept by the port** (the maintainer's decision, 2026-12-23): an eyeball turns by 45° at most, to the
   side and up or down together, and still in the direction it is told (`figure/face.rs`, `EYE_LIMIT`). Up to 45° the
   bones are Java's. What the core publishes is not changed: FAP 23 to 26 stay as Java sends them, and as
   `tests/golden/` has them.

## Open questions / unverified

- **Where the characters come from and who may pass them on.** Files and materials say "Autodesk", so probably
  Autodesk's Character Generator; the repository holds no licence for them. They have been public in it since
  2018-05-25.
- Whether the picture of Unity, with its own mapping, differs from Ogre's.
