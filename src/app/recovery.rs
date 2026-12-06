//! Crash recovery and optional idle autosave for dirty buffers.

use super::*;
use crate::editor::buffer::Buffer;
use crate::recovery::{Recovery, RecoverySnapshot};
use std::collections::HashMap;

/// Crash-recovery snapshots and autosave debounce state.
pub(super) struct RecoveryState {
    pub(super) available: Option<Recovery>,
    pub(super) last_recovery: Instant,
    pub(super) last_edit: Instant,
    pub(super) versions: HashMap<PathBuf, u64>,
}

impl Default for RecoveryState {
    fn default() -> Self {
        Self {
            available: None,
            last_recovery: Instant::now(),
            last_edit: Instant::now(),
            versions: HashMap::new(),
        }
    }
}

const RECOVERY_INTERVAL: Duration = Duration::from_secs(2);
const AUTOSAVE_IDLE: Duration = Duration::from_millis(1200);
const MAX_SNAPSHOT_CHARS: usize = 2 * 1024 * 1024;
const MAX_TOTAL_CHARS: usize = 8 * 1024 * 1024;

impl App {
    /// Reload crash recovery for the current workspace.
    pub(super) fn reload_recovery(&mut self) {
        self.recovery.available =
            Recovery::load(self.workspace.root()).filter(|recovery| !recovery.is_empty());
        self.recovery.versions.clear();
        self.recovery.last_recovery = Instant::now();
        self.recovery.last_edit = Instant::now();
    }

    /// Periodic recovery snapshots and optional idle autosave.
    pub(super) fn tick_persistence(&mut self) -> bool {
        let now = Instant::now();
        let mut dirty = false;
        for doc in &self.editor.documents {
            if !doc.is_dirty() {
                continue;
            }
            dirty = true;
            if let Some(path) = &doc.buffer.path {
                let version = doc.buffer.version;
                if self.recovery.versions.insert(path.clone(), version) != Some(version) {
                    self.recovery.last_edit = now;
                }
            }
        }
        if !dirty {
            self.recovery.versions.clear();
            if self.recovery.available.is_none() {
                Recovery::remove(self.workspace.root());
            }
            return false;
        }

        let mut changed = false;
        if now.duration_since(self.recovery.last_recovery) >= RECOVERY_INTERVAL {
            self.write_recovery();
            self.recovery.last_recovery = now;
            changed = true;
        }
        if self.settings.autosave && now.duration_since(self.recovery.last_edit) >= AUTOSAVE_IDLE {
            changed |= self.autosave_dirty();
            self.recovery.last_edit = now;
        }
        changed
    }

    /// Write a recovery snapshot for every dirty buffer, within size bounds.
    ///
    /// Nothing is written to the user's files here. When there is no dirty
    /// buffer, an existing unrecovered crash file is left alone.
    pub(super) fn write_recovery(&self) {
        let Some(path) = crate::recovery::recovery_path(self.workspace.root()) else {
            return;
        };
        let mut recovery = Recovery::new(self.workspace.root());
        let mut total = 0usize;
        for doc in &self.editor.documents {
            if !doc.is_dirty() {
                continue;
            }
            let Some(document_path) = doc.buffer.path.clone() else {
                continue;
            };
            if doc.buffer.len_chars() > MAX_SNAPSHOT_CHARS || total >= MAX_TOTAL_CHARS {
                continue;
            }
            let text = doc.buffer.text();
            if text.len() > MAX_SNAPSHOT_CHARS || total + text.len() > MAX_TOTAL_CHARS {
                continue;
            }
            total += text.len();
            recovery.snapshots.push(RecoverySnapshot {
                path: document_path,
                text,
                cursor: (doc.cursor.row, doc.cursor.col),
            });
        }
        if recovery.snapshots.is_empty() {
            if self.recovery.available.is_none() {
                let _ = std::fs::remove_file(path);
            }
            return;
        }
        let _ = recovery.save_to(&path);
    }

    /// Restore snapshots from a previous crash as dirty buffers.
    pub(super) fn recover_unsaved(&mut self) {
        let Some(recovery) = self.recovery.available.take() else {
            self.set_status("No unsaved recovery data for this project");
            return;
        };
        let mut first = None;
        let mut restored = 0usize;
        for snapshot in recovery.snapshots {
            let cursor = Position::new(snapshot.cursor.0, snapshot.cursor.1);
            let index = if snapshot.path.is_file() {
                self.editor.open_path(&snapshot.path).ok()
            } else {
                None
            };
            let index = match index {
                Some(index) => index,
                None => {
                    let mut buffer = Buffer::from_text(&snapshot.text, Some(snapshot.path.clone()));
                    buffer.language = self
                        .language
                        .language_for_path(&snapshot.path)
                        .unwrap_or(LanguageId::Unknown);
                    let doc = Document::new(buffer);
                    let index = self.editor.push(doc);
                    self.editor.documents[index].restore_recovery(&snapshot.text, cursor);
                    if first.is_none() {
                        first = Some(index);
                    }
                    restored += 1;
                    continue;
                }
            };
            if let Some(doc) = self.editor.documents.get_mut(index) {
                doc.restore_recovery(&snapshot.text, cursor);
            }
            if first.is_none() {
                first = Some(index);
            }
            restored += 1;
        }
        if let Some(index) = first {
            self.editor.set_active(index);
            self.set_active_pane_index(index);
            self.sync_active_pane();
        }
        if restored > 0 {
            self.engaged = true;
            self.focus = Focus::Editor;
            self.request_detection_for_active();
            if let Some(path) = self
                .editor
                .active_document()
                .and_then(|doc| doc.buffer.path.clone())
            {
                self.workspace.tree.select_path(&path);
            }
            self.set_status(format!(
                "Recovered {} — save when ready",
                plural(restored, "unsaved buffer", "unsaved buffers")
            ));
        } else {
            self.set_status("No unsaved recovery data for this project");
        }
    }

    fn autosave_dirty(&mut self) -> bool {
        let mut saved = Vec::new();
        let mut error = None;
        for doc in &mut self.editor.documents {
            if !doc.is_dirty() || doc.buffer.path.is_none() || doc.buffer.is_read_only() {
                continue;
            }
            match doc.save() {
                Ok(true) => {
                    if let Some(path) = doc.buffer.path.clone() {
                        saved.push((path, doc.buffer.language, doc.buffer.text()));
                    }
                }
                Ok(false) => {}
                Err(err) => {
                    error = Some(err);
                    break;
                }
            }
        }
        if let Some(err) = error {
            self.set_error(format!("Autosave failed: {err}"));
            return true;
        }
        for (path, language, text) in &saved {
            self.notify_lsp_save(path, *language, text);
            self.notify_lsp_watched(&[(
                path.clone(),
                crate::language::lsp::WatchedFileChange::Changed,
            )]);
        }
        if !saved.is_empty() {
            self.request_git_refresh();
            self.quit_armed = false;
            self.set_status(format!(
                "Autosaved {}",
                plural(saved.len(), "file", "files")
            ));
        }
        !saved.is_empty()
    }
}
