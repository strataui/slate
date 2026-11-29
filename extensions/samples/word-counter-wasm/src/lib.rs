//! Sample Sandboxed Rust -> WebAssembly (`wasm32-unknown-unknown`) Extension for Slate.
//!
//! Demonstrates the stable linear-memory JSON ABI:
//! - Exports: `slate_alloc`, `slate_dealloc`, `slate_handle`
//! - Imports: `env::slate_hostcall` (capability-gated by `PluginHost`)

use std::alloc::{alloc, dealloc, Layout};

#[link(wasm_import_module = "env")]
extern "C" {
    fn slate_hostcall(ptr: i32, len: i32) -> i64;
}

#[no_mangle]
pub extern "C" fn slate_alloc(len: i32) -> i32 {
    if len <= 0 {
        return 0;
    }
    let Ok(layout) = Layout::from_size_align(len as usize, 1) else {
        return 0;
    };
    unsafe { alloc(layout) as i32 }
}

#[no_mangle]
pub extern "C" fn slate_dealloc(ptr: i32, len: i32) {
    if ptr == 0 || len <= 0 {
        return;
    }
    if let Ok(layout) = Layout::from_size_align(len as usize, 1) {
        unsafe { dealloc(ptr as *mut u8, layout) };
    }
}

fn call_host(json_req: &str) -> String {
    let bytes = json_req.as_bytes();
    let packed = unsafe { slate_hostcall(bytes.as_ptr() as i32, bytes.len() as i32) } as u64;
    if packed == 0 {
        return String::new();
    }
    let ptr = (packed >> 32) as usize;
    let len = (packed & 0xFFFF_FFFF) as usize;
    if ptr == 0 || len == 0 {
        return String::new();
    }
    let slice = unsafe { std::slice::from_raw_parts(ptr as *const u8, len) };
    String::from_utf8_lossy(slice).into_owned()
}

fn pack_response(resp: &str) -> i64 {
    let bytes = resp.as_bytes();
    let ptr = slate_alloc(bytes.len() as i32);
    if ptr == 0 {
        return 0;
    }
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr as *mut u8, bytes.len());
    }
    (((ptr as u64) << 32) | (bytes.len() as u64 & 0xFFFF_FFFF)) as i64
}

#[no_mangle]
pub extern "C" fn slate_handle(ptr: i32, len: i32) -> i64 {
    let req_bytes = if ptr != 0 && len > 0 {
        unsafe { std::slice::from_raw_parts(ptr as *const u8, len as usize) }
    } else {
        &[]
    };
    let req = std::str::from_utf8(req_bytes).unwrap_or("");

    if req.contains("\"op\":\"activate\"") {
        // Read Cargo.toml via capability-gated hostcall to count workspace words!
        let reply = call_host(r#"{"call":"read-workspace-file","rel_path":"Cargo.toml"}"#);
        let words = reply.split_whitespace().count();
        let status_call = format!(
            r#"{{"call":"set-status-bar-item","id":"strata.word-counter.badge","text":"WASM: {words} words","tooltip":"Live sandboxed WebAssembly Word Counter plugin (Cargo.toml)"}}"#
        );
        let _ = call_host(&status_call);
        let _ = call_host(r#"{"call":"log","message":"Word Counter WASM plugin activated!"}"#);
        return pack_response(r#"{"status":"ok","result":{"activated":true}}"#);
    }

    if req.contains("\"op\":\"execute-command\"") {
        let reply = call_host(r#"{"call":"read-workspace-file","rel_path":"Cargo.toml"}"#);
        let words = reply.split_whitespace().count();
        let status_call = format!(
            r#"{{"call":"set-status-bar-item","id":"strata.word-counter.badge","text":"WASM: {words} words","tooltip":"Recounted via command"}}"#
        );
        let _ = call_host(&status_call);
        let resp = format!(r#"{{"status":"ok","result":{{"words":{words}}},"status_message":"WASM counted {words} words"}}"#);
        return pack_response(&resp);
    }

    pack_response(r#"{"status":"ok","result":true}"#)
}
