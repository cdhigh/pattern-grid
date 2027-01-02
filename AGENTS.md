# Project: pattern-grid

This project aims to develop a SolidCraft plugin that can apply various cell patterns to various surfaces.

# References
* If you need to look up code implementation details for SolidCraft, the codebase is located at `E:\Programer\Project\solidcraft` .  
* If you need to test the plugin, `solidcraft.exe` and `solidcraft-cli.exe` can be found at folder `E:\Programer\3D\Soft\solidcraft` .  
* The released plugin needs:
  1. pattern-grid.wasm
  2. plugin.json
  3. icons/pattern-grid.svg
  4. readme.md

# Build
* Always build the fast dev WASM version during development and testing (`.\build.cmd --dev --no-pause` or `cargo run --release --locked -p xtask -- --dev`, which uses the `wasm-dev` profile).
* Only run the full fat-LTO release build (`.\build.cmd --no-pause`) when explicitly preparing a release package.
