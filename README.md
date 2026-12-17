# Slate

**Slate** is a native, modular native IDE built on top of [`strata-editor`](https://github.com/strataui/editor) and [Strata UI](https://github.com/strataui/strata).

## Workspace Structure

- `apps/slate/` — Desktop IDE binary (`slate`)
- `crates/` — Core workbench shell, icon library, TextMate grammar engine, and dynamic `.slx` / WebAssembly plugin host
- `plugins/` — Internal Rust workbench plugins (Explorer, Search, Git, Outline & Timeline, Languages, LSP, Debug, Remote, Marketplace)
- `extensions/` — standard on-disk language packs (`languages/`), color themes (`themes/`), file icon themes (`icon-themes/`), and sample WASM extensions (`samples/`)
- `marketplace/` — sources of installable extensions (language servers, themes); packed and Ed25519-signed by `tools/marketplace_packer` and published to the online Marketplace (`https://marketplace.slate.larvance.com`). There is no local registry.

## Running

```bash
cargo run --bin slate -- /path/to/workspace
```
