# How Ad Astra works

This is a guided tour of the code, written so you can follow and check every number the app shows.
It goes in reading order: the overall layout, then the simulation library module by module, then the viewer and builder.

Every formula below also appears as a `//!` comment at the top of the file that implements it.
Open that file next to this document and read them together.

---

## 1. Layout: two halves, one direction of data

```
src/
  lib.rs          → pub mod sim;           the SIMULATION LIBRARY (plain Rust, no Bevy ECS)
  sim/            every formula, every table, every test
  main.rs         → mod app; app::run();   the VIEWER / EDITOR (Bevy + egui)
  app/            draws sim results, edits designs, never computes physics
```

- **`sim` knows nothing about graphics.**
  - It uses plain structs, plain functions and `f64` maths.
  - It is tested with `cargo test`.
  - Its only Bevy import is the `DVec3`/`DQuat` maths types, which are re-exported glam.
- **`app` never computes physics.**
  - Each frame it calls `World::advance(real_dt)`.
  - It reads the results and draws them.
  - It edits *inputs* only: designs, autopilot programs and view settings.
- **Units:** everything inside `sim` is SI (m, kg, s, N, Pa, J, W, K, rad).
  - Converting to km, kPa, °, kWh and so on happens only when the UI formats text.
- **One clock.**
  - `t` is seconds since J2000 (2000‑01‑01 12:00 TT).
  - Time only moves inside `World::advance` (`sim/world.rs`).

### Trust levels

Each catalog value (material, crop, body) carries a `Confidence`, and the UI shows it as a badge:

| Badge | Meaning |
|---|---|
| standard | Defined constant or well-measured value (G₀, molar masses, planet GM). |
| handbook | Typical datasheet value (ASM/MatWeb alloys). Real parts vary. |
| approx — verify | Order-of-magnitude literature value (crop productivity). Check it before relying on it. |
| ASSUMPTION | A number chosen by the code author, with no source behind it (UV replacement doses, buckling knock-down factors). Edit it. |

Nothing in the catalogs is invented without one of these labels.

---

## 2. Where everything is: `bodies.rs`, `ephemeris.rs`, `time.rs`

**Frame.**
- The frame is heliocentric ecliptic J2000:
  - +X points at the vernal equinox.
  - +Z points at the north ecliptic pole.
- Units are metres.

**Planets** use JPL's mean Keplerian elements (Standish, Table 1, valid 1800–2050). At time t:

1. Find the mean anomaly: M = L − ϖ.
2. Solve Kepler's equation M = E − e·sin E by Newton iteration (`solve_kepler`).
3. Position in the orbit plane: x′ = a(cos E − e), y′ = a·√(1−e²)·sin E.
4. Rotate by ω = ϖ − Ω, then by the inclination i, then by the node Ω into the ecliptic frame.

Accuracy is a few arc-minutes. That is fine for watching. It is not good enough for mission design.

**The Moon** uses Meeus' mean elements.
- Earth's heliocentric position = Earth–Moon barycentre − (m_moon/(m_earth+m_moon))·r_moon.
- So the Earth wobbles correctly around the barycentre.

**Minor moons** (Io, Titan…) are circular orbits in the parent's equator, using the published radius and period.
- Their starting phase is illustrative, *not* an ephemeris.

**Rotation (which way a planet faces).**
- Uses the IAU WGCCRE pole (α₀, δ₀) and prime-meridian angle W = W₀ + Ẇ·d.
- `orientation(id, t)` returns the rotation from the body-fixed frame to the ecliptic frame.
  - Body-fixed frame: X = 0° longitude, Z = north pole.
- Test: Earth's W at J2000 ≈ 280.46°, which is GMST. The Moon keeps its near side to Earth.

---

## 3. Flight: `orbit.rs` + `craft.rs` (spaceships AND satellites)

A satellite is simply a craft that starts in orbit and rarely thrusts. Both share one model.

**State** is y = (r, v, m), relative to the central body, with axes parallel to the ecliptic. The frame is non-rotating.

**Integration** uses RK4:

```
k1 = f(y)            k2 = f(y + dt·k1/2)
k3 = f(y + dt·k2/2)  k4 = f(y + dt·k3)
y_next = y + dt·(k1 + 2k2 + 2k3 + k4)/6
```

