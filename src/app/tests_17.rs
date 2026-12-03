#[test]
fn branch_picker_switches_and_deletes_branches() {
    if std::process::Command::new("git")
        .arg("--version")
        .output()
        .is_err()
    {
        return; // Skip when git is unavailable.
    }
    let dir = temp_project("git-branches");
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
    git(&["commit", "-qm", "init"]);
    let base = crate::git::GitInfo::detect(&dir)
        .branch
        .expect("initial branch");
    crate::git::create_branch(&dir, "feature").unwrap();
    crate::git::create_branch(&dir, "doomed").unwrap();
    crate::git::checkout(&dir, &base).unwrap();

    let mut app = app_with_file(&file);
    app.request_git_refresh();
    let deadline = Instant::now() + Duration::from_secs(10);
    while !app.workspace.git.available && Instant::now() < deadline {
        app.pump_background(Duration::from_millis(20));
    }

    app.open_branch_picker();
    while Instant::now() < deadline
        && !matches!(&app.overlay, Overlay::Picker(picker) if picker.title == "Branches")
    {
        app.pump_background(Duration::from_millis(20));
    }
    let Overlay::Picker(picker) = &mut app.overlay else {
        panic!("branch picker did not open");
    };
    assert_eq!(picker.title, "Branches");
    let position = picker
        .filtered
        .iter()
        .position(|index| {
            picker
                .item(*index)
                .is_some_and(|item| item.label == "feature")
        })
        .expect("feature branch row");
    picker.selected = position;
    app.handle_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));

    let deadline = Instant::now() + Duration::from_secs(10);
    while app.pending_git_op.is_some() && Instant::now() < deadline {
        app.pump_background(Duration::from_millis(20));
    }
    assert_eq!(
        crate::git::GitInfo::detect(&dir).branch.as_deref(),
        Some("feature")
    );

    git(&["checkout", "-q", &base]);
    app.request_git_refresh();
    let deadline = Instant::now() + Duration::from_secs(10);
    while app.workspace.git.branch.as_deref() != Some(base.as_str())
        && Instant::now() < deadline
    {
        app.pump_background(Duration::from_millis(20));
    }
    assert_eq!(
        app.workspace.git.branch.as_deref(),
        Some(base.as_str()),
        "the branch picker must see the refreshed current branch"
    );
    app.open_branch_picker();
    while Instant::now() < deadline
        && !matches!(&app.overlay, Overlay::Picker(picker) if picker.title == "Branches")
    {
        app.pump_background(Duration::from_millis(20));
    }
    let Overlay::Picker(picker) = &mut app.overlay else {
        panic!("branch picker did not reopen");
    };
    let position = picker
        .filtered
        .iter()
        .position(|index| {
            picker
                .item(*index)
                .is_some_and(|item| item.label == "doomed")
        })
        .expect("doomed branch row");
    picker.selected = position;
    app.handle_key(KeyEvent::new(KeyCode::Char('d'), KeyModifiers::NONE));
    while Instant::now() < deadline
        && (app.pending_git_op.is_some()
            || crate::git::branches(&dir)
                .iter()
                .any(|branch| branch == "doomed"))
    {
        app.pump_background(Duration::from_millis(20));
    }
    assert!(!crate::git::branches(&dir)
        .iter()
        .any(|branch| branch == "doomed"));

    fs::remove_dir_all(&dir).ok();
}

