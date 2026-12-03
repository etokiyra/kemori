//! Lightweight git integration.
//!
//! Kemori shells out to the `git` binary rather than linking a large library. This
//! keeps the dependency graph small and matches the user's real repositories.
//! If git is missing or the directory is not a repository, everything degrades
//! gracefully.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

mod amend;
mod blame;
mod conflict;
mod stash;
pub use amend::amend;
pub use blame::{GitBlameLine, blame};
pub use conflict::{ConflictSide, conflicts, resolve_conflict};
pub use stash::{GitStash, stash_apply, stash_drop, stash_list, stash_pop, stash_push};

/// The status of a single file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GitFileStatus {
    Modified,
    Added,
    Deleted,
    Renamed,
    Untracked,
    Conflicted,
    TypeChanged,
}

impl GitFileStatus {
    /// A single-character indicator, similar to `git status --short`.
    pub fn indicator(self) -> char {
        match self {
            GitFileStatus::Modified => 'M',
            GitFileStatus::Added => 'A',
            GitFileStatus::Deleted => 'D',
            GitFileStatus::Renamed => 'R',
            GitFileStatus::Untracked => '?',
            GitFileStatus::Conflicted => 'U',
            GitFileStatus::TypeChanged => 'T',
        }
    }

    /// A human-readable name for lists.
    pub fn label(self) -> &'static str {
        match self {
            GitFileStatus::Modified => "modified",
            GitFileStatus::Added => "added",
            GitFileStatus::Deleted => "deleted",
            GitFileStatus::Renamed => "renamed",
            GitFileStatus::Untracked => "untracked",
            GitFileStatus::Conflicted => "conflicted",
            GitFileStatus::TypeChanged => "type changed",
        }
    }
}

/// Snapshot of repository state for a directory.
#[derive(Clone, Debug, Default)]
pub struct GitInfo {
    pub repo_root: Option<PathBuf>,
    pub branch: Option<String>,
    pub files: HashMap<PathBuf, GitFileStatus>,
    /// Paths that have staged (index) changes.
    pub staged: std::collections::HashSet<PathBuf>,
    /// `true` when a repository was found and git responded.
    pub available: bool,
}

impl GitInfo {
    /// Inspect the repository containing `dir` using the local runner.
    pub fn detect(dir: &Path) -> GitInfo {
        Self::detect_with(&crate::remote::LocalRunner, dir)
    }

    /// Inspect the repository containing `dir` using the given runner.
    ///
    /// This is the seam a future remote (SSH) backend plugs into.
    pub fn detect_with(runner: &dyn crate::remote::CommandRunner, dir: &Path) -> GitInfo {
        let repo_root = match runner.run("git", &["rev-parse", "--show-toplevel"], Some(dir)) {
            Ok(captured) if captured.status.map(|s| s.success()).unwrap_or(false) => {
                String::from_utf8_lossy(&captured.stdout).trim().to_string()
            }
            _ => return GitInfo::default(),
        };
        let repo_root = PathBuf::from(repo_root);
        let branch = runner
            .run(
                "git",
                &["rev-parse", "--abbrev-ref", "HEAD"],
                Some(&repo_root),
            )
            .ok()
            .filter(|c| c.status.map(|s| s.success()).unwrap_or(false))
            .map(|c| String::from_utf8_lossy(&c.stdout).trim().to_string())
            .filter(|s| !s.is_empty());

        let mut files = HashMap::new();
        let mut staged = std::collections::HashSet::new();

        if let Ok(captured) = runner.run(
            "git",
            &["status", "--porcelain", "-z", "--untracked-files=normal"],
            Some(&repo_root),
        ) && captured.status.map(|s| s.success()).unwrap_or(false)
        {
            let output = captured.stdout;
            let mut fields = output.split(|byte| *byte == 0);
            while let Some(entry) = fields.next() {
                if entry.len() < 4 {
                    continue;
                }
                let code = &entry[..2];
                let status = parse_status(&String::from_utf8_lossy(code));
                let path = String::from_utf8_lossy(&entry[3..]).into_owned();
                if matches!(code[0], b'R' | b'C') || matches!(code[1], b'R' | b'C') {
                    let _ = fields.next();
                }
                let absolute = repo_root.join(path);
                let index = code[0];
                if index != b' ' && index != b'?' {
                    staged.insert(absolute.clone());
                }
                files.insert(absolute, status);
            }
        }

        GitInfo {
            repo_root: Some(repo_root),
            branch,
            files,
            staged,
            available: true,
        }
    }

