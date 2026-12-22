# Development

## Rules of the codebase

1. **All physics lives in `src/sim`.** It is plain Rust: structs, functions, `f64` maths, SI units. It doesn't use Bevy's ECS, rendering or UI; its only Bevy import is the `DVec3`/`DQuat` maths types. Everything in it is tested with `cargo test`.
2. **`src/app` never computes physics.** It calls `World::advance`, draws the results and edits *inputs* (designs, autopilot programs, settings).
3. **No unlabelled numbers.** Every catalog value has a source in a comment, or carries `Confidence::Assumption` / an "ASSUMPTION" note. [How it works](HOW-IT-WORKS.md) lists the sources.
4. **Units:** SI inside `sim`. Conversion to km, kPa, °, kWh and so on happens only when the UI formats text.

## Layout

```
src/lib.rs           pub mod sim;
src/main.rs          mod app; app::run();
src/sim/             the simulation library (see HOW-IT-WORKS.md for each module)
  catalog.rs         builder part catalog + placement (attach, drop to rest)
  bundle.rs          *.astra.json export / import
  materials.rs       built-in + user materials
  …
src/app/             Bevy 0.20 + bevy_egui viewer and builder
  mod.rs             app setup, resources, project_dir()
  ui.rs              most egui windows
  parts.rs           part meshes, picking, handles, builder keys
  settings.rs        Action enum, key bindings, camera controls
  diagram.rs         2D structure diagram
  transfer.rs        materials editor, export / import window, file drop
  shot.rs            --screenshot mode
scripts/common.sh    shared by install.sh / update.sh / run.sh
docs/                this documentation
```

## Build and test

```
./install.sh --test      # or: cargo build --release && cargo test
cargo check --all-targets
cargo clippy --all-targets
```

- `.cargo/config.toml` sends builds to `C:/cargo-target/ad-astra`, outside OneDrive, and limits builds to `jobs = 4`, because 16 GB of RAM ran out at 12.
- On Linux and macOS, the scripts set `CARGO_TARGET_DIR` to `~/.cache/cargo-target/ad-astra`.
- `serde_json` has `float_roundtrip` on, so exported simulations reload bit-identical. Don't turn it off.

## Checking visuals without clicking

The app has a screenshot mode, used to check changes automatically:

```
./run.sh --screenshot out.png --view builder --frames 150
```