#[test]
fn branch_creation_prompt_creates_and_switches() {
    if std::process::Command::new("git")
        .arg("--version")
        .output()
        .is_err()
    {
        return;
    }
    let dir = temp_project("git-create-branch");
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
    git(&["commit", "-qm", "init"]);

    let mut app = app_with_file(&file);
    app.request_git_refresh();
    let deadline = Instant::now() + Duration::from_secs(10);
    while !app.workspace.git.available && Instant::now() < deadline {
        app.pump_background(Duration::from_millis(20));
    }
    app.execute_command(ids::GIT_BRANCH_CREATE);
    app.submit_prompt(PromptKind::NewBranch, "feature/new".to_string());
    while app.pending_git_op.is_some() && Instant::now() < deadline {
        app.pump_background(Duration::from_millis(20));
    }
    assert_eq!(
        crate::git::GitInfo::detect(&dir).branch.as_deref(),
        Some("feature/new")
    );
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn git_history_picker_opens_commit_details() {
    if std::process::Command::new("git")
        .arg("--version")
        .output()
        .is_err()
    {
        return;
    }
    let dir = temp_project("git-history");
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
    git(&["commit", "-qm", "initial history entry"]);

    let mut app = app_with_file(&file);
    app.request_git_refresh();
    let deadline = Instant::now() + Duration::from_secs(10);
    while !app.workspace.git.available && Instant::now() < deadline {
        app.pump_background(Duration::from_millis(20));
    }
    app.execute_command(ids::GIT_LOG);
    while Instant::now() < deadline
        && !matches!(&app.overlay, Overlay::Picker(picker) if picker.title == "Git History")
    {
        app.pump_background(Duration::from_millis(20));
    }
    let Overlay::Picker(picker) = &app.overlay else {
        panic!("git history picker did not open");
    };
    assert_eq!(picker.title, "Git History");
    assert!(
        picker.filtered.iter().any(|index| picker
            .item(*index)
            .is_some_and(|item| item.label == "initial history entry")),
        "commit was not listed"
    );
    app.handle_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline && !matches!(&app.overlay, Overlay::Commit(_)) {
        app.pump_background(Duration::from_millis(20));
    }
    let Overlay::Commit(commit) = &app.overlay else {
        panic!("commit details did not open");
    };
    assert!(commit.title.starts_with("Commit "));
    assert!(commit
        .lines
        .iter()
        .any(|line| line.contains("initial history entry")));
    assert!(commit.lines.iter().any(|line| line.contains("src/main.rs")));

    fs::remove_dir_all(&dir).ok();
}

#[test]
fn git_blame_command_opens_annotated_view() {
    if std::process::Command::new("git")
        .arg("--version")
        .output()
        .is_err()
    {
        return;
    }
    let dir = temp_project("git-blame");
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

    let mut app = app_with_file(&file);
    app.request_git_refresh();
    let deadline = Instant::now() + Duration::from_secs(10);
    while !app.workspace.git.available && Instant::now() < deadline {
        app.pump_background(Duration::from_millis(20));
    }
    app.execute_command(ids::GIT_BLAME);
    while Instant::now() < deadline && !matches!(&app.overlay, Overlay::Blame(_)) {
        app.pump_background(Duration::from_millis(20));
    }
    let Overlay::Blame(blame) = &app.overlay else {
        panic!("blame view did not open");
    };
    assert!(blame.title.starts_with("Blame · "));
    assert!(blame.lines.iter().any(|line| line.contains("Kemori Test")));
    assert!(blame.lines.iter().any(|line| line.contains("fn main")));

    fs::remove_dir_all(&dir).ok();
}

#[test]
fn stash_prompt_saves_and_stash_picker_pops_changes() {
    if std::process::Command::new("git")
        .arg("--version")
        .output()
        .is_err()
    {
        return;
    }
    let dir = temp_project("git-stash");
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
    let committed = fs::read_to_string(&file).unwrap();
    let changed = format!("{committed}// stashed change\n");
    fs::write(&file, &changed).unwrap();

    let mut app = app_with_file(&file);
    app.request_git_refresh();
    let deadline = Instant::now() + Duration::from_secs(10);
    while !app.workspace.git.available && Instant::now() < deadline {
        app.pump_background(Duration::from_millis(20));
    }

    app.execute_command(ids::GIT_STASH);
    app.submit_prompt(PromptKind::StashMessage, "work in progress".to_string());
    while app.pending_git_op.is_some() && Instant::now() < deadline {
        app.pump_background(Duration::from_millis(20));
    }
    assert_eq!(fs::read_to_string(&file).unwrap(), committed);
    assert_eq!(crate::git::stash_list(&dir).unwrap().len(), 1);

    app.execute_command(ids::GIT_STASHES);
    while Instant::now() < deadline
        && !matches!(&app.overlay, Overlay::Picker(picker) if picker.title == "Stashes")
    {
        app.pump_background(Duration::from_millis(20));
    }
    let Overlay::Picker(picker) = &app.overlay else {
        panic!("stash picker did not open");
    };
    assert_eq!(picker.title, "Stashes");
    app.handle_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
    let deadline = Instant::now() + Duration::from_secs(10);
    while app.pending_git_op.is_some() && Instant::now() < deadline {
        app.pump_background(Duration::from_millis(20));
    }
    assert_eq!(fs::read_to_string(&file).unwrap(), changed);
    assert!(crate::git::stash_list(&dir).unwrap().is_empty());

    fs::remove_dir_all(&dir).ok();
}

#[test]
fn amend_prompt_rewrites_the_tip_commit() {
    if std::process::Command::new("git")
        .arg("--version")
        .output()
        .is_err()
    {
        return;
    }
    let dir = temp_project("git-amend");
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
    git(&["commit", "-qm", "original subject"]);
    fs::write(&file, "fn main() {\n    // amended\n}\n").unwrap();
    git(&["add", "-A"]);

    let mut app = app_with_file(&file);
    app.request_git_refresh();
    let deadline = Instant::now() + Duration::from_secs(10);
    while !app.workspace.git.available && Instant::now() < deadline {
        app.pump_background(Duration::from_millis(20));
    }
    app.execute_command(ids::GIT_AMEND);
    app.submit_prompt(PromptKind::AmendMessage, "amended subject".to_string());
    while app.pending_git_op.is_some() && Instant::now() < deadline {
        app.pump_background(Duration::from_millis(20));
    }
    let commits = crate::git::log(&dir, 1).unwrap();
    assert_eq!(commits[0].subject, "amended subject");
    assert!(crate::git::GitInfo::detect(&dir).files.is_empty());

    fs::remove_dir_all(&dir).ok();
}

#[test]
fn diff_overlay_stages_and_unstages_a_hunk() {
    if std::process::Command::new("git")
        .arg("--version")
        .output()
        .is_err()
    {
        return;
    }
    let dir = temp_project("hunk-stage-ui");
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

    let mut app = app_with_file(&file);
    app.request_git_refresh();
    let deadline = Instant::now() + Duration::from_secs(10);
    while !app.workspace.git.available && Instant::now() < deadline {
        app.pump_background(Duration::from_millis(20));
    }
    app.execute_command(ids::DIFF);
    while Instant::now() < deadline && !matches!(&app.overlay, Overlay::Diff(_)) {
        app.pump_background(Duration::from_millis(20));
    }
    assert!(matches!(&app.overlay, Overlay::Diff(_)));

    app.handle_key(KeyEvent::new(KeyCode::Char('s'), KeyModifiers::NONE));
    while Instant::now() < deadline
        && !matches!(&app.overlay, Overlay::Diff(diff) if diff.staged)
    {
        app.pump_background(Duration::from_millis(20));
    }
    let staged = crate::git::diff(&dir, &file, true).unwrap();
    assert!(staged.contains("// changed"));
    assert!(
        matches!(&app.overlay, Overlay::Diff(diff) if diff.staged),
        "the staged diff should reopen"
    );

    app.handle_key(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::NONE));
    while Instant::now() < deadline
        && !matches!(&app.overlay, Overlay::Diff(diff) if !diff.staged)
    {
        app.pump_background(Duration::from_millis(20));
    }
    assert!(
        crate::git::diff(&dir, &file, true)
            .unwrap_or_default()
            .is_empty()
    );
    assert!(crate::git::diff(&dir, &file, false)
        .unwrap_or_default()
        .contains("// changed"));

    fs::remove_dir_all(&dir).ok();
}