- The global error scales like dt⁴.
- `rk4_is_fourth_order` checks that halving dt cuts the error by about 16×.
- `circular_orbit_closes` checks that one period returns to the start.

**Forces.** Each one can be toggled in the inspector.

| Force | Formula | Notes |
|---|---|---|
| Gravity | F = −m·μ·r/\|r\|³ | point mass |
| Third body | F = m·μ₃·[(r₃−r)/\|r₃−r\|³ − r₃/\|r₃\|³] | Sun, and the Earth/Moon pair. Tidal form, because the frame accelerates with the central body |
| Thrust | F = ṁ·Isp(p)·g₀ along the nose; ṁ = throttle·ΣF_vac/(Isp_vac·g₀) | Isp(p) = Isp_vac − (Isp_vac − Isp_sl)·p/101 325 Pa, so thrust drops at sea level |
| Drag | F = −½ρ·Cd·A·\|v_rel\|·v_rel | v_rel = velocity relative to the rotating air. A = largest cross-section perpendicular to the nose |
| Aero normal | \|F\| = q·A·C_Nα·\|sin α cos α\|, perpendicular to the nose | slender-body theory, C_Nα = 2/rad; α = angle of attack |
| Ground normal | N = −(F_other·û) − m·ω²R·cos²(lat), when that is > 0 | the push that stops a landed craft sinking. Lift-off happens when it would go negative |

**Air.**
- Air density follows an exponential atmosphere: ρ(h) = ρ₀·e^(−h/H).
- ρ₀ and H come from NSSDC for each body.

**Storage.**
- Each stage's tanks form a `Store` with an amount, a minimum (unusable residual) and a maximum (capacity).
- Engines draw from the active stage.
- When it runs dry, the stage is dropped and the next stage lights. The highest `stage` number fires first.

**Orbit elements** (`elements()`) come from r and v:
- energy ε = v²/2 − μ/r
- angular momentum h = r × v
- eccentricity vector e = (v × h)/μ − r̂
- a = −μ/(2ε)
- periapsis/apoapsis, period, inclination

The white predicted path in the Local view is the two-body conic drawn from these elements.

**Autopilots** (`Program`) all work by setting throttle and attitude only:
- **Ascent:** climb vertically, pitch over linearly between two altitudes, coast to apoapsis, then circularise.
- **Burn:** burn prograde, retrograde, radial or normal until a Δv is used up.
- **Station-keep:** burn prograde when the semi-major axis drifts more than a tolerance below the target.
- **Manual:** sliders for throttle, pitch and heading.

**UV & sunlight.**
- S = 1361 W/m²·(1 AU/d)².
- UV (<400 nm) is taken as 8 % of the top-of-atmosphere spectrum (AM0). That share is approximate.
- Shadow uses a cylinder model behind the central body.
- The dose is integrated over time, and each UV-limited material shows a progress bar toward its (ASSUMED) replacement dose.

---

## 4. Bases: `structure.rs`, `materials.rs`, `base.rs`

### Parts
A part is a primitive (`Block, Wedge, Cylinder, Sphere, Cone, Dome`) defined by:
- a bounding-box size
- a position
- a rotation
- a material
- a fill: Solid, or Shell with wall thickness t
- a function: Tank, Engine, Habitat, SolarPanel, Battery, Reactor, Electrolyzer, Sabatier, MOXIE, Ilmenite, IceMiner, CO2Scrubber, Farm, Payload…

Everything physical is derived from those inputs:

```
material volume = solid volume                 (Solid)
                = surface area × t             (Shell — thin-wall approximation)
mass            = ρ_material × material volume + equipment + contents
```

### Gravity and the normal force
- Local g comes from μ/R² on the rotating surface, minus the centripetal part ω²R·cos²(lat).
- **Load paths** (`load_paths`):
  - Parts are sorted from top to bottom.
  - Each part's weight plus everything resting on it is shared among the parts directly below whose footprints overlap.
  - A part touching y = 0 passes its load into the ground. That load is its **ground normal force**, and dividing by footprint area gives the **bearing pressure**.
- Test: the total ground normal force equals the total weight.
- A part that is neither supported nor `Anchored` is flagged.

