# ad-astra

Ad Astra is a solar-system simulation workbench written in Rust. You can:
- design spaceships, satellites and surface bases from parts, choosing the material of each part
- deploy them anywhere in a moving solar system
- watch their physics and life-support simulations run

The look is low-poly and flat-shaded, like the N64 era. The builder works like Roblox Studio.

## Sections

| Section | What it computes |
|---|---|
| **Spaceships** | thrust (pressure-dependent Isp), tank storage (min/max), gravity + third-body pulls, drag, aerodynamic normal force, ground normal force, staging, autopilots |
| **Satellites** | same flight model: station-keeping thrust, gravity, UV dose and degradation, solar power and shadow |
| **Bases** | local gravity, ground normal force and load paths, pressure-vessel tension, buckling, material temperature/UV integrity, electricity (real Sun position), oxygen cycle (processes + optimiser + live sim), farms (yield, water, light, time, space, O₂) |

## Quick start

Try it in your browser at <https://ad-astra-weld.vercel.app> (a **Tutorial** button walks you through it), or install the desktop app.

### Download

From the [latest release](https://github.com/PyMite6941/ad-astra/releases/latest) (once the first version is published):

| System | Download | Install | Pin it |
|---|---|---|---|
| **Windows** | `Ad-Astra-Setup.exe` | run it (no admin rights needed) | Start → search Ad Astra → right-click → **Pin to taskbar** |
| **macOS** 11+ | `Ad-Astra-macos.dmg` | open it, drag Ad Astra to Applications | drag it to the Dock, or right-click its Dock icon → Options → **Keep in Dock** |
| **Linux** x64 | `Ad-Astra-linux-x64.tar.gz` | extract it, then run `./install-app.sh` (no root needed) | applications menu → right-click Ad Astra → **Pin** / **Add to favorites** |

On Windows there is also a portable ZIP. The first-run security prompts are explained in [Getting started](docs/getting-started.md#1-install).

### Build from source

On Windows, use Git Bash. On Linux and macOS, use any terminal.

```
./install.sh      # first time: checks Rust (and Linux libraries), builds, adds the app to your launcher
./run.sh          # start the app
./update.sh       # pull the latest version and rebuild (never touches your designs or settings)
```

The first build takes a long time (it compiles the whole Bevy engine). After that, builds are quick.

## Documentation

| | |
|---|---|
| [Tutorial](docs/tutorial.md) | a 20-minute hands-on tour, in the app or the browser |
| [Getting started](docs/getting-started.md) | install, the screen, and building your first base and rocket |
| [Builder guide](docs/builder.md) | ready-made parts, placement, tools, properties, stages, the structure diagram |
| [Controls](docs/controls.md) | every key and mouse button, and how to rebind them |
| [Materials and sharing](docs/materials-and-sharing.md) | your own materials; moving work between computers |
| [Running the simulation](docs/simulation.md) | time warp, flying crafts, reading the base panels |
| [How it works](docs/HOW-IT-WORKS.md) | every formula, data source and trust level |
| [Development](https://github.com/PyMite6941/ad-astra/blob/main/docs/development.md) | code layout, tests, screenshot mode, adding parts, materials and keys |

## Layout

```
src/sim/        simulation library: every formula, table and test (no graphics)
src/app/        Bevy + egui viewer and builder: draws sim results, edits designs
assets/         planet textures (Solar System Scope, CC BY 4.0)
docs/           documentation (start at docs/README.md)
install.sh, update.sh, run.sh   setup / update / start (shared logic in scripts/common.sh)

created as you use it (in the source folder for source builds; in your per-user data folder for installed copies):
designs/        saved designs (JSON)
exports/        export bundles (*.astra.json)
materials.json  your own materials
settings.json   your key bindings and camera settings
```

## Credits

- **Textures:** Solar System Scope, CC BY 4.0.
- **Orbits:** JPL SSD (Standish).
- **Physical data:** NASA NSSDC.
- **Rotation:** IAU WGCCRE.
