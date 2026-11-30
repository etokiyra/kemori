use crate::language::tools::SCALAFMT_VERSION;

/// Format Scala with `scalafmt --stdin`.
///
/// The project's `.scalafmt.conf` is honoured when one exists, with its
/// `version` line rewritten to the pinned formatter: a native Scalafmt binary
/// refuses to run when the configured version differs from its own. Without a
/// config, the current Scala 3 dialect is used.
pub fn scalafmt(path: &Path, text: &str) -> FormatOutcome {
    let config = scalafmt_config(path)
        .and_then(|config| std::fs::read_to_string(config).ok())
        .map(|contents| force_scalafmt_version(&contents))
        .unwrap_or_else(|| format!("version = {SCALAFMT_VERSION}\nrunner.dialect = scala3\n"));
    let filename = path.to_string_lossy().into_owned();
    run(
        "scalafmt",
        &[
            "--stdin",
            "--stdout",
            "--assume-filename",
            filename.as_str(),
            "--config-str",
            config.as_str(),
        ],
        text,
        "scalafmt",
        "install it from Language Setup… (Kemori provisions scalafmt)",
    )
}

/// The nearest `.scalafmt.conf` at or above the file being formatted.
fn scalafmt_config(path: &Path) -> Option<std::path::PathBuf> {
    let mut dir = path.parent()?.to_path_buf();
    loop {
        let candidate = dir.join(".scalafmt.conf");
        if candidate.is_file() {
            return Some(candidate);
        }
        if !dir.pop() {
            return None;
        }
    }
}

/// Rewrite a Scalafmt config's `version` so the native binary accepts it.
fn force_scalafmt_version(contents: &str) -> String {
    let mut rewritten = String::with_capacity(contents.len() + 32);
    let mut found = false;
    for line in contents.lines() {
        if line.trim_start().starts_with("version") {
            rewritten.push_str(&format!("version = {SCALAFMT_VERSION}\n"));
            found = true;
        } else {
            rewritten.push_str(line);
            rewritten.push('\n');
        }
    }
    if !found {
        rewritten.insert_str(0, &format!("version = {SCALAFMT_VERSION}\n"));
    }
    rewritten
}
