# Swarm

A native Rust prototype for exploring a world as a lone survivor. Each game creates a different planet, with continents, seas and climates. The player picks a place on it and explores a detailed area of 512 × 512 tiles on 16 levels, from −8 to +7. Macroquad handles the window, rendering and input. The world, map generation and movement modules run independently of the graphics context, so another view could be added without touching the rules. No browser or web runtime is needed.

At 1280 × 800 logical pixels the starting view spans about 40 columns, and `Tab` shows the whole area. Trees, boulders and open water block movement. Digging, gathering, factories and combat are outside this milestone.

## Planet

A seed from 0 to 65535 decides everything. The same seed gives the same planet, and the same place gives the same area, on every computer. Start with `cargo run --release --locked -- --seed 263` to see a planet again, and add `--area 162,-132` to play in one place directly.

The planet is a map of 512 × 512 tiles. One of its tiles stands for 32 × 32 columns of an area, so an area covers 16 × 16 tiles. Each step follows from the ones before it:

- **Plates:** twelve plates carry the continents and the sea bed for three ages, and each age breaks the crust along other lines. Sea bed is born where plates part, sinks deeper as it ages, and dives under its neighbor where they meet, which raises coastal ranges and arcs of volcanoes. Continents that collide slow each other down and fold into high ranges. Ranges of the first ages end up far from any border, worn down to round hills. Hot spots stay in place and leave rows of islands behind them. The largest continent is beginning to break along a sunken valley. Planets that lack one of these are drawn again. The sea surrounds the map.
- **Winds:** they are computed for July and for January from the pressure of the air, which sinks around 30 degrees and rises near the equator and around 60. The belts move toward the air that holds the most heat and moisture, which lies far inland in summer over a wide continent. Land is hotter than the sea in summer and colder in winter, and rain heats the air above it. The air answers to this heat over thousands of kilometers, which bends the winds and makes monsoons, and rain and winds are computed three times in turn. The rotation of the planet turns them aside, and the air goes around mountains. The map shows one day of each season, with its storms.
- **Currents:** the winds push the water, and the equation of its vorticity is followed step by step on a grid of 256 × 256. Wide circles form in each ocean, with narrow and fast currents along its western side that bend and shed eddies. The water carries its heat along, so currents warm or cool the coasts, and cold water rises where the wind pushes the surface away from the land.
- **Temperature:** it follows the latitude, the height, the currents and the way the air has come. West coasts have mild winters and the east of a continent has harsh ones.
- **Rain:** the air takes up water over the sea, more over warm water, and carries it with the winds of each season. It falls where the air rises, meets cold air or climbs a mountain, and air that comes down on the far side stays dry for a while. High pressure, cold water and air that flows toward the equator hold it back.
- **Water:** rivers rise on high ground, wear the land down several times and run downhill to the sea, through lakes. Part of the rain dries up first, most of all in hot and dry land.
- **Climates:** each place gets one of the 30 climates of Köppen, from the temperature and the rain of its summer and its winter.
- **Biomes:** they are those of [Dwarf Fortress](https://dwarffortresswiki.org/index.php/Biome), without its good, evil and savage surroundings. The climate comes first, and height, drainage and salt choose among the biomes that it allows. The limits are those of Dwarf Fortress on its own scales of rain, drainage and temperature. The way from millimeters and degrees to these scales is ours, so that its deserts and grasslands end where those of Köppen do. A glacier also needs a summer that cannot melt it. Mountains under snow and beaches are added.

Simplified: there are two seasons and no months in between, the pressure of the air is a formula and not a full simulation of the atmosphere, the currents have one depth and do not change with the seasons, and the storms on the maps of the wind are drawn from noise and do not move the rain. The map is flat, so land near the poles looks as wide as at the equator. The seasons do not pass in the game yet. Ideas such as evaporation and dry air on the way down come from reading [Azgaar's Fantasy Map Generator](https://github.com/Azgaar/Fantasy-Map-Generator) (MIT license), and the exact limits of the biomes from reading [DFHack](https://github.com/DFHack/dfhack) (Zlib license). None of their code is used.

## Earth

`E` on the planet, or `cargo run --release --locked -- --earth`, opens the real Earth. Only its relief, its sea bed and its plates are given. Winds, currents, temperature, rain, climates, rivers and biomes come from the same rules as everywhere else, with no special case. The constants of these rules were adjusted on it, so the results below show how well the rules can fit. To test the rules on ground that they had not seen, the constants were also adjusted from a random start on Europe, Africa, Asia and Oceania alone. They reached 80 % there, and then 72 % on the two Americas (61 % before). That is the better guess for another planet. With two seasons only, the real temperature and rain would themselves give 92 %.

| Compared with measurements | Result |
| --- | --- |
| Main group of Köppen, without Antarctica | right on 77 % of the land |
| Exact climate among 30, without Antarctica | right on 47 % of the land |
| Temperature of the year | 2.3 °C off on average |
| Rain of the year | 855 mm on average for 795 mm measured, 427 mm off in a given place |
| Wind over the sea, where it blows over 3 m/s | within 45 degrees on 83 % of the sea in July and in January |
| Strong currents away from the equator | within 45 degrees on 74 % of their surface |
| Family of biomes | right on 49 % of the land |

Known faults: Somalia, northern China and Patagonia are too wet, the summer rain of India stops too far south, summers are too wet and winters too dry in eastern North America and southern China, the Mediterranean lacks its dry summer, and the sea off Peru, California and Namibia is not cold enough. Great rivers often take another way than the real ones, because one tile is up to 78 km wide. Rock is guessed from the relief. The movement of plates cannot be tested from the Earth of today. Instead, four planets of our own were compared with it: they have about the same share of land and of high ground, but no plateau as high as Tibet.

The relief in `src/mapgen/earth.png` is a mean of ETOPO1 (NOAA, public domain), and its plates come from PB2002 (Bird, 2003). The measurements are not in the repository: temperature and rain from CRU CL 2.0 (New et al., 2002), climates from Beck et al. (2023, CC BY 4.0), winds from QuikSCAT, sea temperature from ERSST v5, currents from OSCAR, rivers from Natural Earth, and biomes from Ecoregions 2017 (Resolve, CC BY 4.0).

## Area

- **Relief and water:** the planet gives the large forms, the coast, the great rivers and lakes, and the climate. Hills, ridges, streams, banks and beaches are added in detail. The sea has no fords, so islands stay out of reach unless ice leads to them.
- **Underground:** the plates also decide the rock, in four kinds of large province on a base of granite: sandstone and limestone under quiet lowlands, slate and gneiss under the young ranges, basalt over sandstone around the volcanoes and the sunken valleys, and bare granite under the old worn ranges. Bare mountain ground shows the color of its rock. Caves cover levels −2, −5 and −8, and sloped tunnels join them to the surface.
- **Ore:** it lies in veins inside the rock and never on open ground, and shows in caves and in cliffs that cut a vein. Lowlands have the most coal, mountains the most copper, and bare granite the most gold. Coal only occurs in sandstone and limestone, and gold only in granite.
- **Start:** the suggested area is mild, with forest, open land, rivers and mountains, and the sea where possible. Trees, berries, fresh water and a cave with iron, copper and coal lie within a short walk. Harsher areas may lack water, or ore in the first cave.
- **Distance:** deposits grow larger and richer away from the start. A deposit is poor, fair or rich, and shows more pieces when richer.

The generator is in `src/mapgen`. The map is stored in pieces of 32 × 32 columns, so that it can be extended later. The sizes, the number of levels and the amounts are first guesses to adjust by playing.

## Levels

Every cell of every level holds air, solid rock, a floor or a ramp, so a cave can lie under walkable ground. Ramps are the only way to change level. Their arrows point uphill.

The map is seen from above at a slight tilt. Outdoors the whole landscape shows, hills included, and high ground turns transparent where it hides the player. Under a roof the ground is cut at the player's level, so that the cave is visible.

`R` and `F` cut the ground at a chosen level. Solid ground there appears as a dark cut that hides what is above it. Lower levels stay visible through open air and look much dimmer with depth. The list on the right lights the viewed level and puts a dot next to the player's.

## Run

Install Rust through rustup. In this directory run `cargo run --release --locked`. The toolchain file selects Rust 1.85.1. On macOS, install the Xcode command line tools for the linker.

On Apple Silicon, run `bash build-mac.command` to create the app and reveal it in Finder. The archive is saved as `dist/Swarm-macOS-arm64.zip`. The **Swarm native** workflow produces a **Swarm-macOS-arm64.zip** artifact. Extract the ZIP to get Swarm.app. The app is ad hoc signed for local testing and has no Apple notarization.

## Controls

On the planet, click or use the arrow keys to move the area, then press Enter or click **Play here**. `V` changes the map: biomes, Köppen climates, temperature, wind on a day in July and in January, rain in July and in January, drainage, sea currents, rock, and plates.

| Input | Action |
| --- | --- |
| Arrow keys | Tap for one step or hold to walk. Combine horizontal and vertical keys for diagonals. Walk toward a ramp's arrows to climb. |
| Left click | Walk to a tile along a shortest accessible path, on any level. An arrow takes over after the current step. |
| R / F, or Page Up / Page Down | Cut the view one level up / down. Walking or Space returns to the player's view. |
| Right drag | Pan |
| Scroll or + / − | Zoom |
| 0 / Space | Restore initial zoom / follow the player |
| G / H | Toggle the grid / pause and display controls |
| Esc | Finish the current step and clear the route |
| Tab | Show or hide the map of the area |
| V | On the planet, show another map |
| P | Show the planet, to choose another area. This starts over there. Esc returns to the game. |
| N | Create the next planet |
| E | On the planet, open the real Earth |

## Checks

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo test --workspace --locked
cargo build --release --locked
```

After a change to the generator, also run `cargo test --locked many_maps -- --ignored`, which checks the suggested start on 200 planets.

All first-party targets, including tests, inherit the lint rules in Cargo.toml. Warnings, unsafe code, Clippy all, pedantic, nursery, unchecked integer arithmetic, unchecked indexing, panic-prone shortcuts, unfinished code and debugging macros are denied. Keep changes formatted and test new simulation behavior with deterministic seeds. Document any necessary exception at the narrowest scope with a reason. Do not disable lint groups.

The native executable accepts `--smoke-test` to open a window, render one frame and quit. This needs a graphical session. macOS uses Metal. CI detects device availability before testing the Mac window and explicitly reports a missing GPU. A separate Linux job exercises rendering through Mesa and Xvfb on every run.
