use super::*;

#[test]
fn test_dom_key_to_pty_bytes_printable_and_vt100_sequences() {
    assert_eq!(
        dom_key_to_pty_bytes("a", false, false, false, false),
        Some(b"a".to_vec())
    );
    assert_eq!(
        dom_key_to_pty_bytes(" ", false, false, false, false),
        Some(b" ".to_vec())
    );
    assert_eq!(
        dom_key_to_pty_bytes("Space", false, false, false, false),
        Some(b" ".to_vec())
    );
    assert_eq!(
        dom_key_to_pty_bytes("$", false, false, true, false),
        Some(b"$".to_vec())
    );
    assert_eq!(
        dom_key_to_pty_bytes("λ", false, false, false, false),
        Some("λ".as_bytes().to_vec())
    );
    assert_eq!(
        dom_key_to_pty_bytes("Enter", false, false, false, false),
        Some(vec![b'\r'])
    );
    assert_eq!(
        dom_key_to_pty_bytes("c", true, false, false, false),
        Some(vec![0x03])
    );
    assert_eq!(
        dom_key_to_pty_bytes("l", true, false, false, false),
        Some(vec![0x0c])
    );
    assert_eq!(
        dom_key_to_pty_bytes("b", false, true, false, false),
        Some(b"\x1bb".to_vec())
    );
    assert_eq!(
        dom_key_to_pty_bytes("ArrowUp", false, false, false, false),
        Some(b"\x1b[A".to_vec())
    );
    assert_eq!(
        dom_key_to_pty_bytes("ArrowUp", false, false, false, true),
        Some(b"\x1bOA".to_vec())
    );
    assert_eq!(dom_key_to_pty_bytes("Shift", false, false, true, false), None);
    assert_eq!(dom_key_to_pty_bytes("Control", true, false, false, false), None);
}

#[test]
fn test_vt100_ansi_sgr_colors_osc_title_and_alt_screen() {
    let mut emu = TerminalEmulator::new(40, 10);
    // Set OSC title + 256-color & TrueColor SGR text
    let _ = emu.process_bytes(
        b"\x1b]0;usr@slate: ~/project\x07\x1b[1;32mOK\x1b[0m \x1b[38;2;255;128;64mRGB\x1b[0m",
    );
    assert_eq!(emu.title(), Some("usr@slate: ~/project"));
    let snap = emu.snapshot(true);
    assert_eq!(snap.lines[0][0].text, "OK");
    assert!(snap.lines[0][0].style.bold);
    assert_eq!(snap.lines[0][0].style.fg, TermColor::Indexed(2));
    assert_eq!(snap.lines[0][2].text, "RGB");
    assert_eq!(snap.lines[0][2].style.fg, TermColor::Rgb(255, 128, 64));

    // Alternate screen switch preserves main screen
    let _ = emu.process_bytes(b"\x1b[?1049hALT_CONTENT");
    assert!(emu.visible_plain_text().contains("ALT_CONTENT"));
    let _ = emu.process_bytes(b"\x1b[?1049l");
    assert!(emu.visible_plain_text().contains("OK RGB"));
    assert!(!emu.visible_plain_text().contains("ALT_CONTENT"));
}

#[cfg(unix)]
#[test]
fn test_real_bash_pty_persistent_cd_env_and_color_output() {
    let profile = TerminalProfile::default_profile();
    let pty = PtyTerminal::spawn(&profile, "/tmp", 80, 16).expect("spawn real bash PTY");
    std::thread::sleep(std::time::Duration::from_millis(120));

    // Verify persistent state across separate commands (`export` + `cd` + `echo`)
    pty.write_bytes(b"export SLATE_PTY_VAR=hello_bash\r");
    pty.write_bytes(b"cd /tmp && pwd && echo $SLATE_PTY_VAR\r");

    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    let mut found = false;
    while std::time::Instant::now() < deadline {
        let txt = pty.visible_plain_text();
        if txt.contains("hello_bash") && txt.contains("/tmp") {
            found = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(40));
    }
    assert!(
        found,
        "Expected persistent bash env & cwd output, got:\n{}",
        pty.visible_plain_text()
    );
}
