# ad-astra

A Rust space simulator: a Bevy 3D app on top of a small physics crate,
`astra-core`, that can be tested on its own in a few seconds.

## Layout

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
| `src/main.rs` | The Bevy app: window, camera, plugins |
| `src/physics.rs` | The 3D test scene, with lunar gravity from `astra-core` |
| `src/setup_data.rs`, `src/glb_loader.rs` | Work in progress, not wired in yet |

## Testing the parts quickly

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

## Running the 3D app

```
cargo run
```

Bevy 0.20.1 needs Rust 1.97.1 or newer (`rustup update`). The first build
takes several minutes. On Linux you also need the ALSA and udev libraries
(`libasound2-dev` and `libudev-dev` on Ubuntu).

## Physics notes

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
