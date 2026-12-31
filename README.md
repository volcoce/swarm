# Swarm

A native Rust prototype for exploring a 129 × 129 hex map as a lone survivor. Macroquad handles the window, rendering and input. The world and movement modules run independently of the graphics context. No browser or web runtime is needed.

At 1280 × 800 logical pixels the starting view spans about 40 columns. The clearing, ore patches, wooded areas and bridge give the player landmarks. Iron, copper and coal deposits are walkable. Trees, rocks and open water block movement. Gathering, factories and combat are outside this first milestone.

## Run

Install Rust through rustup. In this directory run `cargo run --release --locked`. The toolchain file selects Rust 1.85.1. On macOS, install the Xcode command line tools for the linker.

On Apple Silicon, run `bash build-mac.command` to create the app and reveal it in Finder. The archive is saved as `dist/Swarm-macOS-arm64.zip`. The **Swarm native** workflow produces a **Swarm-macOS-arm64.zip** artifact. Extract the ZIP to get Swarm.app. The app is ad hoc signed for local testing and has no Apple notarization.

## Controls

| Input | Action |
| --- | --- |
| Arrow keys | Tap for one step or hold to walk. Combine horizontal and vertical keys for diagonals. |
| Left click | Walk to a tile along a shortest accessible path. An arrow takes over after the current step. |
| Right drag | Pan |
| Scroll or + / − | Zoom |
| 0 / Space | Restore initial zoom / follow the player |
| G / H | Toggle the grid / pause and display controls |
| Esc | Finish the current step and clear the route |
| N | Generate the next seed and reset the player |

## Checks

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo test --workspace --locked
cargo build --release --locked
```

All first-party targets, including tests, inherit the lint rules in Cargo.toml. Warnings, unsafe code, Clippy all, pedantic, nursery, unchecked integer arithmetic, unchecked indexing, panic-prone shortcuts, unfinished code and debugging macros are denied. Keep changes formatted and test new simulation behavior with deterministic seeds. Document any necessary exception at the narrowest scope with a reason. Do not disable lint groups.

The native executable accepts `--smoke-test` to open a window, render one frame and quit. This needs a graphical session. macOS uses Metal. CI detects device availability before testing the Mac window and explicitly reports a missing GPU. A separate Linux job exercises rendering through Mesa and Xvfb on every run.