| Flag | Meaning |
|---|---|
| `--view` | `solar`, `earth`, `moon`, `mars`, `jupiter`, `saturn`, `builder` or `base` |
| `--frames N` | wait N frames first (≥ 150 lets the builder's parts finish loading) |
| `--warp X` | time warp |
| `--select ID`, `--follow ID` | select or follow an object |
| `--diagram`, `--settings`, `--materials`, `--transfer` | open that window |
| `--export-as NAME` | export everything halfway through the run |
| `--import-file PATH` | open a bundle in the import preview |
| `--apply-import` | then import it with the default choices |

The run exits once the PNG is on disk.

**Two devices on one machine.** Give each run its own data folder with `AD_ASTRA_DATA_DIR`. For example:

```
AD_ASTRA_DATA_DIR=/c/tmp/devA ./run.sh --screenshot a.png --view earth --warp 1000 --export-as from-a
AD_ASTRA_DATA_DIR=/c/tmp/devB ./run.sh --screenshot b.png --view earth --transfer --import-file /c/tmp/devA/exports/from-a.astra.json --apply-import
```

## Where files are found

- **`project_dir()`:** the folder with `assets/`. It looks in the current directory, then the `.exe`'s folder and its parents, then the source folder the binary was built from.
- **`data_dir()`:** where designs, materials, settings and exports go. In order:
  1. `AD_ASTRA_DATA_DIR`, if set
  2. the project folder, if it holds `Cargo.toml` (a source checkout)
  3. otherwise the per-user folder: `%LOCALAPPDATA%\Ad Astra` on Windows, `~/Library/Application Support/Ad Astra` on macOS, `$XDG_DATA_HOME/Ad Astra` (or `~/.local/share/Ad Astra`) on Linux

## Desktop app, icons and releases

How each system shows and pins the app:

| | Launcher entry | Icon | What links a pin to the window |
|---|---|---|---|
| Windows | Start menu shortcut | `packaging/windows/ad-astra.ico`, embedded in the exe by `build.rs` | the exe's path |
| macOS | `Ad Astra.app` (`packaging/macos/make-app.sh`) | `packaging/macos/ad-astra.icns` | the bundle |
| Linux | `ad-astra.desktop` (`packaging/linux/register.sh`) | `assets/icon/ad-astra-256.png` | `Window.name` in `app/mod.rs` = `StartupWMClass` |

- **Window icon:** `app/icon.rs` sets it on the open window (Windows, Linux/X11). The source image for all icons is `assets/icon/ad-astra.png`.
- **Console:** Windows release builds have none (`main.rs`). Debug builds keep it for logs.
- **Source builds:** `scripts/shortcut.sh` adds the launcher entry. It points at the built binary, so data stays in the project folder.
- **Small screens:** the window starts maximised if 1600×900 doesn't fit.

**Releasing:** bump `version` in `Cargo.toml`, commit, then `git tag v0.1.0 && git push origin v0.1.0`. `.github/workflows/release.yml` tests and builds on all three systems, and publishes only if all succeed. **Run workflow** on GitHub's Actions page does the same without publishing.

User data is kept outside the installed app, so updating or uninstalling never touches it.

## Web version

`webpage/` is the browser version: the same Rust app compiled to WebAssembly, shown by a small Vite page (Node 20+).

- **Build:** `scripts/build-web.sh` (needs the `wasm32-unknown-unknown` target and `wasm-bindgen-cli` at the `Cargo.lock` version). Output: `webpage/dist`. The **Web build** workflow builds it on every push and uploads it as the `webpage` artifact.
- **Files:** in a browser, `ad_astra::files` saves to `localStorage` under `/ad-astra/...` instead of files. The page's **Files** panel downloads exports and imports uploaded files.
- **Textures** are built into the `.wasm` file (`retro.rs`), since a browser can't read `assets/`.
- **Deploy:** the GitHub workflow holds no Vercel token. Download the artifact (`gh run download -n webpage -D webpage/dist`), then deploy that folder with the Vercel CLI. `webpage/public/vercel.json` sets a strict Content-Security-Policy and other security headers.

## Common changes

### Add a catalog part
Add a `CatalogItem` to `catalog()` in `src/sim/catalog.rs`:
- Use one of the `CATEGORIES`.
- Build the part with `part(...)`, or `tank(...)` for tanks; tanks get their capacity from their volume.
- Write a one-line hint.

The test `every_catalog_part_is_valid_on_its_own` checks that it passes design validation and sits on the ground.

### Add a built-in material
Add a `Material` to `MATERIALS` in `src/sim/materials.rs`:
- Give it a unique id.
- Use real handbook values with a `confidence`, and say where they came from in `note`.

The test `builtins_pass_the_same_validation_as_user_materials` runs it through the same rules as user materials. **Never rename or remove a built-in id**: saved designs and other people's exports refer to it.

### Add a key binding
1. Add a variant to `Action` in `src/app/settings.rs`, and update `Action::ALL` and its length.
2. Give it a `label`, a `group` and a `default_bind`.
3. Handle it with `just_pressed`: in `camera_controls` for global keys, or in `parts::builder_input` for builder keys.

The test `defaults_have_no_conflicts_and_every_key_resolves` catches clashes. Old `settings.json` files pick up the new default automatically (`Settings::fill_missing`).

### Change the bundle format
- Adding **optional** fields is backwards-compatible: give them `#[serde(default)]`.
- For anything that breaks old files, bump `bundle::VERSION`. Newer versions are refused by older apps, with a clear message.
- `bundle::tests` round-trips a whole running demo world. Keep it passing.

### Add a part function
1. Add a variant to `PartFunction` in `src/sim/structure.rs`, with a `label` and a `templates()` entry that has a sourced default.
2. Handle it where the base, craft and power code use functions.
3. Add its fields to `function_fields` in `ui.rs`.
4. Add a validation rule in `Design::validate` if it can be misconfigured.

## Which docs are published

| Files | GitHub | App download |
|---|---|---|
| `README.md`, the user guides, `HOW-IT-WORKS.md` | yes | yes |
| `docs/development.md` | yes | no |
| `plan.md`, `help.md`, `BUGS.md`, `docs/AGENT-HANDOFF-*.md` | no (gitignored) | no |

The repository is public, so keep personal notes and machine-specific paths out of the published files.

## Commits

- Run `cargo test` and `cargo clippy --all-targets` before committing.
- Update the docs in `docs/` when behaviour a user can see changes.