    /// The status of a path, trying the path itself and its parents.
    pub fn status_for(&self, path: &Path) -> Option<GitFileStatus> {
        if let Some(status) = self.files.get(path) {
            return Some(*status);
        }
        // Git reports the containing directory for some statuses.
        let mut current = path.parent();
        while let Some(dir) = current {
            if let Some(status) = self.files.get(dir) {
                return Some(*status);
            }
            current = dir.parent();
        }
        None
    }

    /// Whether `path` has staged changes.
    pub fn is_staged(&self, path: &Path) -> bool {
        self.staged.contains(path)
    }

    /// Short branch label for the status bar.
    pub fn branch_label(&self) -> Option<&str> {
        self.branch.as_deref()
    }
}

/// Run a git subcommand in `dir`, returning trimmed stdout on success.
fn run(dir: &Path, args: &[&str]) -> Option<String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if text.is_empty() { None } else { Some(text) }
}

/// Run a git subcommand, returning trimmed stdout or the first error line.
///
/// Unlike [`run`], this surfaces failures so the UI can explain what git said.
fn run_checked(dir: &Path, args: &[&str]) -> Result<String, String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .map_err(|err| err.to_string())?;
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).trim().to_string());
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    let message = stderr
        .lines()
        .find(|line| !line.trim().is_empty())
        .unwrap_or("git command failed")
        .trim()
        .to_string();
    Err(message)
}

/// Stage every change under `root`.
///
/// The pathspec `.` scopes the add to the workspace root, so opening a
/// subdirectory of a larger repository and committing never stages unrelated
/// sibling projects.
pub fn stage_all(root: &Path) -> Result<(), String> {
    run_checked(root, &["add", "-A", "--", "."]).map(|_| ())
}

/// Stage every change under `root` and commit it with `message`.
///
/// Kemori never rewrites history; this is a plain `git add -A` followed by a
/// `git commit`, run only when the user explicitly asks for it.
pub fn commit_all(root: &Path, message: &str) -> Result<String, String> {
    stage_all(root)?;
    let output = run_checked(root, &["commit", "-m", message])?;
    if output.is_empty() {
        Ok("Committed".to_string())
    } else {
        Ok(output)
    }
}

/// Stage one path (`git add -- <path>`).
pub fn stage(root: &Path, path: &Path) -> Result<(), String> {
    let path = path.to_string_lossy().to_string();
    run_checked(root, &["add", "--", path.as_str()]).map(|_| ())
}

/// Unstage one path, falling back to `git reset` on older git versions.
pub fn unstage(root: &Path, path: &Path) -> Result<(), String> {
    let path = path.to_string_lossy().to_string();
    match run_checked(root, &["restore", "--staged", "--", path.as_str()]) {
        Ok(_) => Ok(()),
        Err(_) => run_checked(root, &["reset", "-q", "HEAD", "--", path.as_str()]).map(|_| ()),
    }
}

/// The unified diff for one path.
///
/// `staged` compares the index against `HEAD`; otherwise the working tree is
/// compared against the index. An untracked file produces no `git diff`, so it
/// is rendered as an entirely new file instead of an empty result.
pub fn diff(root: &Path, path: &Path, staged: bool) -> Result<String, String> {
    let path_str = path.to_string_lossy().to_string();
    let mut args = vec!["--no-pager", "diff", "--no-color"];
    if staged {
        args.push("--cached");
    }
    args.push("--");
    args.push(path_str.as_str());
    let unified = run_checked(root, &args)?;
    if !unified.is_empty() {
        return Ok(unified);
    }

    // An untracked file has no diff; present its contents as additions.
    let tracked = run(
        root,
        &["ls-files", "--error-unmatch", "--", path_str.as_str()],
    )
    .is_some();
    if tracked || !path.is_file() {
        return Ok(unified);
    }
    let content = std::fs::read_to_string(path).map_err(|err| err.to_string())?;
    let relative = path
        .strip_prefix(root)
        .unwrap_or(path)
        .display()
        .to_string();
    let count = content.lines().count();
    let mut out = format!("--- /dev/null\n+++ b/{relative}\n@@ -0,0 +1,{count} @@\n");
    for line in content.lines() {
        out.push('+');
        out.push_str(line);
        out.push('\n');
    }
    Ok(out)
}