### Material and structural integrity (tension)
These are thin-wall membrane screening formulas. The UI says they are not FEA.

```
Δp            = p_inside − p_outside − p_overburden      (regolith piled on the roof pushes in)
cylinder      σ_hoop = Δp·r/t,  σ_axial = Δp·r/(2t),   wall tension N = Δp·r   [N/m]
sphere/dome   σ = Δp·r/(2t),                           N = Δp·r/2
flat box wall σ ≈ 0.75·Δp·b²/t²   (Roark, long simply-supported plate, b = short side)
von Mises     σ_vm = √(σ₁² − σ₁σ₂ + σ₂²)       factor of safety = σ_yield / σ_vm
buckling (net external pressure, classical × ASSUMED knock-down):
  sphere      p_cr = 0.2 · 2E/√(3(1−ν²)) · (t/r)²
  long cyl.   p_cr = 0.5 · E/(4(1−ν²)) · (t/r)³
columns       σ = load / section;  Euler P_cr = π²EI/(2L)²   (base fixed, top free)
```

Parts are also checked against:
- **Temperature:** the material's min/max temperature against the body's surface temperature.
- **UV:** the yearly dose on uncovered parts against the material's UV limit.

Test: a 2 m radius, 2 mm cylinder at 100 kPa gives σ_hoop = 50 MPa.

### Electricity (`power.rs`)

```
solar P = S_surface · A · η · geometry · (1 − degradation)^years
S_surface = S·T^(airmass)          (atmosphere attenuation, airmass ≈ 1/sin(elevation))
geometry: Fixed (flat) = sin(elev) · Tracking = 1 · VerticalTracking = cos(elev)
```

- The sun's elevation is computed from the real ephemeris for the base's latitude and longitude at each time.
- The **power curve** samples one full solar day, where 1/P_solar = 1/P_spin − 1/P_orbit.
  - Moon ≈ 29.53 days; Mars ≈ 1.0275 days. Both are checked in tests.
- From that curve come the average, peak, minimum and longest-deficit figures, and whether the battery covers the deficit.
- Fission and RTG output is constant.
- **Battery:** charge and discharge each have efficiency √(round-trip), and the battery never drops below its minimum state of charge.

### Oxygen cycle (`life_support.rs`)
Processes are balanced chemical equations, so mass is conserved exactly:

```
Electrolysis  2 H₂O → 2 H₂ + O₂          1 kg O₂ ← 1.126 kg H₂O
Sabatier      CO₂ + 4 H₂ → CH₄ + 2 H₂O   recovers water from exhaled CO₂
MOXIE         2 CO₂ → 2 CO + O₂          1 kg O₂ ← 2.751 kg atmospheric CO₂ (Mars)
Ilmenite      FeTiO₃ + H₂ → Fe + TiO₂ + H₂O   0.1055 kg O per kg ilmenite
Ice mining    regolith × water fraction → water
```

**Each step**, every process makes the *smallest* of these:
- its rated capacity
- what its input stores allow
- what the available power allows
- what the output tanks can hold

Whichever one binds is shown in the **Bottleneck** column (`Limit`). That is the "amount of material able to convert".

**Optimiser** (`optimise_o2`):
- Demand = crew (0.82 kg/day each) + leaks − plants.
- It tries every split of that demand across the installed paths in 5 % steps.
- It keeps the split with the lowest power use that fits capacity and the power budget.
- Brute force is used on purpose. With ≤ 5 paths it is instant and obviously correct.

**Live simulation** (`BaseSim::step`, 10-minute substeps):
1. Generate power and charge or discharge the battery.
2. Crew breathe O₂ and exhale CO₂.
3. Farms swap CO₂ for O₂.
4. Processes run in part order.
5. O₂/N₂ makeup and a 0.05 %/day leak.
6. Cabin partial pressures are tracked with the ideal gas law, p = nRT/V.
7. Hourly history feeds the charts.

### Farms (`farm.rs`)
Crop productivity and light come from APPROXIMATE NASA BVAD-style numbers, flagged in the UI. Everything else is derived:

