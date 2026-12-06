//! Per-project session persistence.
//!
//! Kemori remembers which files were open, where the cursor was and which
//! directories were expanded, so reopening a project resumes where you left
//! off. State lives in the user's state directory — never inside the project —
//! keyed by the canonical project root, and is written on quit.
//!
//! The format is a small JSON object, parsed without derive macros to keep the
//! dependency surface minimal.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

/// One file's persisted undo history.
#[derive(Clone, Debug, PartialEq)]
pub struct PersistedHistory {
    pub path: PathBuf,
    /// FNV-1a of the buffer text the history was recorded against.
    pub fingerprint: u64,
    pub history: Value,
}

/// A snapshot of the UI state worth restoring.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Session {
    /// Open files, in tab order.
    pub files: Vec<PathBuf>,
    /// Index of the active tab within `files`.
    pub active: usize,
    /// Cursor `(row, col)` per file, in the same order as `files`.
    pub cursors: Vec<(usize, usize)>,
    /// Every workspace folder, primary first.
    pub roots: Vec<PathBuf>,
    /// Expanded directory paths.
    pub expanded: Vec<PathBuf>,
    /// Whether dotfiles and ignored directories are shown.
    pub show_hidden: bool,
    /// Whether the navigator column is visible.
    pub tree_visible: bool,
    /// Navigator width in cells.
    pub nav_width: u16,
    /// Outline section height in rows.
    pub outline_height: u16,
    /// Whether the persistent document outline is shown.
    pub outline_visible: bool,
    /// Whether the bottom panel was open.
    pub panel_open: bool,
    /// Bottom panel height in rows.
    pub panel_height: u16,
    /// Active bottom-panel tab, as an index into `PanelTab::ALL`.
    pub panel_tab: usize,
    /// Undo histories for clean files.
    pub histories: Vec<PersistedHistory>,
    /// Whether the editor was split.
    pub split: bool,
    /// Document index in the left pane.
    pub pane_left: usize,
    /// Document index in the right pane, when split.
    pub pane_right: Option<usize>,
    /// Whether the right pane had keyboard focus.
    pub focus_secondary: bool,
    /// Closed tabs, newest last, with their last cursor positions.
    pub closed_tabs: Vec<(PathBuf, (usize, usize))>,
    /// Debug launch overrides for this project.
    pub launch_program: String,
    pub launch_arguments: String,
    pub launch_cwd: String,
    pub launch_environment: String,
}

impl Session {
    pub fn is_empty(&self) -> bool {
        self.files.is_empty() && self.expanded.is_empty()
    }

    /// Write the session to `path`, creating parent directories.
    pub fn save_to(&self, path: &Path) -> std::io::Result<()> {
        let value = json!({
            "files": self.files.iter().map(|p| p.to_string_lossy()).collect::<Vec<_>>(),
            "active": self.active,
            "cursors": self.cursors.iter().map(|(row, col)| json!([row, col])).collect::<Vec<_>>(),
            "roots": self.roots.iter().map(|root| json!(root.to_string_lossy())).collect::<Vec<_>>(),
            "expanded": self.expanded.iter().map(|p| p.to_string_lossy()).collect::<Vec<_>>(),
            "show_hidden": self.show_hidden,
            "tree_visible": self.tree_visible,
            "nav_width": self.nav_width,
            "outline_height": self.outline_height,
            "outline_visible": self.outline_visible,
            "panel_open": self.panel_open,
            "panel_height": self.panel_height,
            "panel_tab": self.panel_tab,
            "histories": self.histories.iter().map(|entry| json!({
                "path": entry.path.to_string_lossy(),
                "fingerprint": entry.fingerprint,
                "history": entry.history,
            })).collect::<Vec<_>>(),
            "split": self.split,
            "pane_left": self.pane_left,
            "pane_right": self.pane_right,
            "focus_secondary": self.focus_secondary,
            "closed_tabs": self.closed_tabs.iter().map(|(path, cursor)| json!({
                "path": path.to_string_lossy(),
                "cursor": [cursor.0, cursor.1],
            })).collect::<Vec<_>>(),
            "launch_program": self.launch_program,
            "launch_arguments": self.launch_arguments,
            "launch_cwd": self.launch_cwd,
            "launch_environment": self.launch_environment,
        });
        let text = serde_json::to_string_pretty(&value).map_err(std::io::Error::other)?;
        crate::filesystem::write_atomic(path, &text)
    }

    /// Read a session, returning `None` when it is missing or malformed.
    pub fn load_from(path: &Path) -> Option<Session> {
        let text = std::fs::read_to_string(path).ok()?;
        let value: Value = serde_json::from_str(&text).ok()?;
        Some(Session::from_value(&value))
    }

