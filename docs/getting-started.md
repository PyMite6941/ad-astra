# Getting started

## 1. Install

Download it from the [latest release](https://github.com/PyMite6941/ad-astra/releases/latest):

| System | Download | Install | Pin it |
|---|---|---|---|
| **Windows** | `Ad-Astra-Setup.exe` | run it (no admin rights needed) | Start → search Ad Astra → right-click → **Pin to taskbar** |
| **macOS** 11+ | `Ad-Astra-macos.dmg` | open it, drag Ad Astra to Applications | drag it to the Dock, or right-click its Dock icon → Options → **Keep in Dock** |
| **Linux** x64 | `Ad-Astra-linux-x64.tar.gz` | extract it, then run `./install-app.sh` (no root needed) | applications menu → right-click Ad Astra → **Pin** / **Add to favorites** |

- The downloads appear once the first version has been published. Until then, build from source as described below.
- **First start.** The app isn't signed with a paid developer certificate, so the system asks first:
  - Windows: if SmartScreen appears, click **More info → Run anyway**.
  - macOS: try to open it once, then go to System Settings → Privacy & Security → **Open Anyway**.
- **To update,** install the newer download over the old one. Your designs and settings are kept.
- **To uninstall:** Windows Settings → Apps; on macOS, delete the app; on Linux, run `~/.local/opt/ad-astra/install-app.sh --uninstall`.

### Build from source

For building from source, you need Git and Rust (1.85 or newer). On Windows, run the scripts in **Git Bash**. On Linux and macOS, use any terminal.

```
./install.sh
```

This:
- checks Rust is installed and new enough (on Linux/macOS it offers to install it; on Windows it gives the download link, <https://rustup.rs>)
- on Linux, checks the system libraries Bevy needs and prints the install command for your distro
- builds the release version
- adds Ad Astra to your Start menu, `~/Applications` or applications menu, so you can pin it as in the table above (skip this with `--no-shortcut`; undo it with `scripts/shortcut.sh --remove`)

The first build compiles the whole game engine and takes a long time (tens of minutes on a 16 GB laptop). Later builds only recompile what changed.

Add `--test` to also run the test suite.

## 2. Run

```
./run.sh
```

To get the latest version later, run `./update.sh`. It only updates if you have no uncommitted changes, then rebuilds. It never touches your designs, materials, settings or exports.

## 3. The screen

- **Top bar:**
  - views: Solar system, Near a body (Earth, Moon, Mars…), Builder, and Base view when you visit a base
  - the simulation clock, Pause, and time-warp speeds from 1× to 1M×
  - orbit lines and labels on/off, and Help
- **Objects** (left, outside the builder): everything deployed. **follow** puts the camera behind a craft; **visit** opens a base.
- **Navigate** (bottom centre): the camera distance, a zoom slider, Focus, Reset, and buttons for Settings, Diagram, Materials and Export / import.

Scroll to zoom, left-drag to orbit, right-drag to pan. Hold **Shift** for fine control or **Alt** for fast. See [Controls](controls.md) for everything else.

## 4. Build your first base

1. Click **🔧 Builder** in the top bar. Click **New Base** in the Toolbox. You get one 2 m block. Select it (click it) and press **Delete**: the design is now empty.
2. In **Add part**, choose the **Life support** category and click **Habitat module**. In an empty design, a new part goes at the centre, on the ground.
3. The habitat is now selected and **Place** is *On top*. Click **Structure → Regolith berm** to pile radiation shielding on it.
4. Set **Place** to *On the ground*. Now each new part lands on the ground, just past the rest of the design. Add **Power → Solar panel**, then **Power → Battery**, **Life support → CO₂ scrubber**, **Life support → Electrolyzer**, **Storage → Water tank**, **Storage → O₂ tank** and **Storage → N₂ tank**.
5. If you moved something and it now floats, select it and click **Drop down** (key **B**).
6. Look at **Design summary & deploy** (right). Fix anything listed in orange; each warning about one part has a **select** button.
7. Press **G** to open the structure diagram. It shows load paths and each part's factor of safety.
8. Name the design, click **💾 Save**, choose **Moon** and a latitude and longitude, then click **🚀 Deploy**. The app switches to the base view and the base starts running: power, oxygen, food and structure.

## 5. Build your first rocket

1. In the Builder, click **New Spaceship**. Select the block.
2. Click **Propulsion → Propellant tank** (*On top*). Select the tank, set **Place** to *Below*, then click **Propulsion → Engine**: it hangs under the tank.
3. Select the tank again, set **Place** to *On top*, then click **Life support → Crew capsule**. Next, **Structure → Nose cone** on the capsule.
4. Delete the starting block. The Design summary checks that each engine has a propellant tank in the same stage.
5. Choose **Earth**, **On the surface** at latitude 28.5, longitude −80.6, then click **Deploy**. In the Objects list, click **follow**, open the craft and press **Launch to orbit**.

To build more stages, see [Staging in the builder guide](builder.md#stages-rockets).

## Next

- [Tutorial](tutorial.md): a guided tour that flies the demo rocket and adds algae to the Moon base
- [Builder guide](builder.md): every tool and window
- [Running the simulation](simulation.md): flying crafts and reading base panels
- [Materials and sharing](materials-and-sharing.md): your own materials, and moving work between computers