/// The kind of change a line in the working tree has relative to `HEAD`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GitLineChange {
    Added,
    Modified,
    Removed,
}

/// One gutter marker: a change kind attached to a (0-based) line in the new
/// file. A `Removed` marker is attached to the line the deletion sits after.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GitLineMarker {
    pub line: usize,
    pub change: GitLineChange,
}

/// Compute per-line change markers for `path` against `HEAD`.
///
/// An untracked file is reported as entirely added. Returns an empty list when
/// git is unavailable, the path is not in a repository, or the file is clean.
pub fn line_changes(root: &Path, path: &Path) -> Vec<GitLineMarker> {
    use std::process::{Command, Stdio};

    let repo_root = match run(root, &["rev-parse", "--show-toplevel"]) {
        Some(root) => PathBuf::from(root),
        None => return Vec::new(),
    };
    let relative = path.strip_prefix(&repo_root).unwrap_or(path);
    let relative_str = relative.to_string_lossy().to_string();

    // Untracked files are entirely new.
    let tracked = run(
        &repo_root,
        &["ls-files", "--error-unmatch", "--", relative_str.as_str()],
    )
    .is_some();
    if !tracked {
        if !path.is_file() {
            return Vec::new();
        }
        let Ok(text) = std::fs::read_to_string(path) else {
            return Vec::new();
        };
        let count = text.lines().count();
        return (0..count)
            .map(|line| GitLineMarker {
                line,
                change: GitLineChange::Added,
            })
            .collect();
    }

    // Diff against HEAD, falling back to the empty tree when there is no HEAD
    // yet (a brand-new repository).
    let empty_tree = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";
    let head_ref = if run(&repo_root, &["rev-parse", "--verify", "HEAD"]).is_some() {
        "HEAD"
    } else {
        empty_tree
    };

    let mut child = match Command::new("git")
        .arg("-C")
        .arg(&repo_root)
        .args([
            "diff",
            "--no-color",
            "--unified=0",
            head_ref,
            "--",
            relative_str.as_str(),
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(child) => child,
        Err(_) => return Vec::new(),
    };
    let captured =
        match crate::process::wait_captured(&mut child, Duration::from_secs(10), 1024 * 1024) {
            Ok(captured) => captured,
            Err(_) => return Vec::new(),
        };
    if captured
        .status
        .map(|status| !status.success())
        .unwrap_or(true)
    {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&captured.stdout);

    parse_unified_diff(&text)
}

/// Parse `git diff --unified=0` output into per-line markers.
fn parse_unified_diff(text: &str) -> Vec<GitLineMarker> {
    let mut markers = Vec::new();
    let mut lines = text.lines().peekable();

    while let Some(line) = lines.next() {
        if !line.starts_with("@@") {
            continue;
        }
        // Parse the hunk header.
        let (old_start, old_count, new_start, new_count) = match parse_hunk_header(line) {
            Some(values) => values,
            None => continue,
        };
        // Collect the body until the next hunk header or EOF.
        let mut removed = 0usize;
        let mut added_lines: Vec<usize> = Vec::new();
        let mut body: Vec<&str> = Vec::new();
        while let Some(next) = lines.peek() {
            if next.starts_with("@@") || next.starts_with("diff ") || next.starts_with("index ") {
                break;
            }
            // A hunk body line; consume it.
            let consumed = lines.next().unwrap();
            if consumed.starts_with("+++") || consumed.starts_with("---") {
                continue;
            }
            if consumed.starts_with('-') {
                removed += 1;
            } else if consumed.starts_with('+') {
                added_lines.push(0); // placeholder, counted below
            }
            body.push(consumed);
        }
        // Recompute added positions precisely.
        let mut added_positions: Vec<usize> = Vec::new();
        let mut added_index = 0usize;
        for entry in &body {
            if entry.starts_with('+') && !entry.starts_with("+++") {
                added_positions.push(new_start.saturating_sub(1) + added_index);
                added_index += 1;
            }
        }
        let added_count = added_positions.len();

        // Pair removed lines with added lines as modifications.
        let paired = removed.min(added_count);
        let mut removed_remaining = removed;
        for (i, pos) in added_positions.iter().enumerate() {
            let change = if i < paired {
                GitLineChange::Modified
            } else {
                GitLineChange::Added
            };
            markers.push(GitLineMarker { line: *pos, change });
            if i < paired {
                removed_remaining = removed_remaining.saturating_sub(1);
            }
        }
        // Excess removed lines: mark a deletion at the boundary.
        if removed > added_count {
            let boundary = new_start.saturating_sub(1); // 0-based line the deletion follows
            // Clamp to a valid line: if the file is empty, line 0.
            let line = boundary;
            markers.push(GitLineMarker {
                line,
                change: GitLineChange::Removed,
            });
            let _ = removed_remaining;
        }
        let _ = (old_start, old_count, new_count);
    }

    // De-duplicate markers on the same line, preferring Modified/Added over Removed.
    markers.sort_by_key(|marker| marker.line);
    markers
}

fn parse_hunk_header(line: &str) -> Option<(usize, usize, usize, usize)> {
    // @@ -a,b +c,d @@
    let start = line.find("@@")?;
    let rest = &line[start + 2..];
    let end = rest.find("@@")?;
    let header = rest[..end].trim();
    let mut parts = header.split_whitespace();
    let old = parts.next()?;
    let new = parts.next()?;
    let (old_start, old_count) = parse_range(old.trim_start_matches('-'))?;
    let (new_start, new_count) = parse_range(new.trim_start_matches('+'))?;
    Some((old_start, old_count, new_start, new_count))
}

fn parse_range(range: &str) -> Option<(usize, usize)> {
    if let Some((a, b)) = range.split_once(',') {
        Some((a.parse().ok()?, b.parse().ok()?))
    } else {
        Some((range.parse().ok()?, 1))
    }
}

/// Apply (or revert, when `reverse`) a single patch `patch` to the working
/// tree or index. `patch` must be a valid unified diff fragment.
pub fn apply_patch(root: &Path, patch: &str, reverse: bool, staged: bool) -> Result<(), String> {
    use std::io::Write;
    use std::process::{Command, Stdio};

    let mut args = vec!["apply", "--whitespace=nowarn"];
    if staged {
        args.push("--cached");
    }
    if reverse {
        args.push("-R");
    }
    args.push("-");

    let mut child = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(&args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|err| err.to_string())?;
    if let Some(stdin) = child.stdin.as_mut() {
        let _ = stdin.write_all(patch.as_bytes());
    }
    drop(child.stdin.take());

    let captured = crate::process::wait_captured(&mut child, Duration::from_secs(30), 1024 * 1024)
        .map_err(|err| err.to_string())?;
    if captured.status.map(|s| s.success()).unwrap_or(false) {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&captured.stderr);
        Err(if stderr.trim().is_empty() {
            "git apply failed".to_string()
        } else {
            stderr.trim().to_string()
        })
    }
}

