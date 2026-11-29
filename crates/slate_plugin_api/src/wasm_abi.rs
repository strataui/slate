//! Stable Linear-Memory JSON ABI Envelopes for Sandboxed WebAssembly (`.slx`) Plugins.
//!
//! WASM modules compiled to `wasm32-unknown-unknown` export:
//! - `slate_alloc(len: i32) -> i32`
//! - `slate_dealloc(ptr: i32, len: i32)`
//! - `slate_handle(ptr: i32, len: i32) -> i64` (packed `(out_ptr << 32) | out_len`)
//!
//! And may import hostcall:
//! - `env.slate_hostcall(ptr: i32, len: i32) -> i64` (capability-gated by `PluginHost`).

use serde::{Deserialize, Serialize};
use serde_json::Value;
use strata_editor::{GutterMarker, SyntaxToken, TokenType};

use crate::view::PluginViewNode;

/// Request dispatched by `PluginHost` into a sandboxed WASM plugin's `slate_handle`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "kebab-case")]
pub enum WasmPluginRequest {
    Activate {
        workspace_root: String,
    },
    Deactivate,
    ExecuteCommand {
        command: String,
        args: Value,
    },
    RenderView {
        view_id: String,
    },
    TokenizeLine {
        language_id: String,
        line_idx: usize,
        text: String,
    },
    OnDocumentSaved {
        path: String,
        language_id: String,
    },
}

/// Serializable token returned by a WASM syntax provider.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WasmSyntaxToken {
    pub token_type: TokenType,
    pub start_col: usize,
    pub end_col: usize,
    pub text: String,
}

impl From<WasmSyntaxToken> for SyntaxToken {
    fn from(t: WasmSyntaxToken) -> Self {
        Self {
            token_type: t.token_type,
            start_col: t.start_col,
            end_col: t.end_col,
            text: t.text,
        }
    }
}

/// Response returned by a WASM plugin's `slate_handle`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "kebab-case")]
pub enum WasmPluginResponse {
    Ok {
        #[serde(default)]
        result: Value,
        #[serde(default)]
        view: Option<Box<PluginViewNode>>,
        #[serde(default)]
        tokens: Vec<WasmSyntaxToken>,
        #[serde(default)]
        gutter_markers: Vec<GutterMarker>,
        #[serde(default)]
        status_message: Option<String>,
    },
    Error {
        message: String,
    },
}

/// Capability-checked hostcall invoked from inside a WASM plugin back into `PluginHost`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "call", rename_all = "kebab-case")]
pub enum WasmHostCall {
    Log { message: String },
    Notify { level: String, message: String },
    ReadWorkspaceFile { rel_path: String },
    WriteWorkspaceFile { rel_path: String, content: String },
    SetStatusBarItem { id: String, text: String, tooltip: Option<String> },
    SetEditorGutterMarkers { path: String, markers: Vec<GutterMarker> },
    GetSetting { key: String },
}

/// Response returned from `PluginHost` to a WASM plugin hostcall.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "kebab-case")]
pub enum WasmHostReply {
    Ok { data: Value },
    Denied { capability: String, message: String },
    Error { message: String },
}
