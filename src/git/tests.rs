use super::*;

#[test]
fn parses_status_codes() {
    assert_eq!(parse_status("??"), GitFileStatus::Untracked);
    assert_eq!(parse_status(" M"), GitFileStatus::Modified);
    assert_eq!(parse_status("A "), GitFileStatus::Added);
    assert_eq!(parse_status("UU"), GitFileStatus::Conflicted);
    assert_eq!(parse_status("R "), GitFileStatus::Renamed);
}

/// Initialise a throwaway repository with a deterministic identity, or
/// return `None` when git is not installed.
fn temp_repo(name: &str) -> Option<PathBuf> {
    if std::process::Command::new("git")
        .arg("--version")
        .output()
        .is_err()
    {
        return None;
    }
    let dir = std::env::temp_dir().join(format!("kemori-git-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    run_git(&dir, &["init", "-q"]);
    run_git(&dir, &["config", "user.email", "kemori@example.com"]);
    run_git(&dir, &["config", "user.name", "Kemori Test"]);
    // Resolve symlinks (macOS exposes the temp dir as `/var` → `/private/var`)
    // so the paths a test builds match the repository root git reports.
    Some(std::fs::canonicalize(&dir).unwrap())
}

fn run_git(dir: &Path, args: &[&str]) {
    std::process::Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .unwrap();
}

#[test]
fn parses_unstaged_status_without_losing_the_first_entry() {
    // Regression: the whole status output used to be trimmed, which ate the
    // leading space that marks an *unstaged* change on the first line and
    // shifted its path.
    let Some(dir) = temp_repo("unstaged") else {
        return;
    };
    let modified = dir.join("a b file.txt");
    std::fs::write(&modified, "one\n").unwrap();
    run_git(&dir, &["add", "--", "a b file.txt"]);
    run_git(&dir, &["commit", "-qm", "init"]);
    std::fs::write(&modified, "two\n").unwrap();

    let info = GitInfo::detect(&dir);
    assert_eq!(info.files.get(&modified), Some(&GitFileStatus::Modified));
    assert!(
        !info.is_staged(&modified),
        "an unstaged modification must not be marked staged"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn parses_renames_and_non_ascii_paths() {
    let Some(dir) = temp_repo("rename") else {
        return;
    };
    std::fs::write(dir.join("old.txt"), "x\n").unwrap();
    run_git(&dir, &["add", "--", "old.txt"]);
    run_git(&dir, &["commit", "-qm", "init"]);
    run_git(&dir, &["mv", "old.txt", "café renommé.txt"]);

    let info = GitInfo::detect(&dir);
    let renamed = dir.join("café renommé.txt");
    assert_eq!(
        info.files.get(&renamed),
        Some(&GitFileStatus::Renamed),
        "a renamed non-ASCII file should be reported at its new path"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn stages_and_commits_when_git_is_available() {
    if std::process::Command::new("git")
        .arg("--version")
        .output()
        .is_err()
    {
        return; // Skip when git is unavailable.
    }
    let dir = std::env::temp_dir().join(format!("kemori-git-commit-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    let git = |args: &[&str]| {
        std::process::Command::new("git")
            .arg("-C")
            .arg(&dir)
            .args(args)
            .output()
    };
    // A fresh repository with a deterministic identity.
    assert!(git(&["init", "-q"]).unwrap().status.success());
    assert!(
        git(&["config", "user.email", "kemori@example.com"])
            .unwrap()
            .status
            .success()
    );
    assert!(
        git(&["config", "user.name", "Kemori Test"])
            .unwrap()
            .status
            .success()
    );
    std::fs::write(dir.join("a.txt"), "hello\n").unwrap();

    assert!(stage_all(&dir).is_ok());
    let result = commit_all(&dir, "initial commit");
    assert!(result.is_ok(), "commit failed: {result:?}");

    let log = git(&["log", "--oneline"]).unwrap();
    assert!(String::from_utf8_lossy(&log.stdout).contains("initial commit"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn diff_shows_working_tree_staged_and_untracked_changes() {
    if std::process::Command::new("git")
        .arg("--version")
        .output()
        .is_err()
    {
        return; // Skip when git is unavailable.
    }
    let dir = std::env::temp_dir().join(format!("kemori-git-diff-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let git = |args: &[&str]| {
        std::process::Command::new("git")
            .arg("-C")
            .arg(&dir)
            .args(args)
            .output()
    };
    assert!(git(&["init", "-q"]).unwrap().status.success());
    assert!(
        git(&["config", "user.email", "kemori@example.com"])
            .unwrap()
            .status
            .success()
    );
    assert!(
        git(&["config", "user.name", "Kemori Test"])
            .unwrap()
            .status
            .success()
    );
    let path = dir.join("a.txt");
    std::fs::write(&path, "one\n").unwrap();
    assert!(stage_all(&dir).is_ok());
    assert!(commit_all(&dir, "initial").is_ok());

    // Working-tree change.
    std::fs::write(&path, "one\ntwo\n").unwrap();
    let unstaged = diff(&dir, &path, false).unwrap();
    assert!(unstaged.contains("+two"), "unstaged diff: {unstaged}");
    assert!(diff(&dir, &path, true).unwrap().is_empty());

    // Staged change.
    stage(&dir, &path).unwrap();
    let staged = diff(&dir, &path, true).unwrap();
    assert!(staged.contains("+two"), "staged diff: {staged}");

    // Untracked file: the whole file is an addition.
    let fresh = dir.join("new.txt");
    std::fs::write(&fresh, "hello\nworld\n").unwrap();
    let untracked = diff(&dir, &fresh, false).unwrap();
    assert!(untracked.contains("+hello") && untracked.contains("+world"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn stages_and_unstages_a_file() {
    if std::process::Command::new("git")
        .arg("--version")
        .output()
        .is_err()
    {
        return; // Skip when git is unavailable.
    }
    let dir = std::env::temp_dir().join(format!("kemori-git-stage-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    // Resolve symlinks (macOS exposes the temp dir as `/var` → `/private/var`)
    // so `path` matches the repository root git reports.
    let dir = std::fs::canonicalize(&dir).unwrap();
    let git = |args: &[&str]| {
        std::process::Command::new("git")
            .arg("-C")
            .arg(&dir)
            .args(args)
            .output()
    };
    assert!(git(&["init", "-q"]).unwrap().status.success());
    std::fs::write(dir.join("a.txt"), "hello\n").unwrap();
    let path = dir.join("a.txt");

    let info = GitInfo::detect(&dir);
    assert!(info.available);
    assert!(!info.is_staged(&path), "an untracked file is not staged");

    stage(&dir, &path).unwrap();
    assert!(GitInfo::detect(&dir).is_staged(&path));

    unstage(&dir, &path).unwrap();
    assert!(!GitInfo::detect(&dir).is_staged(&path));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn line_changes_reports_added_and_modified_lines() {
    if std::process::Command::new("git")
        .arg("--version")
        .output()
        .is_err()
    {
        return;
    }
    let dir = std::env::temp_dir().join(format!("kemori-git-lines-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let dir = std::fs::canonicalize(&dir).unwrap();
    let git = |args: &[&str]| {
        std::process::Command::new("git")
            .arg("-C")
            .arg(&dir)
            .args(args)
            .output()
    };
    assert!(git(&["init", "-q"]).unwrap().status.success());
    assert!(
        git(&["config", "user.email", "kemori@example.com"])
            .unwrap()
            .status
            .success()
    );
    assert!(
        git(&["config", "user.name", "Kemori Test"])
            .unwrap()
            .status
            .success()
    );

    let path = dir.join("a.txt");
    std::fs::write(&path, "one\ntwo\nthree\n").unwrap();
    assert!(git(&["add", "--", "a.txt"]).unwrap().status.success());
    assert!(git(&["commit", "-qm", "init"]).unwrap().status.success());

    // Modify line 2 and add a line.
    std::fs::write(&path, "one\ntwo changed\nthree\nfour\n").unwrap();

    let changes = line_changes(&dir, &path);
    let kinds: Vec<(usize, GitLineChange)> =
        changes.into_iter().map(|m| (m.line, m.change)).collect();
    assert!(
        kinds.contains(&(1, GitLineChange::Modified)),
        "line 2 modified: {kinds:?}"
    );
    assert!(
        kinds.contains(&(3, GitLineChange::Added)),
        "line 4 added: {kinds:?}"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn applies_and_reverts_a_hunk() {
    if std::process::Command::new("git")
        .arg("--version")
        .output()
        .is_err()
    {
        return;
    }
    let dir = std::env::temp_dir().join(format!("kemori-git-patch-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let dir = std::fs::canonicalize(&dir).unwrap();
    let git = |args: &[&str]| {
        std::process::Command::new("git")
            .arg("-C")
            .arg(&dir)
            .args(args)
            .output()
    };
    assert!(git(&["init", "-q"]).unwrap().status.success());
    assert!(
        git(&["config", "user.email", "kemori@example.com"])
            .unwrap()
            .status
            .success()
    );
    assert!(
        git(&["config", "user.name", "Kemori Test"])
            .unwrap()
            .status
            .success()
    );

    let path = dir.join("a.txt");
    std::fs::write(&path, "one\ntwo\n").unwrap();
    assert!(git(&["add", "--", "a.txt"]).unwrap().status.success());
    assert!(git(&["commit", "-qm", "init"]).unwrap().status.success());
    std::fs::write(&path, "one\nthree\n").unwrap();

    let patch = diff(&dir, &path, false).unwrap();
    assert!(patch.contains("+three"), "{patch}");
    // `run_checked` trims its output; git apply wants the final newline.
    let patch = format!("{patch}\n");

    apply_patch(&dir, &patch, true, false).expect("revert");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "one\ntwo\n");

    apply_patch(&dir, &patch, false, false).expect("apply");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "one\nthree\n");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn line_changes_untracked_file_is_all_added() {
    if std::process::Command::new("git")
        .arg("--version")
        .output()
        .is_err()
    {
        return;
    }
    let dir = std::env::temp_dir().join(format!("kemori-git-untracked-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let dir = std::fs::canonicalize(&dir).unwrap();
    let git = |args: &[&str]| {
        std::process::Command::new("git")
            .arg("-C")
            .arg(&dir)
            .args(args)
            .output()
    };
    assert!(git(&["init", "-q"]).unwrap().status.success());

    let path = dir.join("new.txt");
    std::fs::write(&path, "a\nb\n").unwrap();

    let changes = line_changes(&dir, &path);
    assert_eq!(
        changes,
        vec![
            GitLineMarker {
                line: 0,
                change: GitLineChange::Added
            },
            GitLineMarker {
                line: 1,
                change: GitLineChange::Added
            },
        ]
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn creates_switches_and_deletes_branches() {
    let Some(dir) = temp_repo("branches") else {
        return;
    };
    std::fs::write(dir.join("a.txt"), "one\n").unwrap();
    run_git(&dir, &["add", "--", "a.txt"]);
    run_git(&dir, &["commit", "-qm", "init"]);
    let base = GitInfo::detect(&dir).branch.expect("initial branch");

    create_branch(&dir, "feature").unwrap();
    assert_eq!(GitInfo::detect(&dir).branch.as_deref(), Some("feature"));
    assert!(branches(&dir).iter().any(|branch| branch == "feature"));

    checkout(&dir, &base).unwrap();
    assert_eq!(GitInfo::detect(&dir).branch.as_deref(), Some(base.as_str()));

    delete_branch(&dir, "feature").unwrap();
    assert!(!branches(&dir).iter().any(|branch| branch == "feature"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn rejects_unsafe_branch_names() {
    assert!(valid_branch_name("").is_err());
    assert!(valid_branch_name("-option").is_err());
    assert!(valid_branch_name("with space").is_err());
    assert!(valid_branch_name("bad..name").is_err());
    assert!(valid_branch_name("feature/one").is_ok());
}

#[test]
fn reads_commit_history_and_details() {
    let Some(dir) = temp_repo("log") else {
        return;
    };
    std::fs::write(dir.join("a.txt"), "one\n").unwrap();
    run_git(&dir, &["add", "--", "a.txt"]);
    run_git(&dir, &["commit", "-qm", "first subject"]);

    let commits = log(&dir, 10).unwrap();
    assert_eq!(commits.len(), 1);
    assert_eq!(commits[0].subject, "first subject");
    assert_eq!(commits[0].author, "Kemori Test");
    assert!(!commits[0].short.is_empty());

    let details = show_commit(&dir, &commits[0].hash).unwrap();
    assert!(details.contains("first subject"));
    assert!(details.contains("a.txt"));

    assert!(show_commit(&dir, "--help").is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn reads_blame_with_author_date_and_text() {
    let Some(dir) = temp_repo("blame") else {
        return;
    };
    std::fs::write(dir.join("a.txt"), "first line\nsecond line\n").unwrap();
    run_git(&dir, &["add", "--", "a.txt"]);
    run_git(&dir, &["commit", "-qm", "initial"]);

    let lines = blame(&dir, &dir.join("a.txt")).unwrap();
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0].line, 1);
    assert_eq!(lines[0].text, "first line");
    assert_eq!(lines[0].author, "Kemori Test");
    assert!(!lines[0].short.is_empty());
    assert!(
        lines[0].date.starts_with("20"),
        "date was {:?}",
        lines[0].date
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn formats_blame_dates() {
    assert_eq!(super::blame::format_epoch_date(0), "1970-01-01");
    assert_eq!(super::blame::format_epoch_date(1_700_000_000), "2023-11-14");
}

#[test]
fn stashes_pops_and_lists_changes() {
    let Some(dir) = temp_repo("stash") else {
        return;
    };
    let file = dir.join("a.txt");
    std::fs::write(&file, "one\n").unwrap();
    run_git(&dir, &["add", "--", "a.txt"]);
    run_git(&dir, &["commit", "-qm", "initial"]);
    std::fs::write(&file, "two\n").unwrap();

    stash_push(&dir, "work in progress").unwrap();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "one\n");
    let stashes = stash_list(&dir).unwrap();
    assert_eq!(stashes.len(), 1);
    assert!(stashes[0].message.contains("work in progress"));
    assert_eq!(stashes[0].selector, "stash@{0}");

    stash_pop(&dir, 0).unwrap();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "two\n");
    assert!(stash_list(&dir).unwrap().is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn stash_apply_keeps_and_drop_removes() {
    let Some(dir) = temp_repo("stash-apply") else {
        return;
    };
    let file = dir.join("a.txt");
    std::fs::write(&file, "one\n").unwrap();
    run_git(&dir, &["add", "--", "a.txt"]);
    run_git(&dir, &["commit", "-qm", "initial"]);
    std::fs::write(&file, "two\n").unwrap();
    stash_push(&dir, "keep me").unwrap();

    stash_apply(&dir, 0).unwrap();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "two\n");
    assert_eq!(stash_list(&dir).unwrap().len(), 1);
    stash_drop(&dir, 0).unwrap();
    assert!(stash_list(&dir).unwrap().is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn amends_the_tip_commit_and_includes_staged_changes() {
    let Some(dir) = temp_repo("amend") else {
        return;
    };
    let file = dir.join("a.txt");
    std::fs::write(&file, "one\n").unwrap();
    run_git(&dir, &["add", "--", "a.txt"]);
    run_git(&dir, &["commit", "-qm", "original subject"]);
    std::fs::write(&file, "two\n").unwrap();
    run_git(&dir, &["add", "--", "a.txt"]);

    amend(&dir, "amended subject").unwrap();
    let commits = log(&dir, 1).unwrap();
    assert_eq!(commits[0].subject, "amended subject");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "two\n");
    assert!(GitInfo::detect(&dir).files.is_empty());
    assert!(amend(&dir, " ").is_err());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn stages_and_unstages_one_hunk_in_the_index() {
    let Some(dir) = temp_repo("hunk-stage") else {
        return;
    };
    let file = dir.join("a.txt");
    let original: String = (1..=30).map(|n| format!("line {n}\n")).collect();
    std::fs::write(&file, &original).unwrap();
    run_git(&dir, &["add", "--", "a.txt"]);
    run_git(&dir, &["commit", "-qm", "initial"]);
    let changed =
        original
            .replacen("line 1\n", "line one\n", 1)
            .replacen("line 30\n", "line thirty\n", 1);
    std::fs::write(&file, &changed).unwrap();

    let text = diff(&dir, &file, false).unwrap();
    let second = text
        .match_indices("\n@@")
        .nth(1)
        .map(|(index, _)| index + 1)
        .expect("two hunks");
    let patch = &text[..second];
    apply_patch(&dir, patch, false, true).unwrap();

    let staged = diff(&dir, &file, true).unwrap();
    assert!(staged.contains("line one"));
    assert!(!staged.contains("line thirty"));
    let working = diff(&dir, &file, false).unwrap();
    assert!(!working.contains("line one"));
    assert!(working.contains("line thirty"));

    apply_patch(&dir, patch, true, true).unwrap();
    assert!(diff(&dir, &file, true).unwrap().is_empty());
    let working = diff(&dir, &file, false).unwrap();
    assert!(working.contains("line one"));
    assert!(working.contains("line thirty"));
    let _ = std::fs::remove_dir_all(&dir);
}

fn conflicted_repo(name: &str) -> Option<PathBuf> {
    let dir = temp_repo(name)?;
    let file = dir.join("a.txt");
    std::fs::write(&file, "base\n").unwrap();
    run_git(&dir, &["add", "--", "a.txt"]);
    run_git(&dir, &["commit", "-qm", "base"]);
    let base = GitInfo::detect(&dir).branch?;
    run_git(&dir, &["checkout", "-qb", "side"]);
    std::fs::write(&file, "incoming\n").unwrap();
    run_git(&dir, &["add", "--", "a.txt"]);
    run_git(&dir, &["commit", "-qm", "side"]);
    run_git(&dir, &["checkout", "-q", &base]);
    std::fs::write(&file, "current\n").unwrap();
    run_git(&dir, &["add", "--", "a.txt"]);
    run_git(&dir, &["commit", "-qm", "current"]);
    run_git(&dir, &["merge", "side"]);
    Some(dir)
}

#[test]
fn lists_and_resolves_a_conflict_to_the_current_side() {
    let Some(dir) = conflicted_repo("conflict-ours") else {
        return;
    };
    let file = dir.join("a.txt");
    assert_eq!(conflicts(&dir).unwrap(), vec![file.clone()]);
    resolve_conflict(&dir, &file, ConflictSide::Ours).unwrap();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "current\n");
    assert!(conflicts(&dir).unwrap().is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn resolving_both_sides_keeps_both_blocks() {
    let Some(dir) = conflicted_repo("conflict-both") else {
        return;
    };
    let file = dir.join("a.txt");
    resolve_conflict(&dir, &file, ConflictSide::Both).unwrap();
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains("current"));
    assert!(text.contains("incoming"));
    assert!(!text.contains("<<<<<<<"));
    assert!(conflicts(&dir).unwrap().is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}
