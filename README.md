# Swarm

A native Rust prototype for exploring a world as a lone survivor. Each game creates a different planet, with continents, seas and climates. The player picks a place on it and explores a detailed area of 512 × 512 tiles on 16 levels, from −8 to +7. Macroquad handles the window, rendering and input. The world, map generation and movement modules run independently of the graphics context, so another view could be added without touching the rules. No browser or web runtime is needed.

At 1280 × 800 logical pixels the starting view spans about 40 columns, and `Tab` shows the whole area. Trees, boulders and open water block movement. Digging, gathering, factories and combat are outside this milestone.

## Planet

A seed from 0 to 65535 decides everything. The same seed gives the same planet, and the same place gives the same area, on every computer. Start with `cargo run --release --locked -- --seed 263` to see a planet again, and add `--area 162,-132` to play in one place directly.

The planet is a map of 512 × 512 tiles. One of its tiles stands for 32 × 32 columns of an area, so an area covers 16 × 16 tiles. Each step follows from the ones before it:

- **Plates:** twelve plates carry the continents and the sea bed for three ages, and each age breaks the crust along other lines. Sea bed is born where plates part, sinks deeper as it ages, and dives under its neighbor where they meet, which raises coastal ranges and arcs of volcanoes. Continents that collide slow each other down and fold into high ranges. Ranges of the first ages end up far from any border, worn down to round hills. Hot spots stay in place and leave rows of islands behind them. The largest continent is beginning to break along a sunken valley. Planets that lack one of these are drawn again. The sea surrounds the map.
- **Winds:** they are computed for July and for January from the pressure of the air, which sinks around 30 degrees and rises near the equator and around 60. The belts follow the sun. Land is hotter than the sea in summer and colder in winter, which bends the winds and makes monsoons. The rotation of the planet turns them aside.
- **Currents:** the winds push the water, and the coasts and the rotation close its way into circles in each ocean (the model of Stommel). The water carries its heat along, so currents warm or cool the coasts, and cold water rises where the wind pushes the surface away from the land.
- **Rain:** the air takes up water over the sea, more over warm water, and carries it with the winds of each season. It falls where the air rises, meets cold air or climbs a mountain, and the far side stays dry.
- **Water:** rivers start at mountain springs, wear the land down several times and run downhill to the sea, through lakes. Part of the rain dries up first, most of all in hot and dry land.
- **Climates:** each place gets one of the 30 climates of Köppen, from the temperature and the rain of its summer and its winter.
- **Biomes:** they are those of [Dwarf Fortress](https://dwarffortresswiki.org/index.php/Biome), without its good, evil and savage surroundings. The climate comes first, and height, drainage and salt choose among the biomes that it allows. The limits are those of Dwarf Fortress on its own scales of rain, drainage and temperature. The way from millimeters and degrees to these scales is ours, so that its deserts and grasslands end where those of Köppen do. A glacier also needs a summer that cannot melt it. Mountains under snow and beaches are added.

Simplified: there are two seasons and no months in between, the pressure of the air is a formula and not a full simulation of the atmosphere, the currents have one depth and do not change with the seasons, and storms are only an average. The map is flat, so land near the poles looks as wide as at the equator. The seasons do not pass in the game yet. Ideas such as evaporation and dry air on the way down come from reading [Azgaar's Fantasy Map Generator](https://github.com/Azgaar/Fantasy-Map-Generator) (MIT license), and the exact limits of the biomes from reading [DFHack](https://github.com/DFHack/dfhack) (Zlib license). None of their code is used.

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

On the planet, click or use the arrow keys to move the area, then press Enter or click **Play here**. `V` changes the map: biomes, Köppen climates, temperature, rain and wind in July and in January, drainage, sea currents, rock, and plates.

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
