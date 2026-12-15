# Running the simulation

Once something is deployed, it runs in one shared simulation with a real-time clock (UTC ≈ TT, starting now). The Sun, planets and moons move on their real orbits.

## Time

- **Pause** (Space) stops the clock.
- **Time warp** goes up to 1,000,000×: the buttons in the top bar, or `.` and `,`.
- If the computer can't keep up with the requested warp, the top bar says so, and the simulation runs as fast as it can rather than skipping physics.

## Views

| View | Scale | Use it for |
|---|---|---|
| ☉ Solar system | distances and sizes compressed so everything fits | watching the planets move |
| Near a body | true scale, 1 unit = 1 km | orbits, launches, satellites |
| Base view | true scale in metres, the base on its ground | a deployed base with the real Sun angle |
| 🔧 Builder | metres | building designs |

Click a label to select it.
- In the **Objects** list, **follow** puts the camera behind a craft and keeps it there.
- **visit** opens a base in Base view.
- **✖** removes an object.
- **Reset to demo scenario** brings back the starting set: a launcher on the pad at Cape Canaveral, a weather satellite, a GEO comsat, and the Moon and Mars bases.

## Crafts (spaceships and satellites)

Select a craft to open its **Inspector**.

**State:** altitude, inertial speed, airspeed, vertical speed, mass, non-gravity acceleration, air density, dynamic pressure and angle of attack.

**Forces (this instant):** the forces acting on the craft right now, each with its formula. Most can be switched off to see what each one does.
- gravity
- third-body (tidal) pull
- thrust
- drag
- aerodynamic normal force
- ground normal force while landed

**Orbit:** periapsis and apoapsis altitude, eccentricity, inclination, period and specific energy.

**Engines & Δv:** throttle, mass flow and Isp at the current air pressure, plus the Δv left (ideal, in vacuum).

**Autopilot:**

| Button | What it does |
|---|---|
| Engines off | coast, nose prograde |
| Launch to orbit | climbs vertically, pitches over, coasts to apoapsis, then circularises at the target altitude |
| Burn | points prograde, retrograde, radial or normal, and burns a chosen Δv |
| Station-keep | burns prograde whenever the mean altitude drops 5 km below target (for satellites in drag) |
| Take manual control | throttle, pitch and heading by hand |

When a stage's tanks run dry, it is dropped and the next stage lights. If nothing is left, the craft coasts.

**Sunlight, UV & power:** solar flux, shadow, UV dose, power generated against the load, battery level, and crew days of supplies left.

**Storage:** every tank's level, between its reserve and its capacity.

The **Event log** lists launches, staging, pitch-over, burns and landings.

## Bases

Select or **visit** a base. The tabs:

| Tab | Shows |
|---|---|
| Overview | local gravity, mass and weight, ground force, pressurised volume, Sun elevation, power and battery, cabin pressure, O₂ and CO₂ partial pressures against their limits, UV dose, and every store's level |
| Structure | every part's mass, the load it carries, ground force, bearing pressure, factor of safety (strength and Euler buckling), wall tension in pressurised parts, and UV per year |
| Oxygen | each oxygen source's cost per kg (algae reactors included), the cheapest mix, each life-support machine's production and consumption, plus hourly charts of cabin O₂ and CO₂, the O₂ tank and water |
| Power | generation over one solar day from the real Sun position, and the battery charge (hourly, live) |
| Farm | crop yield, light, water, LED energy and O₂ from each grow area, plus a calculator for "how much space do I need" |
| Plan | the life-support planner: how much of each machine, crop and algae to use so the crew gets its O₂, its CO₂ removed and the share of food you choose, at the least power or water. ✔ marks what is already built; the rest are suggestions |
| Log | the base's event log |

Warnings appear at the top in orange. The structural and power report is worked out when the base is deployed. Click **re-analyse** to redo it for the current Sun position (for example, after warping to another season).

In Base view the Sun is placed where it really is for that latitude, longitude and time, so you can watch day and night and the shadows move.

## Structure diagram

Press **G** in Base view to draw the base you are viewing, or in the Builder to draw the design you're editing. See the [builder guide](builder.md#structure-diagram-g).
