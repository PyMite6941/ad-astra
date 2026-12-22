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

## Physics and model crates

The workspace also holds two small crates that build and test in seconds, without Bevy, plus a little viewer for their moon base model. Plain `cargo build` and `cargo test` in the root still mean the main app.

| Path | What it is |
|---|---|
| `crates/astra-core/` | All the physics, with no graphics and no dependencies |
| `crates/astra-core/src/vec3.rs` | A small f64 3D vector |
| `crates/astra-core/src/constants.rs` | Physical constants, each with its source |
| `crates/astra-core/src/body.rs` | Earth and Moon: gravity, J2, air density, spin |
| `crates/astra-core/src/rocket.rs` | Thrust, fuel, drag, landing, and the Euler and RK4 integrators |
| `crates/astra-core/src/orbit.rs` | Circular speed, Hohmann transfer, phase angle, radio delay, J2 node drift |
| `crates/astra-core/src/base.rs` | Moon base power and supplies, hour by hour |
| `crates/astra-core/tests/` | Checks against answers worked out on paper |
| `crates/astra-core/examples/` | `moonbase` and `liftoff`, runnable from the terminal |
| `crates/astra-models/` | 3D models of the moon base, sized from the design numbers |
| `crates/astra-models/src/mesh.rs` | Triangle meshes from simple shapes, with volume and watertight checks |
| `crates/astra-models/src/design.rs` | The design numbers, each with its source or marked ASSUMPTION |
| `crates/astra-models/src/parts.rs` | Each part sized from those numbers, with its own checks |
| `crates/astra-models/src/export.rs`, `render.rs`, `report.rs` | `.glb`/`.obj` writers, preview pictures, the spec sheet |
| `crates/astra-models/src/lava_tube.rs` | Real lunar pits and the drained lava tube under one, for a base underground |
| `crates/astra-models/src/terrain.rs` | Craters and boulders with measured shapes and numbers |
| `designs/default.txt` | The design as a plain text file anyone on the team can edit |
| `designs/lava_tube.txt` | The same base moved into the Mare Tranquillitatis lava tube |
| `crates/base-viewer/` | A small Bevy viewer for the astra-models base: lunar gravity, the R and T keys |

### Testing the parts quickly

The physics never touches Bevy, so these build in seconds instead of minutes:

```
cargo test -p astra-core                       # every check
cargo test -p astra-core --test rocket_checks  # only the rocket checks
cargo test -p astra-core rocket_equation       # any test with that in its name
cargo run -p astra-core --example moonbase     # moon base scenarios
cargo run -p astra-core --example liftoff      # lunar liftoff, RK4 vs Euler drift
```

The same tests run on GitHub for every push and pull request
(`.github/workflows/test.yml`).

What the checks prove:

- A burn in empty space ends at the speed the rocket equation predicts.
- A drop from 100 m on the Moon takes `sqrt(2h/g)` seconds.
- RK4 comes back to its starting point after one lunar orbit, and is far more accurate than Euler.
- Pitch still steers at the south pole.
- With J2 on, an ISS-like orbit's node drifts west about 5 degrees a day, within 1% of the textbook formula.
- Earth to Moon numbers (about 3.1 km/s, about 5 days, 114 degree phase angle, 1.28 s radio delay) match textbook values.
- The moon base model matches the team spreadsheet (17.27 kg of hydrogen, 463 kg fuel cell system, 2.61 m3 of gas, 4.0 sunlit days to refill, 4.61 kg of water lost per day), keeps the fuel cell loop's mass constant, and follows the chemistry of splitting water.
- The old 24-hour tank (3.84 kg) runs dry in a 4.5-day eclipse; the current design gets through it.

### Building the base models

`astra-models` turns the design numbers into 3D models. Change a number,
run it again, and every part is resized from the physics and re-checked.

```
cargo run -p astra-models -- designs/default.txt   # writes models/
cargo test -p astra-models                         # the model checks
```

It writes, in `models/`:

- `base.glb` and `base.obj` + `base.mtl`: the whole base, for Blender or any 3D viewer
- `parts/<part>.glb`: each part on its own, for printing or a slide
- `spec_sheet.md`: every size, the formula it came from, and every check
- `preview_site.png`, `preview_habitat.png`: quick pictures, drawn without a graphics card

The parts: habitat (sized from 25 m3 of free space per person), regolith
cover (thickness solved from the sheet's 85,000 kg), airlock, greenhouse
racks (laid out on the floor and checked for fit), solar tower (blanket area
from the power needed), power cable, fuel cell tanks (wall thickness from
hoop stress), radiators (area from the heat load), battery, flywheel, ISRU
plant, comms mast, rover, excavator and the lander.

What the model checks prove: every piece is a closed solid; the habitat
mesh holds the pressurised volume; the cover holds 56.7 m3; the tank meshes
hold the sheet's 2.61 m3 of gas; the solar blankets and radiators have the
areas their formulas need; a design that can't work (too much greenhouse,
tanks too wide, a mast too short) fails its check; and `designs/default.txt`
matches the built-in defaults.

Numbers marked ASSUMPTION in `designs/default.txt` are placeholders until
the team decides them.

#### A base inside a real lava tube

```
cargo run -p astra-models -- designs/lava_tube.txt --out models_tube
```

