# forge

> **Status: frozen on 2026-12-04.** Side by side on the same prompts, Blender driven by headless bpy scripts
> (`bench/blender-baseline`, results in `bench/results/2026-12-04-blender-baseline.md`) looked as good or better, and
> forge's checks moved to Blender in about 150 lines of helpers. The look of an asset comes from its design, not the
> engine. forge's measured strengths (support and relation checks, a game-ready pack with LODs, cards, covered faces
> and collision, Unity and Godot import checks, the benchmark) are kept here; asset work continues in Blender with
> those checks. Nothing was deleted: it builds and its 73 tests pass.

AI-driven 3D modelling, rendering and export from the terminal (Rust + wgpu). Scenes are Luau scripts;
`forge api` prints the language. Main loop: `forge look scene.luau` → inspect PNG + JSON → edit → repeat;
then `forge build` (glb), `forge render`, `forge turntable`.

Build: `cargo build --release -j 4`. Tests: `cargo test --release`. glb check: `python3 -I tools/validate_glb.py out/x.glb`.

License: MIT (see `LICENSE`). The notes in `vault/` are the working log in Turkish.
