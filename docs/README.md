# Ad Astra documentation

| If you want to… | Read |
|---|---|
| Take a guided 20-minute tour (desktop or browser) | [Tutorial](tutorial.md) |
| Install it and build your first base or rocket | [Getting started](getting-started.md) |
| Learn every part of the builder | [Builder guide](builder.md) |
| Look up a key or change bindings | [Controls](controls.md) |
| Make your own materials, or move work to another computer | [Materials and sharing](materials-and-sharing.md) |
| Fly crafts and run bases once they are deployed | [Running the simulation](simulation.md) |
| Understand every formula and where each number comes from | [How it works](HOW-IT-WORKS.md) |
| Change the code, add a part, a material or a key | [Development](https://github.com/PyMite6941/ad-astra/blob/main/docs/development.md) |
| Hand off Ad Astra's style and architecture to a companion project | [Small-bodies agent handoff](AGENT-HANDOFF-SMALL-BODIES.md) |

## Where your files are

For source builds, these live in the project folder next to `Cargo.toml`. Installed Windows copies keep them under `%LOCALAPPDATA%\Ad Astra`, so updating or uninstalling the app does not overwrite your work.

| File or folder | What it holds | Created |
|---|---|---|
| `designs/*.json` | designs saved from the builder | on first **Save** |
| `materials.json` | your own materials | when you save one |
| `settings.json` | key bindings and camera speeds | when you change a setting |
| `exports/*.astra.json` | bundles for moving work between devices | on first **Export** |

In source builds, `settings.json` and `exports/` are not committed to git. `materials.json` and `designs/` are, if you choose to commit them.
