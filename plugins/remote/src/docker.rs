use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Discovered Docker/Podman container metadata from Engine API.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContainerInfo {
    pub id: String,
    pub short_id: String,
    pub name: String,
    pub image: String,
    pub state: String,
    pub status: String,
}

/// Pure-Rust HTTP/1.1 client speaking to Docker / Podman Engine REST API over Unix domain sockets.
#[derive(Debug, Clone)]
pub struct DockerSocketClient {
    socket_path: PathBuf,
}

impl DockerSocketClient {
    pub fn new(socket_path: impl Into<PathBuf>) -> Self {
        Self {
            socket_path: socket_path.into(),
        }
    }

    /// Probes `$DOCKER_HOST`, `/var/run/docker.sock`, and `$XDG_RUNTIME_DIR/podman/podman.sock`.
    pub fn detect() -> Option<Self> {
        if let Ok(host) = std::env::var("DOCKER_HOST") {
            if let Some(path) = host.strip_prefix("unix://") {
                let p = PathBuf::from(path);
                if p.exists() {
                    return Some(Self::new(p));
                }
            }
        }
        let default_docker = PathBuf::from("/var/run/docker.sock");
        if default_docker.exists() {
            return Some(Self::new(default_docker));
        }
        if let Ok(xdg) = std::env::var("XDG_RUNTIME_DIR") {
            let podman = PathBuf::from(xdg).join("podman/podman.sock");
            if podman.exists() {
                return Some(Self::new(podman));
            }
        }
        None
    }

    pub fn socket_path(&self) -> &Path {
        &self.socket_path
    }

    /// Performs a raw HTTP/1.1 request over the Unix socket and returns `(status_code, body)`.
    #[cfg(unix)]
    pub fn http_request(&self, method: &str, path: &str) -> Result<(u16, String), String> {
        use std::io::{Read, Write};
        use std::os::unix::net::UnixStream;
        use std::time::Duration;

        let mut stream = UnixStream::connect(&self.socket_path)
            .map_err(|e| format!("Cannot connect to {}: {e}", self.socket_path.display()))?;
        let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(3)));

        let req = format!(
            "{method} {path} HTTP/1.1\r\nHost: localhost\r\nUser-Agent: slate/0.1\r\nAccept: application/json\r\nConnection: close\r\n\r\n"
        );
        stream
            .write_all(req.as_bytes())
            .and_then(|_| stream.flush())
            .map_err(|e| format!("Docker socket write error: {e}"))?;

        let mut raw = Vec::new();
        stream
            .read_to_end(&mut raw)
            .map_err(|e| format!("Docker socket read error: {e}"))?;
        parse_http_response(&raw)
    }

    #[cfg(not(unix))]
    pub fn http_request(&self, _method: &str, _path: &str) -> Result<(u16, String), String> {
        Err("Unix domain sockets are unavailable on this platform".to_string())
    }

    /// Lists all containers (`GET /containers/json?all=1`).
    pub fn list_containers(&self) -> Result<Vec<ContainerInfo>, String> {
        let (status, body) = self.http_request("GET", "/containers/json?all=1")?;
        if status >= 400 {
            return Err(format!("Docker API returned HTTP {status}: {body}"));
        }
        let arr: Vec<Value> = serde_json::from_str(&body)
            .map_err(|e| format!("Invalid Docker JSON response: {e}"))?;
        let mut out = Vec::new();
        for item in arr {
            let id = item
                .get("Id")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let short_id: String = id.chars().take(12).collect();
            let name = item
                .get("Names")
                .and_then(Value::as_array)
                .and_then(|a| a.first())
                .and_then(Value::as_str)
                .map(|s| s.trim_start_matches('/').to_string())
                .unwrap_or_else(|| short_id.clone());
            let image = item
                .get("Image")
                .and_then(Value::as_str)
                .unwrap_or("<image>")
                .to_string();
            let state = item
                .get("State")
                .and_then(Value::as_str)
                .unwrap_or("unknown")
                .to_string();
            let status_txt = item
                .get("Status")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            out.push(ContainerInfo {
                id,
                short_id,
                name,
                image,
                state,
                status: status_txt,
            });
        }
        Ok(out)
    }

    pub fn start_container(&self, id: &str) -> Result<(), String> {
        let (status, body) = self.http_request("POST", &format!("/containers/{id}/start"))?;
        if status >= 400 && status != 304 {
            return Err(format!("Failed to start container ({status}): {body}"));
        }
        Ok(())
    }

    pub fn stop_container(&self, id: &str) -> Result<(), String> {
        let (status, body) = self.http_request("POST", &format!("/containers/{id}/stop"))?;
        if status >= 400 && status != 304 {
            return Err(format!("Failed to stop container ({status}): {body}"));
        }
        Ok(())
    }
}

/// Parses an HTTP/1.1 response (supporting both `Content-Length` and `Transfer-Encoding: chunked`).
pub fn parse_http_response(raw: &[u8]) -> Result<(u16, String), String> {
    let sep = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .ok_or_else(|| "Malformed HTTP response (missing header separator)".to_string())?;
    let header_str = String::from_utf8_lossy(&raw[..sep]);
    let status = header_str
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|s| s.parse::<u16>().ok())
        .unwrap_or(500);
    let is_chunked = header_str.lines().any(|l| {
        let low = l.to_ascii_lowercase();
        low.starts_with("transfer-encoding:") && low.contains("chunked")
    });
    let body_bytes = &raw[sep + 4..];
    let body = if is_chunked {
        decode_chunked_body(body_bytes)
    } else {
        String::from_utf8_lossy(body_bytes).to_string()
    };
    Ok((status, body))
}

fn decode_chunked_body(mut data: &[u8]) -> String {
    let mut out = Vec::new();
    while !data.is_empty() {
        let Some(crlf) = data.windows(2).position(|w| w == b"\r\n") else {
            break;
        };
        let size_hex = String::from_utf8_lossy(&data[..crlf]);
        let size_hex = size_hex.split(';').next().unwrap_or("").trim();
        let Ok(len) = usize::from_str_radix(size_hex, 16) else {
            break;
        };
        data = &data[crlf + 2..];
        if len == 0 {
            break;
        }
        let take = len.min(data.len());
        out.extend_from_slice(&data[..take]);
        data = &data[take..];
        if data.starts_with(b"\r\n") {
            data = &data[2..];
        }
    }
    String::from_utf8_lossy(&out).to_string()
}
