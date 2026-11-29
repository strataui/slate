# WASM Word Counter

A real compiled Rust → `wasm32-unknown-unknown` WebAssembly extension running inside **Slate**'s fuel-metered `wasmtime` sandbox!

## Declared Capabilities
- `fs-read-workspace` — reads `Cargo.toml` inside workspace root only
- `status-bar` — displays live `WASM: <N> words` badge in the bottom Status Bar
- `commands` — registers `Word Counter: Count Workspace Words (WASM)` in the Command Palette
