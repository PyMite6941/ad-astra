// Fails the build early, with a useful message, if the Rust part hasn't been compiled.
import { existsSync } from "node:fs";

for (const f of ["public/pkg/ad-astra.js", "public/pkg/ad-astra_bg.wasm"]) {
  if (!existsSync(new URL(f, import.meta.url))) {
    console.error(`missing webpage/${f}: run scripts/build-web.sh from the project folder first`);
    process.exit(1);
  }
}
