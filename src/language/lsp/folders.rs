//! Workspace-folder advertisement and live folder updates.

use super::*;

impl Server {
    /// Replace the advertised workspace folders after the handshake.
    ///
    /// Servers that are still starting pick the list up when `initialize`
    /// completes; running servers receive `workspace/didChangeWorkspaceFolders`.
    pub fn set_workspace_folders(&mut self, folders: &[PathBuf]) {
        let updated = normalize_folders(&self.root, folders);
        if updated == self.folders {
            return;
        }
        // A server that is still handshaking already sent its initialize
        // payload. The app re-syncs on the Ready event, so ignore changes here
        // rather than advertising a list the server never received.
        if !self.ready {
            return;
        }
        let old = std::mem::replace(&mut self.folders, updated);
        let added: Vec<Value> = self
            .folders
            .iter()
            .filter(|folder| !old.contains(folder))
            .map(|folder| json!({ "uri": path_to_uri(folder), "name": folder_name(folder) }))
            .collect();
        let removed: Vec<Value> = old
            .iter()
            .filter(|folder| !self.folders.contains(folder))
            .map(|folder| json!({ "uri": path_to_uri(folder), "name": folder_name(folder) }))
            .collect();
        let _ = self.notify(
            "workspace/didChangeWorkspaceFolders",
            json!({ "event": { "added": added, "removed": removed } }),
        );
    }

    /// The folders the server currently knows about.
    pub fn workspace_folders(&self) -> &[PathBuf] {
        &self.folders
    }
}

pub(super) fn normalize_folders(root: &Path, folders: &[PathBuf]) -> Vec<PathBuf> {
    let mut normalized = Vec::new();
    for folder in std::iter::once(root.to_path_buf()).chain(folders.iter().cloned()) {
        if folder.is_dir() && !normalized.contains(&folder) {
            normalized.push(folder);
        }
    }
    normalized
}

fn folder_name(folder: &Path) -> String {
    folder
        .file_name()
        .and_then(|name| name.to_str())
        .map(str::to_string)
        .unwrap_or_else(|| folder.display().to_string())
}

pub(super) fn folder_values(folders: &[PathBuf]) -> Value {
    Value::Array(
        folders
            .iter()
            .enumerate()
            .map(|(index, folder)| {
                let name = if index == 0 {
                    "workspace".to_string()
                } else {
                    folder_name(folder)
                };
                json!({ "uri": path_to_uri(folder), "name": name })
            })
            .collect(),
    )
}
