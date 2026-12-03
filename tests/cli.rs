use std::process::Command;

fn kemori() -> Command {
    Command::new(env!("CARGO_BIN_EXE_kemori"))
}

#[test]
fn help_lists_the_supported_flags() {
    let output = kemori().arg("--help").output().unwrap();
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("Usage:"));
    assert!(text.contains("PATH[:LINE[:COL]]"));
    for flag in ["--diff", "--wait", "--no-lsp", "--self-update", "--version"] {
        assert!(text.contains(flag), "help should mention {flag}: {text}");
    }
}

#[test]
fn version_prints_the_package_version() {
    let output = kemori().arg("--version").output().unwrap();
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert_eq!(text.trim(), format!("kemori {}", env!("CARGO_PKG_VERSION")));
}

#[test]
fn unknown_flags_fail_without_starting_the_tui() {
    let output = kemori().arg("--definitely-not-a-flag").output().unwrap();
    assert!(!output.status.success());
    let text = String::from_utf8_lossy(&output.stderr);
    assert!(text.contains("unknown option"));
    assert!(text.contains("--help"));
}

#[test]
fn self_update_rejects_a_target_before_touching_the_network() {
    let output = kemori()
        .args(["--self-update", "src/main.rs"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    let text = String::from_utf8_lossy(&output.stderr);
    assert!(text.contains("cannot be combined"), "{text}");
}