```
DLI            = PPFD × photoperiod × 3600 / 10⁶              mol/m²/day
LED power      = PPFD / efficacy                              W/m² while lit
area           = target edible g/day ÷ productivity g/m²/day  (space per yield)
time           = crop cycle days (first harvest; then continuous with staggered planting)
dry biomass    = edible dry / harvest index
O₂ made        ≈ 1.07 g per g dry biomass   (CO₂ + H₂O → CH₂O + O₂, 32/30)
CO₂ fixed      ≈ 1.47 g per g dry biomass   (44/30)
water consumed = water fixed into biomass + water leaving in the edible fresh mass
water circulated (transpired) is reported separately — it is recycled, not lost
```

**Crop-mix optimiser.**
- Goal: minimise LED energy subject to kcal ≥ need and area ≤ max.
- This is a 2-constraint linear program. Its optimum is a vertex with at most two crops.
- So the code tries every single crop and every pair exactly. No solver library is needed.

---

## 5. The viewer (`src/app`)

| File | What it does |
|---|---|
| `mod.rs` | App setup, shared resources (`SimWorld`, `ViewState`, `Editor` with undo/redo), camera, frame loop |
| `retro.rs` | The low-poly look: hand-built flat-shaded meshes, textures shrunk to 256×128, 5-bit colour, nearest-neighbour filtering, procedural 16×16 material patterns |
| `space.rs` | Sun, planets, moons, rings, clouds, star sky, lights, orbit lines, object markers, clickable labels |
| `parts.rs` | Draws part-built designs (builder and deployed bases), picking, move/scale/rotate handles |
| `ui.rs` | Every egui window: top bar, objects list, craft/base inspectors, builder Toolbox/Explorer/Properties/Deploy, help |
| `shot.rs` | `--screenshot out.png --view …` mode, used to check visuals automatically |
| `settings.rs` | Rebindable keys and camera speeds saved to `settings.json`; keyboard navigation (zoom/pan/orbit, Shift fine, Alt fast) |
| `diagram.rs` | 2D structure diagram: silhouettes coloured by factor of safety / load / bearing / UV, load paths, forces, wall tension |
| `transfer.rs` | Materials editor (`materials.json`), Export / import window for `*.astra.json` bundles, drag-and-drop of files onto the window |

**Where files live.** `project_dir()` in `mod.rs` picks the folder that holds `assets/`. It tries the current directory, then the `.exe`'s folder and its parents, then the source folder the binary was built from. `designs/`, `exports/`, `materials.json` and `settings.json` all live there, so a double-clicked `.exe` in `C:/cargo-target/...` behaves the same as `cargo run`.

**The coordinate swap.**
- The sim uses Z-up ecliptic coordinates. Bevy is Y-up.
- `to_bevy(x, y, z) = (x, z, −y)` is a proper rotation (−90° about X).
- Planet meshes are built in the body-fixed frame (pole on Z), so their Bevy rotation is just `ROT × orientation(t)`.

**Display scales never touch physics.** There are three views:
- **Solar system:**
  - Compressed: distance → 40·√(d/AU), radius → 0.35·√(R/1000 km). Moons are placed logarithmically around their parent.
  - "True scale": 1 unit = 10⁶ km.
- **Near a body:** 1 unit = 1 km at true scale, with the origin on the body (or on the followed craft) so f32 precision holds.
- **Base / Builder:** 1 unit = 1 m, Y up.
  - Lighting comes from the real Sun position at the base's latitude, longitude and time.
  - Linear distance fog is added on bodies that have air.

**The retro look** is matched in *style* only. No assets from any game are used:
- low triangle counts with flat (faceted) normals
- small textures quantised to 5 bits per channel (like N64 RGBA5551) and sampled nearest-neighbour, so texels show as hard squares
- MSAA off
- distance fog

### Builder (Roblox Studio-style)

**Windows:**
- **Toolbox:**
  - Select, Move, Scale and Rotate tools (keys 1–4).
  - Snap settings in m and °.
  - Insert-part buttons, undo/redo, duplicate and delete.
  - New design, presets, Save and Load.
- **Explorer:** parts grouped into folders by `group`.
- **Properties:** name, folder, shape, colour, size, position, rotation, Anchored, stage, material (with its data and trust badge), hollow + wall thickness, equipment mass, function and the function's fields. Derived volume and mass update live.
- **Design summary & deploy:**
  - Mass, centre of mass, Cd, stage order and validation errors.
  - Deploy to any body, on the surface (lat/lon) or in orbit (periapsis/apoapsis/inclination).