#[test]
fn conflict_picker_resolves_with_the_current_side() {
    if std::process::Command::new("git")
        .arg("--version")
        .output()
        .is_err()
    {
        return;
    }
    let dir = temp_project("git-conflict-ui");
    let file = dir.join("src/main.rs");
    let git = |args: &[&str]| {
        std::process::Command::new("git")
            .arg("-C")
            .arg(&dir)
            .args(args)
            .output()
            .unwrap();
    };
    fs::write(&file, "base\n").unwrap();
    git(&["init", "-q"]);
    git(&["config", "user.email", "kemori@example.com"]);
    git(&["config", "user.name", "Kemori Test"]);
    git(&["add", "-A"]);
    git(&["commit", "-qm", "base"]);
    let base = crate::git::GitInfo::detect(&dir).branch.unwrap();
    git(&["checkout", "-qb", "side"]);
    fs::write(&file, "incoming\n").unwrap();
    git(&["add", "-A"]);
    git(&["commit", "-qm", "incoming"]);
    git(&["checkout", "-q", &base]);
    fs::write(&file, "current\n").unwrap();
    git(&["add", "-A"]);
    git(&["commit", "-qm", "current"]);
    git(&["merge", "side"]);

    let mut app = app_with_file(&file);
    app.request_git_refresh();
    let deadline = Instant::now() + Duration::from_secs(10);
    while !app.workspace.git.available && Instant::now() < deadline {
        app.pump_background(Duration::from_millis(20));
    }
    app.execute_command(ids::GIT_CONFLICTS);
    while Instant::now() < deadline
        && !matches!(&app.overlay, Overlay::Picker(picker) if picker.title == "Conflicts")
    {
        app.pump_background(Duration::from_millis(20));
    }
    let Overlay::Picker(picker) = &app.overlay else {
        panic!("conflict picker did not open");
    };
    assert_eq!(picker.title, "Conflicts");
    app.handle_key(KeyEvent::new(KeyCode::Char('o'), KeyModifiers::NONE));
    while Instant::now() < deadline
        && (app.pending_git_op.is_some() || !crate::git::conflicts(&dir).unwrap_or_default().is_empty())
    {
        app.pump_background(Duration::from_millis(20));
    }
    assert_eq!(fs::read_to_string(&file).unwrap(), "current\n");
    assert!(crate::git::conflicts(&dir).unwrap().is_empty());

    fs::remove_dir_all(&dir).ok();
}
