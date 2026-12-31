use std::io::{BufRead, Write};

use serde_json::Value;
use strata_editor::{DiagnosticSeverity, EditorDiagnostic, Position};

/// Writes one JSON-RPC 2.0 message using LSP `Content-Length` framing.
pub fn write_lsp_message(writer: &mut impl Write, payload: &Value) -> Result<(), String> {
    let body = serde_json::to_vec(payload).map_err(|e| e.to_string())?;
    let header = format!("Content-Length: {}\r\n\r\n", body.len());
    writer
        .write_all(header.as_bytes())
        .and_then(|_| writer.write_all(&body))
        .and_then(|_| writer.flush())
        .map_err(|e| format!("LSP write error: {e}"))
}

/// Reads one JSON-RPC 2.0 message using LSP `Content-Length` framing.
pub fn read_lsp_message(reader: &mut impl BufRead) -> Result<Option<Value>, String> {
    let mut content_length: Option<usize> = None;
    let mut line = String::new();
    loop {
        line.clear();
        let n = reader
            .read_line(&mut line)
            .map_err(|e| format!("LSP read header error: {e}"))?;
        if n == 0 {
            return Ok(None);
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            break;
        }
        if let Some(len_str) = trimmed
            .strip_prefix("Content-Length:")
            .or_else(|| trimmed.strip_prefix("content-length:"))
        {
            content_length = len_str.trim().parse::<usize>().ok();
        }
    }

    let len = content_length.ok_or_else(|| "Missing Content-Length header in LSP frame".to_string())?;
    let mut body = vec![0u8; len];
    reader
        .read_exact(&mut body)
        .map_err(|e| format!("LSP read body error: {e}"))?;
    let val: Value =
        serde_json::from_slice(&body).map_err(|e| format!("Invalid LSP JSON body: {e}"))?;
    Ok(Some(val))
}

pub(super) fn parse_publish_diagnostics(params: &Value, source_name: &str) -> Vec<EditorDiagnostic> {
    let Some(arr) = params.get("diagnostics").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for item in arr {
        let msg = item
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("Diagnostic")
            .to_string();
        let sev = match item.get("severity").and_then(Value::as_u64).unwrap_or(1) {
            1 => DiagnosticSeverity::Error,
            2 => DiagnosticSeverity::Warning,
            3 => DiagnosticSeverity::Info,
            _ => DiagnosticSeverity::Hint,
        };
        let range = item.get("range");
        let s_line = range
            .and_then(|r| r.get("start"))
            .and_then(|p| p.get("line"))
            .and_then(Value::as_u64)
            .unwrap_or(0) as usize;
        let s_col = range
            .and_then(|r| r.get("start"))
            .and_then(|p| p.get("character"))
            .and_then(Value::as_u64)
            .unwrap_or(0) as usize;
        let e_line = range
            .and_then(|r| r.get("end"))
            .and_then(|p| p.get("line"))
            .and_then(Value::as_u64)
            .unwrap_or(s_line as u64) as usize;
        let e_col = range
            .and_then(|r| r.get("end"))
            .and_then(|p| p.get("character"))
            .and_then(Value::as_u64)
            .unwrap_or((s_col + 1) as u64) as usize;
        let mut diag = EditorDiagnostic::new(
            Position::new(s_line, s_col),
            Position::new(e_line, e_col),
            sev,
            msg,
        )
        .with_source(source_name);
        if let Some(code) = item.get("code").and_then(Value::as_str) {
            diag = diag.with_code(code);
        }
        out.push(diag);
    }
    out
}