**Direct manipulation:**
- Click a part to select it.
  - Picking is a ray against each part's oriented bounding box, done in the part's local frame.
- Handles:
  - **Arrows** move along world axes.
  - **Stubs** scale one face while the opposite face stays put.
  - **Rings** rotate.
- Dragging projects the mouse ray onto the handle axis (closest point between two lines) and snaps the change to the grid.
- Each finished change is one undo step: `commit_if_changed` compares against the last committed design.

**Shortcuts (defaults, all rebindable):** Ctrl+Z/Ctrl+Y undo/redo, Ctrl+D duplicate, Del delete, R/T rotate 90° about Y/X, 1–4 pick a tool. Windows: G structure diagram, M materials, F6 export / import, F10 settings, F1 help.

Designs are saved as `designs/<name>.json`, a readable serde JSON file you can edit by hand.

### Controls & settings

**Zooming** multiplies the camera distance; it does not add a fixed step. So one scroll notch is the same relative change at 2 m from a habitat as at 30 AU from the Sun.

Ways to move the camera:
- **Fine and fast control:** hold Shift for fine control (×0.2) or Alt for fast (×4). This works for the mouse and keys alike, and both factors are adjustable.
- **Navigate panel** (bottom-left):
  - shows the distance in real units (m, km or AU)
  - has a logarithmic zoom slider that spans the whole range in one drag
  - has ×2 zoom buttons, Focus and Reset
- **Keyboard:**
  - WASD pans and E/Q moves up/down, at a speed proportional to the distance.
  - The arrow keys orbit.
  - `=` and `-` zoom while held.
  - F focuses on the selection; Home resets the view.

**Settings** (F10 or ⚙):
- Every key can be rebound: click the key, then press the new one. Holding Ctrl or Shift makes it a combination.
- The window warns about keys that are bound twice.
- You can switch the mouse layout between *left orbit / right pan* and Roblox-style *right orbit / middle pan*.
- Changes save straight away to `settings.json`. That file is plain JSON, can be edited by hand, and is ignored by git.

### Structure diagram (G by default)

The diagram is a 2D engineering drawing of the structure under test: the Builder design, or the deployed base you are viewing.
- **Parts:** each part is drawn as its true silhouette. That silhouette is the convex hull of points sampled on its shape, transformed exactly like the 3D mesh.
- **Colours:** a part can be coloured by four measures:
  - its smallest factor of safety (`PartReport::min_fos`)
  - the load it carries
  - its ground bearing pressure
  - its UV life
- **Load paths:** orange arrows show where each part's weight goes, with width proportional to load. They come from `structure::load_paths`.
- **Weight:** a white arrow down at the centre of mass.
- **Ground normal:** a green arrow up at the contact. Arrow length is proportional to √force, so both small and large forces stay readable.
- **Pressurised walls:** cyan arrows mean tension; red means net outside pressure.
- **Totals:** the legend checks that ΣN = ΣW (equilibrium) and names the weakest part.

In the Builder, the design is tested at a body, latitude and longitude that you choose in the diagram window. It is re-tested automatically as you edit, up to 5 times a second. Hovering a part shows all its numbers; clicking selects it.

### Your own materials (`M`)

The Materials window lists the built-in catalog, which is read-only, followed by your own materials, marked ★.

**Making one:** choose **Duplicate**, edit it, then **Save**. Your materials are stored in `materials.json` in the project folder.
- In the editor, numbers are shown in friendly units (MPa, GPa). They are stored in SI units.
- Every save is checked by `MaterialDef::problems()` in `sim/materials.rs`, the same rules the built-ins must pass:
  - Poisson's ratio must be in [0, 0.5).
  - Ultimate strength must be ≥ yield strength.
  - Minimum temperature must be below maximum temperature.
  - Fabrics may have 0 compressive strength, and loose soil may have 0 tensile strength, but not both.
- A copied material starts as **ASSUMPTION** and stays that way until you pick a confidence you can back with a source.

**How it works:** parts refer to materials by `id`, and the physics holds `&'static Material`. So your materials are leaked into a global registry. Editing one registers a new entry under the same id, and nothing holding the old one is ever left dangling.