    fn from_value(value: &Value) -> Session {
        let files = string_list(value.get("files"));
        // Align cursors with files: a malformed entry must not shift every
        // later cursor onto the wrong file.
        let raw: Vec<Option<(usize, usize)>> = value
            .get("cursors")
            .and_then(Value::as_array)
            .map(|items| items.iter().map(cursor_pair).collect())
            .unwrap_or_default();
        let cursors = (0..files.len())
            .map(|index| raw.get(index).copied().flatten().unwrap_or((0, 0)))
            .collect();
        let active = value.get("active").and_then(Value::as_u64).unwrap_or(0) as usize;
        let histories = value
            .get("histories")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| {
                        let path = item.get("path")?.as_str()?;
                        let fingerprint = item.get("fingerprint")?.as_u64()?;
                        let history = item.get("history")?.clone();
                        Some(PersistedHistory {
                            path: PathBuf::from(path),
                            fingerprint,
                            history,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        let closed_tabs = value
            .get("closed_tabs")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| {
                        let path = item.get("path")?.as_str()?;
                        let cursor = item.get("cursor").and_then(cursor_pair)?;
                        Some((PathBuf::from(path), cursor))
                    })
                    .collect()
            })
            .unwrap_or_default();
        Session {
            files,
            active,
            cursors,
            roots: string_list(value.get("roots")),
            expanded: string_list(value.get("expanded")),
            show_hidden: value
                .get("show_hidden")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            tree_visible: value
                .get("tree_visible")
                .and_then(Value::as_bool)
                .unwrap_or(true),
            nav_width: value
                .get("nav_width")
                .and_then(Value::as_u64)
                .map(|width| width.clamp(16, 48) as u16)
                .unwrap_or(28),
            outline_height: value
                .get("outline_height")
                .and_then(Value::as_u64)
                .map(|height| height.clamp(3, 30) as u16)
                .unwrap_or(8),
            outline_visible: value
                .get("outline_visible")
                .and_then(Value::as_bool)
                .unwrap_or(true),
            panel_open: value
                .get("panel_open")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            panel_height: value
                .get("panel_height")
                .and_then(Value::as_u64)
                .map(|height| height.clamp(3, 40) as u16)
                .unwrap_or(8),
            panel_tab: value.get("panel_tab").and_then(Value::as_u64).unwrap_or(0) as usize,
            histories,
            split: value.get("split").and_then(Value::as_bool).unwrap_or(false),
            pane_left: value.get("pane_left").and_then(Value::as_u64).unwrap_or(0) as usize,
            pane_right: value
                .get("pane_right")
                .and_then(Value::as_u64)
                .map(|index| index as usize),
            focus_secondary: value
                .get("focus_secondary")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            closed_tabs,
            launch_program: value
                .get("launch_program")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
            launch_arguments: value
                .get("launch_arguments")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
            launch_cwd: value
                .get("launch_cwd")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
            launch_environment: value
                .get("launch_environment")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
        }
    }
}

fn string_list(value: Option<&Value>) -> Vec<PathBuf> {
    value
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str())
                .map(PathBuf::from)
                .collect()
        })
        .unwrap_or_default()
}

fn cursor_pair(item: &Value) -> Option<(usize, usize)> {
    let pair = item.as_array()?;
    Some((
        pair.first()?.as_u64()? as usize,
        pair.get(1)?.as_u64()? as usize,
    ))
}

/// FNV-1a of text, used to refuse restoring undo history recorded against a
/// different file contents.
pub fn fingerprint(text: &str) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for byte in text.as_bytes() {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// The state file for a project root, if a state directory is available.
pub fn session_path(root: &Path) -> Option<PathBuf> {
    let base = crate::recent::state_dir()?;
    let key = fnv1a(root.to_string_lossy().as_bytes());
    Some(base.join(format!("session-{key:016x}.json")))
}

/// FNV-1a, for a short, stable file name from a project path.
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

    fn scratch(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("kemori-session-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn round_trips_through_disk() {
        let dir = scratch("roundtrip");
        let path = dir.join("session.json");
        let session = Session {
            files: vec![PathBuf::from("/tmp/a.rs"), PathBuf::from("/tmp/b.rs")],
            active: 1,
            cursors: vec![(3, 4), (0, 0)],
            roots: vec![PathBuf::from("/tmp/a"), PathBuf::from("/tmp/b")],
            expanded: vec![PathBuf::from("/tmp/src")],
            show_hidden: true,
            tree_visible: true,
            nav_width: 30,
            outline_height: 9,
            outline_visible: true,
            panel_open: true,
            panel_height: 8,
            panel_tab: 2,
            histories: vec![PersistedHistory {
                path: PathBuf::from("/tmp/a.rs"),
                fingerprint: fingerprint("fn main() {}\n"),
                history: json!({ "undo": [], "redo": [], "next_id": 1 }),
            }],
            split: true,
            pane_left: 0,
            pane_right: Some(1),
            focus_secondary: true,
            closed_tabs: vec![(PathBuf::from("/tmp/closed.rs"), (2, 3))],
            launch_program: "bin/app".to_string(),
            launch_arguments: "--flag".to_string(),
            launch_cwd: "sub".to_string(),
            launch_environment: "A=1".to_string(),
        };
        session.save_to(&path).unwrap();
        assert_eq!(Session::load_from(&path), Some(session));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_file_is_none() {
        assert_eq!(
            Session::load_from(Path::new("/nonexistent/kemori/session.json")),
            None
        );
    }

    #[test]
    fn malformed_cursors_stay_aligned_with_files() {
        let value = serde_json::json!({
            "files": ["/tmp/a.rs", "/tmp/b.rs", "/tmp/c.rs"],
            "cursors": [[3, 4], "nonsense", [7, 8]]
        });
        let session = Session::from_value(&value);
        assert_eq!(session.cursors, vec![(3, 4), (0, 0), (7, 8)]);
    }

    #[test]
    fn session_path_is_stable_per_root() {
        let (Some(a), Some(b)) = (
            session_path(Path::new("/tmp/project-a")),
            session_path(Path::new("/tmp/project-b")),
        ) else {
            return; // No HOME/XDG in this environment.
        };
        assert_ne!(a, b);
        assert_eq!(Some(&a), session_path(Path::new("/tmp/project-a")).as_ref());
    }
}

#[cfg(test)]
mod outline_tests {
    use super::*;

    #[test]
    fn old_sessions_show_the_outline_by_default() {
        let value = serde_json::json!({ "files": ["/tmp/a.rs"] });
        assert!(Session::from_value(&value).outline_visible);
    }
}
