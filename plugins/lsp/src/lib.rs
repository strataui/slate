//! Generic Language Server Protocol (LSP) Client Plugin (`strata.lsp`).
//!
//! Implements real JSON-RPC 2.0 `Content-Length: N\r\n\r\n` stdio framing over child processes
//! (`rust-analyzer`, `gopls`, `typescript-language-server`, `pyright-langserver`, `strata-lsp`,
//! or any language-plugin-contributed LSP binary):
//! - `initialize` / `initialized`
//! - `textDocument/didOpen`, `textDocument/didChange`, `textDocument/didSave`
//! - `textDocument/completion`, `textDocument/hover`, `textDocument/definition`
//! - Background listener for `textDocument/publishDiagnostics` -> `EditorDiagnostic` + `PROBLEMS`!

mod client;
mod manager;
mod protocol;
mod providers;
#[cfg(test)]
mod tests;

pub use client::LspClient;
pub use manager::{LspPlugin, RegisteredLspServer};
pub use protocol::{read_lsp_message, write_lsp_message};
