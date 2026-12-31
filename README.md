# Swarm

A native Rust prototype for exploring a world as a lone survivor. Each game creates a different planet, with continents, seas and climates. The player picks a place on it and explores a detailed area of 512 × 512 tiles on 16 levels, from −8 to +7. Macroquad handles the window, rendering and input. The world, map generation and movement modules run independently of the graphics context, so another view could be added without touching the rules. No browser or web runtime is needed.

At 1280 × 800 logical pixels the starting view spans about 40 columns, and `Tab` shows the whole area. Trees, boulders and open water block movement. Digging, gathering, factories and combat are outside this milestone.

## Planet

A seed from 0 to 65535 decides everything. The same seed gives the same planet, and the same place gives the same area, on every computer. Start with `cargo run --release --locked -- --seed 263` to see a planet again, and add `--area 162,-132` to play in one place directly.

The planet is a map of 512 × 512 tiles. One of its tiles stands for 32 × 32 columns of an area, so an area covers 16 × 16 tiles. The generator follows the order that Dwarf Fortress uses:

- **Plates:** 49 plates carry the continents and the sea, each with its own movement. Where two meet, a long mountain range or a row of islands folds up. Where they part, a valley sinks. Hot spots pour out lava on land and leave rows of volcanic islands in the sea. Ranges that stopped growing long ago are worn down to round hills. Sets of plates that would leave a planet without one of these are drawn again. The sea surrounds the land.
- **Water:** rivers start at mountain springs, wear the land down several times and run downhill to the sea, through lakes.
- **Climate:** it is hot at the equator, in the middle of the map, and cold at the poles and with height. The wind comes from the east or the west depending on the latitude. It fills with rain over the sea, loses it where the ground rises and leaves the far side of the mountains dry. It holds its rain on the way down. Part of the rain dries up before it reaches a river, most of all in hot and dry land.
- **Currents:** the water of the seas turns in circles. In the subtropics it cools and dries the west coasts of the land and warms the east coasts. Closer to the poles it is the other way round. The sea stays frozen near the poles, and the ice can be walked on. Seasons are strong far from the sea and from the equator. For now they are only given as numbers on the planet screen.
- **Regions:** meadow, forest, marsh, steppe, taiga, tundra, ice cap, savanna, desert, jungle, mountain and snowy peaks follow from height, temperature, the warmth of the summer, rain and drainage. Several of these ideas, such as evaporation and dry air on the way down, come from reading [Azgaar's Fantasy Map Generator](https://github.com/Azgaar/Fantasy-Map-Generator) (MIT license). None of its code is used.

## Area

- **Relief and water:** the planet gives the large forms, the coast, the great rivers and lakes, and the climate. Hills, ridges, streams, banks and beaches are added in detail. The sea has no fords, so islands stay out of reach unless ice leads to them.
- **Underground:** the plates also decide the rock, in four kinds of large province on a base of granite: sandstone and limestone under quiet lowlands, slate and gneiss under the young ranges, basalt over sandstone around the hot spots and the sunken valleys, and bare granite under the old worn ranges. Bare mountain ground shows the color of its rock. Caves cover levels −2, −5 and −8, and sloped tunnels join them to the surface.
- **Ore:** it lies in veins inside the rock and never on open ground, and shows in caves and in cliffs that cut a vein. Lowlands have the most coal, mountains the most copper, and bare granite the most gold. Coal only occurs in sandstone and limestone, and gold only in granite.
- **Start:** the suggested area is mild, with forest, meadow, rivers and mountains, and the sea where possible. Trees, berries, fresh water and a cave with iron, copper and coal lie within a short walk. Harsher areas may lack water, or ore in the first cave.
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

On the planet, click or use the arrow keys to move the area, then press Enter or click **Play here**. `V` changes the map: regions, temperature, rain and wind, sea currents, rock, and plates.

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
