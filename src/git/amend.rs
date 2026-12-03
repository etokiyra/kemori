use super::*;

/// Amend the tip commit's message with already-staged changes.
///
/// Nothing is staged automatically: amend should never sweep unrelated
/// working-tree edits into the previous commit.
pub fn amend(root: &Path, message: &str) -> Result<String, String> {
    let message = message.trim();
    if message.is_empty() {
        return Err("Commit message cannot be empty".to_string());
    }
    run_captured_checked(root, &["commit", "--amend", "-m", message], 2 * 1024 * 1024).map(|out| {
        if out.is_empty() {
            "Amended commit".to_string()
        } else {
            out
        }
    })
}
