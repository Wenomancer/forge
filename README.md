# forge

AI-driven 3D modelling, rendering and export from the terminal (Rust + wgpu). Scenes are Luau scripts;
`forge api` prints the language. Main loop: `forge look scene.luau` → inspect PNG + JSON → edit → repeat;
then `forge build` (glb), `forge render`, `forge turntable`.

Build: `cargo build --release -j 4`. Tests: `cargo test --release`. glb check: `python3 -I tools/validate_glb.py out/x.glb`.