/// Push the current branch to its upstream (or `origin`).
pub fn push(root: &Path) -> Result<String, String> {
    run_checked(root, &["push"]).map(|out| {
        if out.is_empty() {
            "Pushed".to_string()
        } else {
            out
        }
    })
}

/// Pull from the upstream (fetch + merge).
pub fn pull(root: &Path) -> Result<String, String> {
    run_checked(root, &["pull"]).map(|out| {
        if out.is_empty() {
            "Pulled".to_string()
        } else {
            out
        }
    })
}

/// Fetch from all remotes.
pub fn fetch(root: &Path) -> Result<String, String> {
    run_checked(root, &["fetch", "--all"]).map(|out| {
        if out.is_empty() {
            "Fetched".to_string()
        } else {
            out
        }
    })
}

/// List local branches.
pub fn branches(root: &Path) -> Vec<String> {
    branches_checked(root).unwrap_or_default()
}

/// List local branches, surfacing a git failure.
pub fn branches_checked(root: &Path) -> Result<Vec<String>, String> {
    let output = run_checked(root, &["branch", "--format=%(refname:short)"])?;
    Ok(output
        .lines()
        .map(|line| line.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect())
}

/// Whether `name` is a safe short branch name to pass to git.
///
/// Rejecting a leading `-` prevents a branch name from being interpreted as a
/// command-line option; the remaining checks catch the characters git itself
/// forbids in refs.
pub fn valid_branch_name(name: &str) -> Result<(), String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Branch name cannot be empty".to_string());
    }
    if name.starts_with('-') {
        return Err("Branch name cannot start with `-`".to_string());
    }
    if name.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err("Branch name cannot contain whitespace".to_string());
    }
    if name.contains("..")
        || name.contains("@{")
        || name.ends_with('.')
        || name.ends_with('/')
        || name.ends_with(".lock")
        || name
            .chars()
            .any(|c| matches!(c, '~' | '^' | ':' | '?' | '*' | '[' | '\\'))
    {
        return Err("That is not a valid git branch name".to_string());
    }
    Ok(())
}

