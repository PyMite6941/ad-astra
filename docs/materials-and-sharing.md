# Materials and sharing

## Materials (M)

Every part has a material. The material sets the part's mass (density × material volume) and the stresses it can take. Open the **Materials** window with **M** or the button in Navigate.

- **Built-in materials** come first:
  - Aluminium 6061 and 2219, Ti-6Al-4V, stainless 304, Inconel 718
  - CFRP, Vectran, HDPE, Kapton, fused silica, polycarbonate
  - regolith (loose, sulfur concrete, sintered brick), water ice, concrete

  They are read-only, and each shows a trust badge (see below).
- **Your materials** follow, marked ★.

### Making your own

1. Select any material and click **Duplicate as my material**, or **Duplicate** on one of yours.
2. Edit it:
   - id (what design files store), name
   - density, Young's modulus, Poisson's ratio
   - yield, ultimate and compressive strength
   - service temperature range
   - UV transmittance and UV dose limit
   - brittle, confidence, and a note (put your source here)
3. Click **💾 Save material**. Parts using it update immediately. It is saved to `materials.json`.

Values are shown in everyday units (MPa, GPa, K, %) and stored in SI units. A material can't be saved while it breaks a rule; the problems are listed in orange. The rules are the same ones every built-in passes:
- density and stiffness above 0
- Poisson's ratio in [0, 0.5)
- ultimate strength ≥ yield strength
- minimum temperature below maximum temperature
- UV transmittance between 0 and 1
- strengths ≥ 0, with at least one above 0 (fabric has no compressive strength, loose soil has no tensile strength)

**Use on the selected part** applies it in the builder. **Delete** removes one of yours. If parts still use it, they fall back to aluminium until you choose another material.

### Trust badges

| Badge | Meaning |
|---|---|
| standard | defined or well-measured value |
| handbook | typical datasheet value; real parts vary by supplier and temper |
| approx — verify | literature value; check it before relying on it |
| ASSUMPTION — edit | chosen so the sim can run; no source behind it |

A copied material starts as **ASSUMPTION**. Change it only when you have a source, and put that source in the note.

## Moving work between computers (F6)

**Export / import** (F6, or the button in Navigate) packs your work into one file, `exports/<name>.astra.json`.

### Export

Tick what to include:
- **Design open in the builder**
- **Saved designs** in `designs/`
- **Running simulation:** the clock, the time warp, and every craft and base with its full state (position, velocity, fuel per tank, battery, cabin gases, autopilot, event log)
- **All my materials**, even ones no design uses. Materials that a design *does* use are **always** included, built-ins too, so the other computer calculates with the same numbers.
- **Settings:** key bindings and camera speeds

Add a description, choose a file name and click **⬆ Export**. **📂 Open exports folder** shows the file.

### Moving the file

Use a USB stick or e-mail, or let OneDrive (or any sync tool) sync the `exports/` folder.

### Import

On the other computer, open **Export / import**. Then either:
- click the file under *In ./exports*,
- paste a path into *Or any file* and click **Open**, or
- drag the file onto the app window.

A preview shows what's inside and what will happen. Choose your options, then click **⬇ Import**.

| What's in the file | What happens |
|---|---|
| a material that's new here | added to your materials |
| a material identical to one here | reused |
| same id, **different numbers** | imported as `<id>_imported`, and the imported designs use it. Your own stays untouched. Or choose *replace mine* (only for your materials, never built-ins). |
| designs | saved to `designs/`. A *different* design with the same name is kept, and the import gets a "(2)" suffix. **Open in builder** buttons appear. |
| simulation | *replace my simulation*, *add objects to mine*, or *skip* |
| settings | only applied if you tick *Use its settings* |

Importing the same file twice doesn't create duplicates.

### How exact is it?

Every number is read back **bit-for-bit identical**, so the imported flight starts in exactly the same state. After that, each computer advances the simulation by its own frame times, so two machines running side by side will agree closely but not perfectly.

A file made by a **newer** version of Ad Astra is refused, with a message asking you to update (`./update.sh`). It is never half-read.

### Dragging files onto the window

- an `.astra.json` bundle → the import preview opens
- a single design `.json` → it opens in the builder
