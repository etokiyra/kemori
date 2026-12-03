
#[test]
fn cli_position_opens_directly_and_no_lsp_stays_off() {
    let dir = temp_project("cli-position");
    let file = dir.join("src/main.rs");
    let canonical = file.canonicalize().unwrap();
    let mut app = App::new(Some(&dir)).unwrap();
    let cli = crate::cli::Cli {
        target: Some(crate::cli::Target {
            path: file,
            line: Some(2),
            column: 3,
        }),
        wait: true,
        no_lsp: true,
        ..Default::default()
    };
    app.apply_cli(&cli);

    assert!(app.lsp_disabled);
    app.maybe_start_lsp(LanguageId::Rust);
    assert!(app.lsp.is_empty(), "--no-lsp must not schedule a server");
    let doc = app.editor.active_document().expect("CLI target opened");
    assert_eq!(doc.buffer.path.as_deref(), Some(canonical.as_path()));
    assert_eq!(doc.clamped_cursor(), Position::new(1, 2));

    fs::remove_dir_all(&dir).ok();
}

#[test]
fn cli_diff_opens_the_working_tree_overlay() {
    if std::process::Command::new("git")
        .arg("--version")
        .output()
        .is_err()
    {
        return;
    }
    let dir = temp_project("cli-diff");
    let file = dir.join("src/main.rs");
    let git = |args: &[&str]| {
        std::process::Command::new("git")
            .arg("-C")
            .arg(&dir)
            .args(args)
            .output()
            .unwrap();
    };
    git(&["init", "-q"]);
    git(&["config", "user.email", "kemori@example.com"]);
    git(&["config", "user.name", "Kemori Test"]);
    git(&["add", "-A"]);
    git(&["commit", "-qm", "initial"]);
    fs::write(&file, "fn main() {\n    // changed\n}\n").unwrap();

    let mut app = App::new(Some(&file)).unwrap();
    let cli = crate::cli::Cli {
        target: Some(crate::cli::Target {
            path: file.clone(),
            line: None,
            column: 1,
        }),
        diff: true,
        ..Default::default()
    };
    app.apply_cli(&cli);
    let deadline = Instant::now() + Duration::from_secs(10);
    while !matches!(&app.overlay, Overlay::Diff(_)) && Instant::now() < deadline {
        app.pump_background(Duration::from_millis(20));
    }
    let Overlay::Diff(diff) = &app.overlay else {
        panic!("the CLI diff did not open");
    };
    assert!(diff.title.contains("working tree"));
    assert!(diff.title.contains("main.rs"));
    assert!(diff.lines.iter().any(|line| line.text.contains("// changed")));

    fs::remove_dir_all(&dir).ok();
}

#[test]
fn cli_wait_opens_the_target_without_the_welcome_screen() {
    let dir = temp_project("cli-wait");
    let file = dir.join("src/main.rs");
    let canonical = file.canonicalize().unwrap();
    let mut app = App::new(Some(&dir)).unwrap();
    let cli = crate::cli::Cli {
        target: Some(crate::cli::Target {
            path: file,
            line: None,
            column: 1,
        }),
        wait: true,
        ..Default::default()
    };
    app.apply_cli(&cli);

    assert!(!app.welcome_active());
    assert_eq!(
        app.editor
            .active_document()
            .and_then(|doc| doc.buffer.path.as_deref()),
        Some(canonical.as_path())
    );

    fs::remove_dir_all(&dir).ok();
}

#[test]
fn cli_diff_without_a_path_opens_changed_files_after_git_refresh() {
    if std::process::Command::new("git")
        .arg("--version")
        .output()
        .is_err()
    {
        return;
    }
    let dir = temp_project("cli-diff-picker");
    let file = dir.join("src/main.rs");
    let git = |args: &[&str]| {
        std::process::Command::new("git")
            .arg("-C")
            .arg(&dir)
            .args(args)
            .output()
            .unwrap();
    };
    git(&["init", "-q"]);
    git(&["config", "user.email", "kemori@example.com"]);
    git(&["config", "user.name", "Kemori Test"]);
    git(&["add", "-A"]);
    git(&["commit", "-qm", "initial"]);
    fs::write(&file, "fn main() {\n    // changed\n}\n").unwrap();

    let mut app = App::new(Some(&dir)).unwrap();
    app.apply_cli(&crate::cli::Cli {
        diff: true,
        ..Default::default()
    });
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline
        && !matches!(&app.overlay, Overlay::Picker(picker) if picker.title == "Changed Files")
    {
        app.pump_background(Duration::from_millis(20));
    }
    assert!(
        matches!(&app.overlay, Overlay::Picker(picker) if picker.title == "Changed Files"),
        "the changed-files picker should open after git status arrives"
    );

    fs::remove_dir_all(&dir).ok();
}
