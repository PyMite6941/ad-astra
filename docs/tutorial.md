# Tutorial

This takes about 20 minutes. You'll look around the solar system, launch a rocket, visit the Moon base, add algae and bacteria to it, let the planner work out its life support, and save your work.

Everything works the same in the **desktop app** and the **web page**. Where they differ, the step says so.

## 0. Open Ad Astra

| | Desktop app | Web page |
|---|---|---|
| Get it | install it from the [latest release](https://github.com/PyMite6941/ad-astra/releases/latest) ([details](getting-started.md#1-install)) | open <https://ad-astra-weld.vercel.app> in a current Chrome, Edge, Firefox or Safari |
| Start it | Start menu / Applications / applications menu → **Ad Astra** | the page downloads the app (about 18 MB) and starts it; later visits are faster |
| Your files | a folder on your computer | stored in this browser only; use the **Files** button to download or import them |

On the web page, **click the 3D view once** so it gets keyboard focus. The keys below won't work until you do.

## 1. Look around

1. You start in **☉ Solar system** view. Distances and sizes are squashed so every planet fits on screen.
2. **Scroll** to zoom, **left-drag** to orbit, **right-drag** to pan. Hold **Shift** for fine moves, **Alt** for fast.
3. Click a planet's label to select it, then press **F** to focus the camera on it. **Home** resets the camera.
4. In the top bar, switch the view to **Near a body → Earth**. This view is true scale (1 unit = 1 km), so satellites and orbits look the way they really are.
5. Press **F1** at any time for **Help**. It lists every key, including any you've rebound.

## 2. Make time go faster

1. The clock in the top bar starts at the real time now. Press **Space** to pause or run.
2. Press **.** a few times to speed up time (10×, 100×, … up to 1,000,000×) and **,** to slow down.
3. At 10,000× near Earth, you can watch the weather satellite go round its polar orbit and the comsat sit over one spot.
4. If your computer can't keep up, the top bar says so. The simulation then runs as fast as it can instead of skipping physics.

Set the warp back to **1×** before the next step.

## 3. Launch a rocket

The starting scenario has a launcher on the pad at Cape Canaveral. It's already programmed to fly to a 200 km orbit.

1. In the **Objects** list (left), find **TSL-2 launcher** and click **follow**. The camera moves behind it.
2. Click the launcher to open its **Inspector**. If it isn't climbing yet, press **Launch to orbit** under **Autopilot**.
3. Speed up to 10× or 100×. Watch the Inspector:
   - **State:** altitude and speed climb. Air density and dynamic pressure rise, then fall as it leaves the atmosphere.
   - **Forces:** gravity, thrust, drag and the aerodynamic force, each with its formula. Untick one to see what the rocket does without it.
   - **Engines & Δv:** Isp goes up as the air thins.
4. When a stage runs dry, it's dropped and the next one lights. The **Event log** records it.
5. The autopilot coasts to the top of the climb and burns to circularise. The **Orbit** section then shows periapsis and apoapsis close to 200 km.

To start again, click **Reset to demo scenario** under Objects.

## 4. Visit the Moon base

1. In **Objects**, find **Shackleton Outpost** (near the Moon's south pole) and click **visit**. Base view opens with the Sun where it really is for that place and time.
2. Go through the tabs in the base panel:

| Tab | Look for |
|---|---|
| Overview | O₂ and CO₂ partial pressures against their limits, power and battery, every store's level |
| Structure | each part's load and factor of safety; the regolith berm on the habitats |
| Oxygen | each oxygen source's power cost per kg, and hourly charts of cabin O₂ and CO₂ |
| Power | the solar tower's output over a day; near the pole, the Sun stays low on the horizon |
| Farm | the greenhouse and grow beds: yield, light, water, LED energy and O₂ |
| Plan | the life-support planner (step 5 uses it) |
| Log | everything that happened at the base |

3. Warnings appear in orange at the top. Speed time up to 1,000× and watch the store levels and charts move.

## 5. Add algae and bacteria to the base

1. Click **🔧 Builder** in the top bar. In the Toolbox, under **Presets**, click **Shackleton Outpost** to load a copy of the base.
2. In **Add part**, set **Place** to *On the ground*. Each new part then lands on the ground just past the rest of the base.
3. Choose the **Life support** category and click:
   - **Algae photobioreactor:** algae under LEDs. They take CO₂ out of the air and make O₂ and food.
   - **Waste bioreactor:** bacteria break down the farm's leftover stems and leaves. They use some O₂ and give back CO₂ and water for the plants and algae.
4. Click the photobioreactor. Its properties show the O₂, CO₂, food and power it works out from the light. Its settings (light level, hours lit, photons per O₂, share of light used) can all be edited. Values marked ASSUMPTION are guesses you can replace with real numbers.
5. Check **Design summary & deploy** (right) and fix anything listed in orange.
6. Rename the design (for example "Shackleton with algae"), click **💾 Save**, choose **Moon**, latitude **−89.4**, longitude **0**, and click **🚀 Deploy**.

### Let the planner do the sums

1. **visit** your new base and open the **Plan** tab.
2. The planner chooses how much of each option to use (electrolysis, scrubbers, each crop, algae) so the crew gets enough O₂, has its CO₂ removed and grows the food you ask for:
   - **Goal:** *least power* or *least water*.
   - **Food grown at the base:** drag from 0 % to 100 % and watch crops and algae appear in the plan.
   - **Grow area allowed:** more floor space lets it choose plants that need less power per kg of food.
3. Options marked **✔** are already built. **To build this plan, add: …** lists the rest. If nothing fits the base's power, an orange warning says so, and the plan shown ignores the power limit.

[How it works](HOW-IT-WORKS.md#algae-and-bacteria-biors) explains every formula behind this, and where each number comes from.

## 6. Save and share your work

- **Save / Load:** in the Builder, **💾 Save** keeps a design and **📂 Load** opens it again.
- **Export:** press **F6** (or **Export / import** in Navigate) to bundle designs, materials, settings and even the whole simulation into one `.astra.json` file.
  - Desktop: the file goes in the `exports` folder. The window has a button to open that folder.
  - Web page: click **Files** (bottom right), then **Download** next to the export.
- **Import:** on the other device, open **F6 → Import**. On the web page, first put the file into the browser with **Files → Import a file**.
- The web page keeps everything in the browser's storage (about 5 MB). Clearing site data deletes it, so export anything you want to keep.

## Next

- [Builder guide](builder.md): placement, tools, stages, the structure diagram
- [Running the simulation](simulation.md): autopilots, burns, every base panel
- [Controls](controls.md): every key, and how to rebind them
- [Materials and sharing](materials-and-sharing.md): make your own materials
