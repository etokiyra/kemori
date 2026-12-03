use super::*;

/// Which side of a merge conflict to keep.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConflictSide {
    Ours,
    Theirs,
    Both,
}

impl ConflictSide {
    pub fn label(self) -> &'static str {
        match self {
            ConflictSide::Ours => "current",
            ConflictSide::Theirs => "incoming",
            ConflictSide::Both => "both",
        }
    }
}

/// Files with unresolved merge conflicts.
pub fn conflicts(root: &Path) -> Result<Vec<PathBuf>, String> {
    let output = run_captured_checked(
        root,
        &["diff", "--name-only", "--diff-filter=U", "-z"],
        2 * 1024 * 1024,
    )?;
    Ok(output
        .split('\0')
        .filter(|path| !path.is_empty())
        .map(|path| root.join(path))
        .collect())
}

/// Keep one side of a conflicted file and mark it resolved.
///
/// `Both` removes the conflict markers while keeping the current and incoming
/// blocks in marker order; the base section of a diff3 conflict is discarded.
pub fn resolve_conflict(root: &Path, path: &Path, side: ConflictSide) -> Result<String, String> {
    let path_arg = path.to_string_lossy().to_string();
    if side == ConflictSide::Both {
        let text = std::fs::read_to_string(path).map_err(|err| err.to_string())?;
        let resolved = keep_both_sides(&text)?;
        std::fs::write(path, resolved).map_err(|err| err.to_string())?;
    } else {
        let flag = match side {
            ConflictSide::Ours => "--ours",
            ConflictSide::Theirs => "--theirs",
            ConflictSide::Both => unreachable!(),
        };
        run_captured_checked(
            root,
            &["checkout", flag, "--", path_arg.as_str()],
            2 * 1024 * 1024,
        )?;
    }
    run_captured_checked(root, &["add", "--", path_arg.as_str()], 2 * 1024 * 1024)?;
    Ok(format!(
        "Kept {} version of {}",
        side.label(),
        path.display()
    ))
}

fn keep_both_sides(text: &str) -> Result<String, String> {
    let mut out = String::new();
    let mut mode = 0u8; // 0 = normal, 1 = ours, 2 = theirs, 3 = base
    let mut saw = false;
    for line in text.lines() {
        if line.starts_with("<<<<<<<") {
            mode = 1;
            saw = true;
        } else if line.starts_with("|||||||") && mode == 1 {
            mode = 3;
        } else if line == "=======" && mode != 0 {
            mode = 2;
        } else if line.starts_with(">>>>>>>") && mode != 0 {
            mode = 0;
        } else if mode != 3 {
            out.push_str(line);
            out.push('\n');
        }
    }
    if !saw {
        return Err("No conflict markers found".to_string());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_sides_drop_markers_and_base() {
        let text = "before\n<<<<<<< HEAD\nours\n||||||| base\nbase\n=======\ntheirs\n>>>>>>> branch\nafter\n";
        assert_eq!(
            keep_both_sides(text).unwrap(),
            "before\nours\ntheirs\nafter\n"
        );
        assert!(keep_both_sides("no conflict\n").is_err());
    }
}
