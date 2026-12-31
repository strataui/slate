use super::*;

#[cfg(unix)]
#[test]
fn pure_rust_docker_unix_socket_client_parses_chunked_containers() {
    use std::io::{Read, Write};
    use std::os::unix::net::UnixListener;

    let sock = std::env::temp_dir().join(format!(
        "strata_mock_docker_{}.sock",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&sock);
    let listener = UnixListener::bind(&sock).expect("bind mock docker unix socket");

    let server = std::thread::spawn(move || {
        for _ in 0..2 {
            let (mut stream, _) = listener.accept().expect("accept");
            let mut req_buf = [0u8; 1024];
            let n = stream.read(&mut req_buf).unwrap_or(0);
            let req = String::from_utf8_lossy(&req_buf[..n]);
            if req.starts_with("GET /containers/json") {
                let body = r#"[{"Id":"abcdef1234567890","Names":["/strata-dev-box"],"Image":"rust:1.98-slim","State":"running","Status":"Up 12 minutes"}]"#;
                let chunk = format!("{:x}\r\n{}\r\n0\r\n\r\n", body.len(), body);
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nTransfer-Encoding: chunked\r\n\r\n{chunk}"
                );
                let _ = stream.write_all(resp.as_bytes());
            } else if req.starts_with("POST /containers/abcdef1234567890/start") {
                let _ = stream.write_all(b"HTTP/1.1 204 No Content\r\n\r\n");
            }
        }
    });

    let client = DockerSocketClient::new(&sock);
    let list = client.list_containers().expect("list containers");
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].name, "strata-dev-box");
    assert_eq!(list[0].state, "running");
    assert_eq!(list[0].image, "rust:1.98-slim");

    client
        .start_container("abcdef1234567890")
        .expect("start container");

    server.join().unwrap();
    let _ = std::fs::remove_file(&sock);
}

#[test]
fn parses_devcontainer_jsonc_and_ssh_config() {
    let devc = r#"{
        // Strata Rust DevContainer
        "name": "Strata Rust Workspace",
        "image": "mcr.microsoft.com/devcontainers/rust:1",
        "workspaceFolder": "/workspaces/editor"
    }"#;
    let spec = parse_devcontainer_json(".devcontainer/devcontainer.json", devc)
        .expect("devcontainer parsed");
    assert_eq!(spec.name, "Strata Rust Workspace");
    assert_eq!(spec.workspace_folder, "/workspaces/editor");

    let ssh = r#"
# Dev servers
Host build-box
    HostName 10.0.0.42
    User builder
    Port 2222

Host *
    ForwardAgent no
"#;
    let hosts = parse_ssh_config(ssh);
    assert_eq!(hosts.len(), 1);
    assert_eq!(hosts[0].alias, "build-box");
    assert_eq!(hosts[0].hostname.as_deref(), Some("10.0.0.42"));
    assert_eq!(hosts[0].user.as_deref(), Some("builder"));
    assert_eq!(hosts[0].port, Some(2222));
}
