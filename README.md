# ad-astra — AstraSim Multi-Method Workbench

A Bevy 3D rocket trajectory workbench. Launch a craft from Earth or the Moon and watch two numerical integrators — semi-implicit Euler and RK4 — run side-by-side on parallel tracks, while a ghost craft renders the live position drift between them. Force models (inverse-square gravity, atmospheric drag, engine thrust, Earth J2 oblateness) are togglable from an egui panel, throttle/pitch/time-warp are slider-controlled, and a `.glb` mesh importer feeds triangle count and frontal area into the drag model.

## Current state

**This checkout does not build.** `Cargo.toml` declares no dependencies even though the code imports Bevy, egui, glam, Rapier, panorbit camera and gltf, and `main.rs` references a module `physics_pipeline` that doesn't exist (the code is in `src/physics-stuff.rs`). See `BUGS.md` (gitignored, local only) for the full list. Fixing the build is expected to be three small steps; see "Suggested fix order" there.

## Quick start

```
cd portfolio/ad-astra   # (or wherever this folder was cloned)
cargo build      # fails today — see BUGS.md
cargo run        # opens the AstraSim workbench window
cargo test       # environment.rs tests only (moon has no atmosphere; Earth surface gravity ≈ 9.81)
```

## What's where

| File | Purpose |
|---|---|
| `src/main.rs` | Bevy app: egui UI panel, Rapier3D scene, launchpad plane, primary craft + ghost craft visuals, fixed-step simulation loop, time warp |
| `src/environment.rs` | `CelestialBody` (Earth / Moon): gravity, exponential air density, rotation; unit tests |
| `src/mesh_loader.rs` | `AeroMesh` from `.glb` via the `gltf` crate: triangle count, frontal area, drag coefficient, Rapier collider vertices; `compute_drag(velocity, density)` |
| `src/physics-stuff.rs` | `VehicleSpecs`, `CraftState`, `ForceModel` + `IntegratorMethod` traits, four force models, Euler and RK4 integrators, fuel burn, `SimulationRunner` (parallel solver tracks), `optimal_lunar_phase_angle_deg` |

## UI

- **Planet:** Earth / Moon buttons — resets the simulation to a new launchpad state.
- **Mesh (.glb) aero analyzer:** path text field + "Reload Mesh". Falls back to a default 3.7 m cylinder when the file is missing or unreadable; status line shows tris / frontal area / drag coefficient.
- **Active force models:** per-model checkboxes (gravity, thrust, drag, J2).
- **Readouts:** planet and sim time, RK4 altitude and speed, RK4-vs-Euler solver drift in metres, minimum liftoff thrust at TWR 1.2, Earth→Moon optimal phase angle.
- **Flight controls:** Throttle (0–1), Pitch (0–90°), Time Warp (1–50×), Launch / Pause, Reset.

## Physics

- Total mass = dry mass + fuel mass; fuel burns at `max_thrust / (isp × g0)` per second at throttle and clamps at zero.
- Thrust points along radial-up pitched east by `pitch_deg`.
- Ground collision clamps position to body radius and zeroes velocity.
- Ghost craft = `(euler_pos − rk4_pos)` drawn each frame; drift grows with time warp.
- J2 oblateness only applies when `body.name == "Earth"`.
- Lunar phase angle assumes a circular Earth parking orbit and lunar distance 384_400 km.

## Known issues & TODOs

Kept in `BUGS.md` (gitignored, not committed). Highlights: empty `Cargo.toml` dependencies, `mod physics_pipeline` file mismatch, fallback `AeroMesh` missing `collider_vertices`, no `assets/rocket.glb`, `mars()` and `SolarRadiationPressure` TODOs in source comments, no physics tests.

## GitHub Pages

A static project site is at `docs/index.html` and is published by `.github/workflows/gh-pages.yml` (lives at the git repo root, one level above this folder). Setup:

1. Create the GitHub repo (e.g. `PyMite6941/ad-astra`) — this folder has no remote yet.
2. `git remote add origin git@github.com:PyMite6941/ad-astra.git` (HTTPS with a PAT works too).
3. Push from a machine with GitHub auth — SSH/HTTPS push is blocked on this machine.
4. In the repo: Settings → Pages → Build and deployment → Source: **GitHub Actions**.
5. Pushes to `main` (changes under `portfolio/ad-astra/**`) publish `portfolio/ad-astra/docs` to `gh-pages`; the site serves at `https://PyMite6941.github.io/<repo-name>/`.

Once `Cargo.toml` is fixed, the workflow can be extended to run `cargo doc` and publish `target/doc` as well.
