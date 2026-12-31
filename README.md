# Swarm

A native Rust prototype for exploring a map as a lone survivor. Each game creates a different map of 512 × 512 tiles on 16 levels, from −8 to +7. Macroquad handles the window, rendering and input. The world, map generation and movement modules run independently of the graphics context, so another view could be added without touching the rules. No browser or web runtime is needed.

At 1280 × 800 logical pixels the starting view spans about 40 columns, and `Tab` shows the whole map. Trees, boulders and open water block movement. Digging, gathering, factories and combat are outside this milestone.

## World

A seed from 0 to 65535 decides everything, and the same seed gives the same map on every computer. The top left corner shows it. Start with `cargo run --release --locked -- --seed 263` to play a map again.

- **Plates:** nine plates carry the land, each with its own movement. Where two meet, a long mountain range folds up. Where they part, a valley sinks and its rivers fill lakes. A hot spot pours out lava, and ranges that stopped growing long ago are worn down to round hills. Sets of plates that would leave a map without one of these are drawn again.
- **Relief and water:** the generator then follows the order that Dwarf Fortress uses. Height comes first, then rain. Rivers wear the land down several times, start at mountain springs and run downhill to the edge of the map, through lakes. The rain is then set again: wind from the west leaves it on rising ground and keeps the far side dry. One edge of the map, north or south, is colder.
- **Regions:** they follow from height, rain, temperature and drainage. High or steep ground is bare rock, under snow where it is cold. Marshes, with reeds and clay, only lie on the lowest flat ground, next to water. Forests grow where it is wet and meadows where it is dry.
- **Underground:** the plates also decide the rock, in four kinds of large province on a base of granite: sandstone and limestone under quiet lowlands, slate and gneiss under the young ranges, basalt over sandstone around the hot spot and the sunken valleys, and bare granite under the old worn ranges. Bare mountain ground shows the color of its rock. Caves cover levels −2, −5 and −8, and sloped tunnels join them to the surface.
- **Ore:** it lies in veins inside the rock and never on open ground, and shows in caves and in cliffs that cut a vein. Lowlands have the most coal, mountains the most copper, and bare granite the most gold. Coal only occurs in sandstone and limestone, and gold only in granite.
- **Start:** a meadow or a light wood with trees, berries, water and a cave within a short walk. That cave has iron, copper and coal.
- **Distance:** deposits grow larger and richer away from the start. A deposit is poor, fair or rich, and shows more pieces when richer.

The generator is in `src/mapgen`. The map is stored in pieces of 32 × 32 columns, so that it can be extended later. The size, the number of levels and the amounts are first guesses to adjust by playing.

## Levels

Every cell of every level holds air, solid rock, a floor or a ramp, so a cave can lie under walkable ground. Ramps are the only way to change level. Their arrows point uphill.

The map is seen from above at a slight tilt. Outdoors the whole landscape shows, hills included, and high ground turns transparent where it hides the player. Under a roof the ground is cut at the player's level, so that the cave is visible.

`R` and `F` cut the ground at a chosen level. Solid ground there appears as a dark cut that hides what is above it. Lower levels stay visible through open air and look much dimmer with depth. The list on the right lights the viewed level and puts a dot next to the player's.

## Run

Install Rust through rustup. In this directory run `cargo run --release --locked`. The toolchain file selects Rust 1.85.1. On macOS, install the Xcode command line tools for the linker.

On Apple Silicon, run `bash build-mac.command` to create the app and reveal it in Finder. The archive is saved as `dist/Swarm-macOS-arm64.zip`. The **Swarm native** workflow produces a **Swarm-macOS-arm64.zip** artifact. Extract the ZIP to get Swarm.app. The app is ad hoc signed for local testing and has no Apple notarization.

## Controls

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
| Tab | Show or hide the world map |
| N | Generate the next seed and reset the player |

## Checks

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo test --workspace --locked
cargo build --release --locked
```

After a change to the generator, also run `cargo test --locked many_maps -- --ignored`, which checks the start of 200 maps.

All first-party targets, including tests, inherit the lint rules in Cargo.toml. Warnings, unsafe code, Clippy all, pedantic, nursery, unchecked integer arithmetic, unchecked indexing, panic-prone shortcuts, unfinished code and debugging macros are denied. Keep changes formatted and test new simulation behavior with deterministic seeds. Document any necessary exception at the narrowest scope with a reason. Do not disable lint groups.

The native executable accepts `--smoke-test` to open a window, render one frame and quit. This needs a graphical session. macOS uses Metal. CI detects device availability before testing the Mac window and explicitly reports a missing GPU. A separate Linux job exercises rendering through Mesa and Xvfb on every run.
