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

## Run

On Windows, use Git Bash. On Linux and macOS, use any terminal.

```
./install.sh          # first time: checks Rust (offers to install it on Linux/macOS),
                      #   checks Linux system libraries, builds the release binary
./run.sh              # start the app (rebuilds only what changed)
./update.sh           # git pull (fast-forward only) + rebuild; refuses if you have uncommitted changes
```

| Script | Options |
|---|---|
| `install.sh` | `--test` also runs the tests · `--yes` installs Rust without asking |
| `run.sh` | `--dev` uses a debug build · anything else, or after `--`, goes to the app, e.g. `./run.sh --screenshot shot.png --view earth` |
| `update.sh` | `--rust` also runs `rustup update` · `--test` also runs the tests |

Without the scripts:

```
cargo run --release
cargo test
cargo run --release -- --screenshot shot.png --view earth   # headless-ish visual check
```

- On Windows, the build output goes to `C:/cargo-target/ad-astra` (see `.cargo/config.toml`). This keeps it out of OneDrive.
- On Linux and macOS, the scripts use `~/.cache/cargo-target/ad-astra` instead. If `CARGO_TARGET_DIR` is set, it overrides both.
- Builds use `jobs = 4` so that a 16 GB machine doesn't run out of memory.
- The app finds `assets/`, `designs/`, `materials.json` and `settings.json` in the project folder even when the `.exe` is started from somewhere else.

## Two devices

Press **F6** (or click **Export / import** in Navigate) to write `exports/<name>.astra.json`. It can hold:
- your materials, plus every built-in one your designs use
- designs
- the running simulation: the clock and every craft and base with its fuel, battery, cabin gases and orbit
- your settings

Copy the file to the other device (USB stick, e-mail, or let OneDrive sync `exports/`). Then open it in the same window there, or drag it onto the window. Nothing on the receiving device is overwritten silently. If a material has the same id but different numbers, it is imported under a new id. Press **M** to create and edit your own materials.

## Layout

```
src/sim/   simulation library: every formula, table and test (no graphics)
src/app/   Bevy + egui viewer and builder: draws sim results, edits designs
assets/    planet textures (Solar System Scope, CC BY 4.0)
designs/   saved designs (JSON), created on first save
exports/   export bundles (*.astra.json), created on first export
materials.json  your own materials, created when you save one
install.sh, update.sh, run.sh   setup / update / start (shared bits in scripts/common.sh)
docs/HOW-IT-WORKS.md   a guided tour of every formula, data source and trust level
```

## Credits

- **Textures:** Solar System Scope, CC BY 4.0.
- **Orbits:** JPL SSD (Standish).
- **Physical data:** NASA NSSDC.
- **Rotation:** IAU WGCCRE.
