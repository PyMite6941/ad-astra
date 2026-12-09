# Controls

Every key below is a **default**. To change one, open **Settings** (F10, or ⚙ in Navigate), click the key next to an action, then press the new key. Hold Ctrl or Shift while pressing to make a combination; Esc cancels. Settings warns if two actions share a key. The **Help** window (F1) always shows your current bindings.

## Mouse

| Input | Default layout: *Left orbit · Right pan* | Roblox layout: *Right orbit · Middle pan* |
|---|---|---|
| Scroll | zoom | zoom |
| Left drag | orbit (in the builder: drag handles) | in the builder: drag handles |
| Right drag | pan | orbit |
| Middle drag | — | pan |
| Left click | select a part / object label | same |

Zoom **multiplies** the distance; it doesn't step a fixed amount. So one scroll notch is the same relative change at 2 m from a habitat as at 30 AU from the Sun.

## Fine and fast

Hold **Shift** for fine control (×0.2) and **Alt** for fast (×4). This applies to the mouse and to the keys below. Both factors can be changed in Settings.

## Keys

### Windows
| Key | Action |
|---|---|
| G | structure diagram |
| M | materials editor |
| F6 | export / import |
| F10 | settings |
| F1 | help |

### Camera
| Key | Action |
|---|---|
| W / S | pan forward / back |
| A / D | pan left / right |
| E / Q | move up / down |
| ← → ↑ ↓ | orbit |
| = / - | zoom in / out (hold) |
| F | focus on the selection |
| Home | reset the camera for this view |

Pan speed scales with distance, so it feels the same close up and far away.

### Simulation and display
| Key | Action |
|---|---|
| Space | pause / run |
| . / , | time warp faster / slower (1×, 10×, … 1M×) |
| O | orbit lines on/off |
| L | labels on/off |

### Builder
| Key | Action |
|---|---|
| 1 / 2 / 3 / 4 | Select / Move / Scale / Rotate tool |
| R | turn the part 90° about the vertical axis |
| T | tip the part 90° about X |
| B | drop the part onto what's below it |
| Ctrl+M | mirror copy across the centre line |
| Ctrl+D | duplicate |
| Delete | delete |
| Ctrl+Z / Ctrl+Y | undo / redo |

Keys don't fire while you're typing in a text box.

## Navigate panel

Bottom centre:
- the camera distance, in m, km or AU
- a **zoom slider** that spans the whole range in one drag
- ➕/➖ (×2 zoom), **Focus**, **Reset**
- buttons for Settings, the Diagram, Materials and Export / import

## Other settings

- **Speeds:** zoom, pan and orbit speed.
- **Smoothness:** how much camera movement glides.
- **Invert scroll zoom.**
- **Reset everything to defaults.**

Everything saves straight away to `settings.json`. In a source build it is in the project folder; an installed Windows copy keeps it under `%LOCALAPPDATA%\Ad Astra`. The file is plain JSON and can be edited by hand. To take your bindings to another computer, tick **Settings** when you export (F6).
