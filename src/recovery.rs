//! Crash-recovery snapshots for dirty buffers.
//!
//! These are not autosaves of the user's files: they live under Kemori's state
//! directory and are only used to recover unsaved text after a crash or a forced
//! quit. The format is a small JSON object parsed without derive macros, matching
//! the session and recent stores.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

/// One dirty buffer captured for recovery.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecoverySnapshot {
    pub path: PathBuf,
    pub text: String,
    pub cursor: (usize, usize),
}

/// Everything recoverable for one project root.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Recovery {
    pub root: PathBuf,
    pub snapshots: Vec<RecoverySnapshot>,
}

impl Recovery {
    pub fn new(root: &Path) -> Self {
        Recovery {
            root: root.to_path_buf(),
            snapshots: Vec::new(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.snapshots.is_empty()
    }

    pub fn len(&self) -> usize {
        self.snapshots.len()
    }

    /// Load recovery data for `root`, if it exists and is valid.
    pub fn load(root: &Path) -> Option<Recovery> {
        recovery_path(root).and_then(|path| Recovery::load_from(&path))
    }

    pub fn load_from(path: &Path) -> Option<Recovery> {
        let text = std::fs::read_to_string(path).ok()?;
        let value: Value = serde_json::from_str(&text).ok()?;
        Some(Recovery::from_value(&value))
    }

    /// Persist the recovery file atomically.
    pub fn save_to(&self, path: &Path) -> std::io::Result<()> {
        let text = serde_json::to_string_pretty(&self.to_value()).map_err(std::io::Error::other)?;
        crate::filesystem::write_atomic(path, &text)
    }

    /// Remove the recovery file after it has been restored or discarded.
    pub fn remove(root: &Path) {
        if let Some(path) = recovery_path(root) {
            let _ = std::fs::remove_file(path);
        }
    }

    pub fn from_value(value: &Value) -> Recovery {
        let root = value
            .get("root")
            .and_then(Value::as_str)
            .map(PathBuf::from)
            .unwrap_or_default();
        let snapshots = value
            .get("snapshots")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| {
                        Some(RecoverySnapshot {
                            path: PathBuf::from(item.get("path")?.as_str()?),
                            text: item.get("text")?.as_str()?.to_string(),
                            cursor: cursor_pair(item.get("cursor")?)?,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        Recovery { root, snapshots }
    }

    pub fn to_value(&self) -> Value {
        json!({
            "root": self.root.to_string_lossy(),
            "snapshots": self.snapshots.iter().map(|snapshot| json!({
                "path": snapshot.path.to_string_lossy(),
                "text": snapshot.text,
                "cursor": [snapshot.cursor.0, snapshot.cursor.1],
            })).collect::<Vec<_>>(),
        })
    }
}

fn cursor_pair(item: &Value) -> Option<(usize, usize)> {
    let pair = item.as_array()?;
    Some((
        pair.first()?.as_u64()? as usize,
        pair.get(1)?.as_u64()? as usize,
    ))
}

/// The recovery file for a project root, if a state directory is available.
pub fn recovery_path(root: &Path) -> Option<PathBuf> {
    let base = crate::recent::state_dir()?;
    let key = fnv1a(root.to_string_lossy().as_bytes());
    Some(base.join(format!("recovery-{key:016x}.json")))
}

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for &byte in bytes {
        hash ^= byte as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_snapshots_through_disk() {
        let dir = std::env::temp_dir().join(format!("kemori-recovery-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("recovery.json");
        let recovery = Recovery {
            root: PathBuf::from("/tmp/project"),
            snapshots: vec![RecoverySnapshot {
                path: PathBuf::from("/tmp/project/src/main.rs"),
                text: "fn main() {}\n".to_string(),
                cursor: (2, 3),
            }],
        };
        recovery.save_to(&path).unwrap();
        assert_eq!(Recovery::load_from(&path), Some(recovery));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn malformed_snapshots_are_skipped() {
        let value = serde_json::json!({
            "root": "/tmp/project",
            "snapshots": [
                { "path": "/tmp/a.rs", "text": "a", "cursor": [1, 2] },
                { "path": "/tmp/b.rs", "text": "b" },
                "nonsense"
            ]
        });
        let recovery = Recovery::from_value(&value);
        assert_eq!(recovery.snapshots.len(), 1);
        assert_eq!(recovery.snapshots[0].path, PathBuf::from("/tmp/a.rs"));
        assert_eq!(recovery.snapshots[0].cursor, (1, 2));
    }
}
