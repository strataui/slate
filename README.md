# Slate

**Slate** is a native, modular VS Code-class IDE built on top of [`strata-editor`](https://github.com/strataui/editor) and [Strata UI](https://github.com/strataui/strata).

## Workspace Structure

- `apps/slate/` — Desktop IDE binary (`slate`)
- `crates/` — Core workbench shell, icon library, TextMate grammar engine, and dynamic `.slx` / WebAssembly plugin host
- `plugins/` — Internal Rust workbench plugins (Explorer, Search, Git, Outline & Timeline, Languages, LSP, Debug, Remote, Marketplace)
- `extensions/` — VS Code-format on-disk language packs (`languages/`), color themes (`themes/`), file icon themes (`icon-themes/`), and sample WASM extensions (`samples/`)
- `services/registry/` — Go 1.25 Slate Extension Registry & Marketplace server (Ed25519 signing, SQLite catalog, OpenAPI 3.1)

## Running

```bash
cargo run --bin slate -- /path/to/workspace
```
