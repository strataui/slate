//! Slate Dynamic Plugin Host: `.slx` Bundles, Declarative Packs, and `wasmtime` WASM Sandbox.

pub mod declarative;
pub mod host;
pub mod lua_runtime;
pub mod slx;
pub mod wasm_runtime;

pub use declarative::{DeclarativeGrammar, DeclarativeSyntaxProvider};
pub use host::{InstalledExtensionRecord, LifecycleHook, PluginHost};
pub use lua_runtime::LuaPluginInstance;
pub use slx::{
    NATIVE_BLOCKED_PREFIX,
    build_slx_bytes, canonical_payload_from_map, sha256_hex, sign_ed25519,
    verify_ed25519_signature, SlxPackage,
};
pub use wasm_runtime::{
    WasmHostContext, WasmPluginInstance, WasmSyntaxProvider, DEFAULT_FUEL_PER_CALL,
};
