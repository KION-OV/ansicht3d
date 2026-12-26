# KIONOV 3D Engine

Render an orthographic view from Rust or embed an interactive 3D viewport in an egui application. The `kionov-ansicht3d` library runs on its own. Your application supplies the geometry and decides what the user can see and edit.

[Integration guide in German](../README.md) · [Examples](../examples/) · [Sample application](../Schaukasten/) · [License](../LICENSE)

![An orange cube, a teal cylinder and a yellow pyramid on a grid, rendered on the CPU](scene.png)

## Render your first scene

Install [Rust with Cargo](https://rustup.rs/) and Git. The first run downloads the locked dependencies. These two examples run without a window or a GPU.

```sh
git clone https://github.com/KION-OV/ansicht3d.git
cd ansicht3d
cargo run --locked --example dreieck
cargo run --locked --manifest-path Schaukasten/Cargo.toml -- --pruefen scene.png
```

The [triangle example](../examples/dreieck.rs) renders a 301 × 201 image, selects the center pixel and checks that the hit belongs to the red triangle at the world origin.

The [sample scene](../Schaukasten/src/main.rs) selects the cube and cylinder and measures 3 m between the two hits. It also checks clipping, layer filters and the rejection of a stale hit after a revision change. It writes the 960 × 640 image shown above. Choose a new output filename each time you run it.

To open the interactive window on a machine with a graphical session, run

```sh
cargo run --locked --manifest-path Schaukasten/Cargo.toml --features fenster -- --fenster
```

## Add it to a Rust project

Copy this entry into the `[dependencies]` section of your `Cargo.toml` to use the pinned 0.2.6 revision.

```toml
ansicht3d = { package = "kionov-ansicht3d", git = "https://github.com/KION-OV/ansicht3d", rev = "342db47db334779bd4dc9381f0f6af35d20c37f1", version = "=0.2.6" }
```

For a different revision, run `python -B Werkzeuge/uebernehmen.py --cargo` in a clean checkout of that revision. The [helper](../Werkzeuge/uebernehmen.py) prints a dependency entry with the version and full commit ID.

| Task | Where to start |
| --- | --- |
| Supply geometry | Build a scene from points, lines and triangles in meters. Attach stable object IDs and source revisions. See the [sample scene data](../tests/Pruefszene.json). |
| Pick an object | Use the [projection example](../examples/projektion.rs) to relate screen coordinates to a world position. Check the source revision before acting on a hit. |
| Embed a viewer | The [window example](../Schaukasten/src/fenster.rs) handles input and drawing. The CPU renderer is available by default. The `gpu` feature adds wgpu support. |
| Inspect a frame | Explore the [building frame](../Schaukasten/examples/rohbau.rs) or the [reinforcement example](../Schaukasten/examples/bewehrung.rs). |

## Development

```sh
cargo test --locked --no-default-features
cargo doc --locked --all-features --no-deps
```

The renderer grew out of [KIONOV.plan](https://github.com/KION-OV/KIONOV.plan). You can build and use it without checking out another KIONOV project. The [full guide](../README.md) covers the scene format, source tracking and the original implementation.

The library and examples use [AGPL-3.0-only](../LICENSE).