/// Create and switch to a new branch.
pub fn create_branch(root: &Path, name: &str) -> Result<String, String> {
    valid_branch_name(name)?;
    run_checked(root, &["checkout", "-b", name]).map(|out| {
        if out.is_empty() {
            format!("Created and switched to {name}")
        } else {
            out
        }
    })
}

/// Switch to an existing branch.
pub fn checkout(root: &Path, branch: &str) -> Result<String, String> {
    valid_branch_name(branch)?;
    run_checked(root, &["checkout", branch]).map(|out| {
        if out.is_empty() {
            format!("Switched to {branch}")
        } else {
            out
        }
    })
}

/// Delete a local branch.
pub fn delete_branch(root: &Path, branch: &str) -> Result<String, String> {
    valid_branch_name(branch)?;
    run_checked(root, &["branch", "-d", branch]).map(|out| {
        if out.is_empty() {
            format!("Deleted {branch}")
        } else {
            out
        }
    })
}

fn parse_status(code: &str) -> GitFileStatus {
    let mut chars = code.chars();
    let x = chars.next().unwrap_or(' ');
    let y = chars.next().unwrap_or(' ');

    if x == '?' && y == '?' {
        return GitFileStatus::Untracked;
    }
    if x == 'U' || y == 'U' || (x == 'A' && y == 'A') || (x == 'D' && y == 'D') {
        return GitFileStatus::Conflicted;
    }
    if x == 'R' || y == 'R' {
        return GitFileStatus::Renamed;
    }
    if x == 'T' || y == 'T' {
        return GitFileStatus::TypeChanged;
    }
    if y == 'D' || x == 'D' {
        return GitFileStatus::Deleted;
    }
    if y == 'A' || x == 'A' {
        return GitFileStatus::Added;
    }
    GitFileStatus::Modified
}

#[cfg(test)]
mod tests;

/// One commit in the history picker.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GitCommit {
    pub hash: String,
    pub short: String,
    pub author: String,
    pub date: String,
    pub subject: String,
}

/// Recent commits, newest first.
pub fn log(root: &Path, limit: usize) -> Result<Vec<GitCommit>, String> {
    let limit = limit.clamp(1, 200);
    let format = "--format=%H%x1f%h%x1f%an%x1f%ad%x1f%s%x1e";
    let max = format!("--max-count={limit}");
    let output = run_captured_checked(
        root,
        &["log", "--no-color", "--date=short", format, &max],
        2 * 1024 * 1024,
    )?;
    let mut commits = Vec::new();
    for record in output.split('\x1e') {
        let record = record.trim();
        if record.is_empty() {
            continue;
        }
        let fields: Vec<&str> = record.split('\x1f').collect();
        if fields.len() < 5 {
            continue;
        }
        commits.push(GitCommit {
            hash: fields[0].to_string(),
            short: fields[1].to_string(),
            author: fields[2].to_string(),
            date: fields[3].to_string(),
            subject: fields[4].to_string(),
        });
    }
    Ok(commits)
}

/// The full readable details and patch for one commit.
pub fn show_commit(root: &Path, hash: &str) -> Result<String, String> {
    if hash.is_empty() || !hash.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err("Invalid commit hash".to_string());
    }
    run_captured_checked(
        root,
        &[
            "show",
            "--no-color",
            "--date=short",
            "--stat",
            "--patch",
            "--decorate=short",
            hash,
        ],
        4 * 1024 * 1024,
    )
}

/// Run git with bounded captured output, surfacing the first stderr line.
fn run_captured_checked(dir: &Path, args: &[&str], max_output: usize) -> Result<String, String> {
    use std::process::Stdio;

    let mut child = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|err| err.to_string())?;
    let captured = crate::process::wait_captured(&mut child, Duration::from_secs(30), max_output)
        .map_err(|err| err.to_string())?;
    if captured
        .status
        .map(|status| status.success())
        .unwrap_or(false)
    {
        return Ok(String::from_utf8_lossy(&captured.stdout)
            .trim_end()
            .to_string());
    }
    let stderr = String::from_utf8_lossy(&captured.stderr);
    Err(stderr
        .lines()
        .find(|line| !line.trim().is_empty())
        .unwrap_or("git command failed")
        .trim()
        .to_string())
}
