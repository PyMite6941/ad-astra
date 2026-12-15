# Builder guide

The builder is where you make spaceships, satellites and bases out of parts. To open it, click **🔧 Builder** in the top bar. Units are metres, **+Y is up**, and the ground is at y = 0. The grid is 1 m.

## The windows

| Window | Where | What it's for |
|---|---|---|
| **Toolbox** | top left | tools, snap, adding parts, actions on the selected part, new / preset / save / load |
| **Explorer** | bottom left | every part, grouped into folders; click to select |
| **Properties** | top right | everything about the selected part |
| **Design summary & deploy** | bottom right | totals, warnings, and putting the design into the simulation |
| **Structure diagram** (G) | floating | 2D engineering drawing of loads and safety |

## Adding parts

The **Add part** section of the Toolbox has two rows of choices, then the part buttons.

**Place** decides where a new part goes:

| Place | Result |
|---|---|
| *On top* | stacked on the selected part, centred, touching its top |
| *Below* | hanging under the selected part, centred, touching its bottom (an engine under a tank) |
| *Beside* | against the selected part's +X side, bottoms level |
| *On the ground* | on the ground, just past the rest of the design |

With nothing selected, new parts always go on the ground beside the design.

The new part becomes the selection, so you can build a stack by clicking parts one after another.

**Categories** (hover a button to see what it is):

| Category | Parts |
|---|---|
| Basic | plain 2 m shapes: Block, Wedge, Cylinder, Sphere, Cone, Dome (aluminium shell, no function) |
| Structure | Beam, Floor plate, Landing leg, Nose cone, Regolith berm |
| Propulsion | Engine, Propellant tank, Small propellant tank |
| Power | Solar panel, Sun-tracking solar tower, Battery, Fission reactor, RTG |
| Life support | Habitat module, Crew capsule, Greenhouse dome, Grow bed, Algae photobioreactor, Waste bioreactor, CO₂ scrubber, Electrolyzer, Sabatier reactor, MOXIE O₂ maker, Ice miner |
| Storage | O₂, N₂, Water, H₂, CH₄ and CO₂ tanks, Food store |

Catalog parts come ready to use: shape, size, material, wall thickness and function are already set. **Tank capacities are computed from the tank's inside volume**, so a catalog tank is never over-full. The numbers come from the presets and the Function defaults; [How it works](HOW-IT-WORKS.md) gives their sources. Treat them as starting points and edit them.

## Selecting and changing parts

- **Select:** click a part in the 3D view, or click its name in the Explorer.
- **Tools** (keys 1–4): **Select** (no handles), **Move**, **Scale**, **Rotate**.

| Handle | Tool | Drag to… |
|---|---|---|
| arrows | Move | move along that world axis |
| stubs | Scale | grow or shrink that face; the **opposite face stays put** |
| rings | Rotate | rotate about that axis |

**Snap** (Toolbox) sets the grid step in metres and the angle step in degrees. Set either to 0 to turn snapping off. You can always type exact numbers in Properties.

**Actions on the selected part** (Toolbox buttons; the keys are defaults and can be rebound):

| Button | Key | Does |
|---|---|---|
| Duplicate | Ctrl+D | copy, shifted along X |
| Mirror | Ctrl+M | copy on the other side of the X = 0 centre line, mirrored (for pairs of legs, panels, side tanks) |
| Drop down | B | lowers the part until it rests on the part below it, or on the ground |
| Turn 90° | R | rotate 90° about the vertical axis |
| Tip 90° | T | rotate 90° about X (stand a cylinder up or lay it down) |
| Delete | Delete | remove the part |
| Undo / Redo | Ctrl+Z / Ctrl+Y | every finished change is one undo step |

The yellow **💡 tip** line under these buttons tells you what to do next. For example, it warns when the selected part is floating.

## Properties

- **Name, Folder:** the folder groups parts in the Explorer. Rockets use folders such as "Stage 1".
- **Shape, Colour, Size, Pos, Rot:** size is the bounding box in metres; rotation is in degrees.
- **Anchored:** held by something the sim doesn't model (bolted to bedrock, a tower guy-wire). It is never reported as unsupported.
- **Stage:** for rockets. The **highest stage fires first** and is dropped when its tanks are empty. An engine only draws from tanks in its own stage.
- **Material:** sets mass and strength. The material's numbers and trust badge are shown below it. Make your own with **M** ([Materials](materials-and-sharing.md)).
- **Hollow (shell)** and wall thickness: tanks and habitats must be hollow. Thin walls are lighter but weaker.
- **Equipment inside:** mass of things in the part that aren't modelled separately, such as pumps or electronics.
- **Function:** what the part does: Tank, Engine, Habitat, Solar panel, Battery, a reactor, a life-support machine, Farm or Payload. Each has its own fields. For a tank, **Fill to size** sets capacity to exactly what the part holds and starts it full. If the capacity is too big, the panel tells you how much fits.
- **Derived values:** volume, surface, material volume, inside volume and masses update as you type.

## Design summary & deploy

- **Totals:** part count, mass, crew and centre of mass.
- **Spaceships and satellites:** the drag coefficient and the stage firing order.
- **Bases:** the cabin O₂ fraction.
- **Constant power load:** in watts.
- **Warnings:** each one that names a part has a **select** button that jumps to it. You can't deploy until there are none. Common ones:
  - a spaceship with no engine
  - an engine with no propellant tank in its stage
  - a tank that holds more than fits
  - a habitat that isn't hollow
  - a wall thicker than half the part
- **Deploy:**
  - **Bases** go on a surface: pick the body, latitude and longitude.
  - **Crafts** go *On the surface* (a launch pad) or *In orbit*, set by periapsis, apoapsis and inclination.
  - Gas giants have no surface.

## Stages (rockets)

1. Build the upper stage first and give its parts **Stage 0**.
2. Below it, build the first stage and give its parts **Stage 1**. Higher numbers fire first.
3. Each stage needs at least one Engine and a Propellant tank **in the same stage**.

The **TSL-2 launcher** preset is a worked example. Load it from *Presets*.

## Structure diagram (G)

A 2D drawing of the design under test, shown from the side, front or top:
- **Colours:** each part is coloured by factor of safety, load, bearing pressure or UV life.
- **Load paths:** orange arrows show where each part's weight goes.
- **Forces:** weight and ground-reaction arrows.
- **Pressurised walls:** cyan arrows show tension.

Choose the body and the latitude and longitude it is tested at. It re-tests as you edit. Hover a part for its numbers; click to select it. The legend checks that the forces balance (ΣN = ΣW) and names the weakest part.

## Saving, loading, presets

- **💾 Save** writes `designs/<name>.json`, a readable JSON file you can edit by hand. **📂 Load** lists the saved files.
- **Presets:** TSL-2 launcher, EO-1 weather sat, GEO comsat, Shackleton Outpost (Moon) and Jezero Station (Mars).
- **Dragging a design `.json` onto the window** opens it in the builder.
- To give a design to someone else, or use it on another computer, use **Export / import** (F6): see [Materials and sharing](materials-and-sharing.md).