### Moving work between devices (`F6`)

`sim/bundle.rs` defines one JSON file, `*.astra.json`. Each section is optional.

| Section | Contents |
|---|---|
| `materials` | every material the bundle uses, **built-ins included**, so the other device computes with identical numbers even if its catalog is a different version |
| `designs` | builder designs |
| `scenario` | clock `t`, warp, and a snapshot of every craft and base (`CraftSnapshot`, `BaseSnapshot`) |
| `settings` | key bindings and camera tuning |

**What a snapshot stores:**
- **Craft:** state vector, nose, status, autopilot program, fuel per tank, battery charge, UV dose and event log.
- **Base:** inventory, cabin gases, battery charge and UV dose.

The structural report, charts and drawn trails are recomputed rather than stored.

**Import rules** (nothing is overwritten silently):
- A material that is new here is added.
- If one with the same id and the same numbers already exists, that one is reused.
- If one has the same id but different numbers, it is added as `<id>_imported`, and every imported design and object is re-pointed to it. Importing the same file again reuses that copy. You can choose "replace mine" instead; this works only for your own materials, never built-ins.
- Designs are saved to `designs/`. If a *different* design already has that name, the import gets a "(2)" suffix.
- The simulation can **replace** yours, be **added** to it, or be **skipped**.

**Exactness:**
- `serde_json` is built with `float_roundtrip`, so every number reads back bit-identical. `bundle::tests::scenario_round_trip_continues_the_same_flight` checks this: the same state stepped the same way gives the same flight.
- Two machines running live will still drift slightly apart, because the app advances time by each machine's real frame time.
- Unlimited flow rates (∞) are written as `null`, because JSON has no infinity.
- A file from a newer version of the app is refused with a clear message rather than half-read.

**Dropping a file onto the window:** a bundle opens the import preview, and a single design file opens in the builder.

---

## 6. Running and checking

`install.sh`, `run.sh` and `update.sh` wrap the commands below. Their shared logic is in `scripts/common.sh`, which:
- detects the OS;
- picks the build folder (`.cargo/config.toml`'s `C:/cargo-target` path only makes sense on Windows);
- checks that Rust is at least 1.85, which edition 2024 needs.

`update.sh` only fast-forwards. It stops rather than merge over local changes, and it never touches `designs/`, `exports/`, `materials.json` or `settings.json`. `.gitattributes` keeps the scripts' line endings LF so they run on Linux and macOS.

```
cargo run --release                      # the app
cargo test                               # every formula test (sim) + picking/handle tests (app)
cargo run --release -- --screenshot shot.png --view earth --frames 120 --warp 100
cargo run --release -- --screenshot diag.png --view builder --diagram   # or --settings, --materials, --transfer

# scripted export / import (used to test two "devices" = two folders)
cargo run --release -- --screenshot a.png --view earth --warp 1000 --export-as from-a
cargo run --release -- --screenshot b.png --view earth --transfer --import-file exports/from-a.astra.json --apply-import
```

- `--export-as NAME` exports everything halfway through the run; `--import-file PATH` opens a bundle in the import preview, and `--apply-import` imports it with the default choices.
- The screenshot run exits once the PNG is on disk (up to 600 frames on a first launch while shaders compile).
- `--view` accepts `solar | earth | moon | mars | jupiter | saturn | builder | base`.
- The build directory is set in `.cargo/config.toml` (outside OneDrive), with `jobs = 4` so a 16 GB machine does not run out of memory.

## 7. Known limitations (on purpose, for now)
- Attitude is instantaneous: there are no rotational dynamics or moments of inertia in flight.
- Atmospheres are exponential. Cd does not depend on Mach number, and there is no reentry heating.
- Structural analysis is first-order screening, not FEA. It ignores joints, openings, fatigue and thermal stress.
- Crop data and UV limits need verifying (see the badges).
- Minor-moon phases are illustrative.
- Gas giants have no solid surface, so you can't deploy a base there.

## 8. Credits
- Planet, star and ring textures: **Solar System Scope** (solarsystemscope.com/textures), licensed **CC BY 4.0**. They are downsampled at load time.
- Orbital elements: JPL SSD (Standish). Physical data: NASA NSSDC fact sheets. Rotation: IAU WGCCRE 2015.