Set `lava_tube = 1` to move the base into a real lunar lava tube. `pit`
picks one of three pits measured by NASA's Lunar Reconnaissance Orbiter
camera (LROC Pits Atlas): 1 Mare Tranquillitatis, 2 Marius Hills, 3 Mare
Ingenii. The cave size comes from Carrer et al. 2024 (Nature Astronomy),
whose orbital radar found a conduit at least 45 m wide running 30 to 80 m
west from the Mare Tranquillitatis pit. Only that cave has been measured.

The tube is drawn the way drained lava tubes look, from tubes on Earth that
people have walked through and from the Moon's sinuous rilles (collapsed
tubes): a flat floor where the last lava cooled, ledges along the walls where
the lava stood for a while, an arched roof, a path that winds like a river,
a width and height that change along the way, and a floor that runs downhill.
Under the pit lies a pile of blocks from the roof that fell in. Past the
80 m that radar has seen, the tube carries on, drawn fainter, as a guess.
The settings `tube_meander_m`, `tube_meander_wavelength_m`, `tube_slope_deg`
and `tube_unmapped_m` change those guesses.

The living and storage parts go into the cave. The solar tower, radiators,
comms mast and the digging machines stay on the surface beside the pit,
because they need sunlight, open sky or regolith. A cargo lift runs down the
pit wall, and the power cable follows the wall down and across the floor.

The checks show what changes underground:

- Each part must stand on the flat floor, under the arched roof, and inside the part of the cave radar has measured.
- Roof shielding: 110 m of basalt (about 33,000 g/cm2) against about 60 g/cm2 for the surface design's regolith cover.
- Nights away from the poles last about 354 h, so 17.27 kg of hydrogen (enough for 108 h) fails until you raise `h2_kg` to about 57 kg.
- Vertical solar blankets only work where the Sun stays near the horizon, so they fail near the equator.
- Mare Ingenii is on the far side: Earth never rises there, so radio needs a relay satellite.
- The cargo lift needs only about 56 Wh to raise a tonne 125 m, because of the low gravity.

#### Craters

Set `craters = 1` to cover the ground with craters and boulders built from
measured rules (see `terrain.rs`):

- **Shape:** bowls whose floor is 0.196 x the width below the rim, with a rim 0.036 x the width high (Pike 1977), and ejecta that thins with the cube of the distance.
- **How many:** old lunar ground holds as many small craters as it can, about 0.0794 / D^2 craters at least D metres wide per square metre (Trask 1966, Shoemaker et al. 1970).
- **Wear:** most craters are old and shallow; about 1 in 10 is fresh.
- **Boulders:** only fresh craters deep enough to dig through the regolith (4 to 5 m on the maria, 10 to 15 m in the highlands) throw out blocks.

Craters are left out where the base stands, as if the team graded a flat
spot. `terrain_seed` changes where they land; the same seed always gives the
same ground.

#### Switching scenarios

```
cargo run -p astra-models -- --scenario craters
cargo run -p astra-models -- --scenario all --out scenarios
```

`--scenario` picks one of four: `neither` (flat ground, base on the
surface), `craters`, `tube` (base in a lava tube) or `both`. It only switches
`lava_tube` and `craters`; every other number stays as in the design file.
`all` exports each one into its own folder and writes `scenarios.md`, a
table of which checks pass in each. In the base viewer, press T to step through
them, or 1 to 4 to pick one.

### The base viewer

```
cargo run -p base-viewer
```

Run it from the repository root. It shows the base from `designs/default.txt`. Drag to orbit, right-drag
to pan, scroll to zoom. Press T to switch scenario (or 1 to 4). Edit the file while the app is open and press R to
rebuild the base. A capsule drops onto the habitat under lunar gravity
(or 137 m into the pit, when the base is in a lava tube).

Bevy 0.20.1 needs Rust 1.97.1 or newer (`rustup update`). The first build
takes several minutes. On Linux you also need the ALSA and udev libraries
(`libasound2-dev` and `libudev-dev` on Ubuntu).

### Physics notes

- Fuel mass is part of the state that RK4 integrates, and a step is split at
  the moment the tank runs dry.
- Landing keeps the craft moving with the spinning ground and records the impact speed.
- At the poles, "east" falls back to the x axis so pitch still works.
- J2 uses Earth's equatorial radius (6378.137 km, WGS 84), the radius J2 is defined with. The mean radius made the J2 pull about 0.2% too weak.
- The moon base fuel cell stores real kilograms of hydrogen and oxygen
  (2 H2O -> 2 H2 + O2), so a too-small tank or electrolyzer shows up as hours
  without power. Tank gas densities (9.5 kg/m3 H2, 173 kg/m3 O2 at 12.4 MPa)
  come from real-gas tables, not the ideal gas law.
- Refilling the tank takes about 4 sunlit days, so two long nights with less
  sun than that between them still run out (`moonbase` scenario E).
- Not modelled yet: the Moon's lumpy gravity, solar radiation pressure,
  thermal limits, and dust (the `dust_loss_per_day` setting is 0 until there
  is a source for a number).

## Credits

- **Textures:** Solar System Scope, CC BY 4.0.
- **Orbits:** JPL SSD (Standish).
- **Physical data:** NASA NSSDC.
- **Rotation:** IAU WGCCRE.
