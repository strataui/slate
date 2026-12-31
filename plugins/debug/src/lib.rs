//! Run & Debug Plugin (`strata.debug`) with Real JSON-RPC 2.0 Debug Adapter Protocol (DAP) Client,
//! Clickable Breakpoints, Custom Launch Profiles & Tasks, Call Stack / Variables / Watch Views,
//! Floating Debug Toolbar Integration, and Interactive Debug Console REPL.

mod actions;
mod dap;
mod plugin;
#[cfg(test)]
mod tests;
mod views;

pub use dap::{DapClient, DapEvent, DebugStackFrame, DebugVariable};
pub use plugin::{DebugPlugin, LaunchConfig, TaskConfig};
