use super::*;

/// One entry in `git stash list`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GitStash {
    /// Zero-based stash index, as used by `stash@{index}`.
    pub index: usize,
    pub selector: String,
    pub message: String,
    pub date: String,
}

/// List saved stashes, newest first.
pub fn stash_list(root: &Path) -> Result<Vec<GitStash>, String> {
    let output = run_captured_checked(
        root,
        &["stash", "list", "--format=%gd%x1f%gs%x1f%cr"],
        1024 * 1024,
    )?;
    Ok(parse_stash_list(&output))
}

fn parse_stash_list(output: &str) -> Vec<GitStash> {
    output
        .lines()
        .filter_map(|line| {
            let mut fields = line.splitn(3, '\x1f');
            let selector = fields.next()?.trim().to_string();
            let message = fields.next().unwrap_or("").to_string();
            let date = fields.next().unwrap_or("").to_string();
            let index = selector
                .strip_prefix("stash@{")?
                .strip_suffix('}')?
                .parse()
                .ok()?;
            Some(GitStash {
                index,
                selector,
                message,
                date,
            })
        })
        .collect()
}

/// Save tracked working-tree changes as a stash.
pub fn stash_push(root: &Path, message: &str) -> Result<String, String> {
    let message = message.trim();
    let args = if message.is_empty() {
        vec!["stash", "push"]
    } else {
        vec!["stash", "push", "-m", message]
    };
    run_captured_checked(root, &args, 1024 * 1024).map(|out| {
        if out.is_empty() {
            "Stashed changes".to_string()
        } else {
            out
        }
    })
}

/// Restore a stash and remove it from the list.
pub fn stash_pop(root: &Path, index: usize) -> Result<String, String> {
    let selector = format!("stash@{{{index}}}");
    run_captured_checked(root, &["stash", "pop", &selector], 4 * 1024 * 1024).map(|out| {
        if out.is_empty() {
            format!("Popped {selector}")
        } else {
            out
        }
    })
}

/// Restore a stash while keeping it in the list.
pub fn stash_apply(root: &Path, index: usize) -> Result<String, String> {
    let selector = format!("stash@{{{index}}}");
    run_captured_checked(root, &["stash", "apply", &selector], 4 * 1024 * 1024).map(|out| {
        if out.is_empty() {
            format!("Applied {selector}")
        } else {
            out
        }
    })
}

/// Remove a stash without restoring it.
pub fn stash_drop(root: &Path, index: usize) -> Result<String, String> {
    let selector = format!("stash@{{{index}}}");
    run_captured_checked(root, &["stash", "drop", &selector], 1024 * 1024).map(|out| {
        if out.is_empty() {
            format!("Dropped {selector}")
        } else {
            out
        }
    })
}
