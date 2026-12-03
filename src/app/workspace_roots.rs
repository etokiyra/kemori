//! Additional workspace folders on top of the primary project root.

use super::*;

impl App {
    /// Add a folder to the workspace after validating it.
    pub(super) fn add_workspace_root(&mut self, root: PathBuf) {
        match self.workspace.add_extra_root(&root) {
            Ok(()) => {
                let roots = self.workspace.roots();
                self.engaged = true;
                self.workspace_roots_changed(true);
                self.set_status(format!(
                    "Added {} · {} workspace folder(s)",
                    root.display(),
                    roots.len()
                ));
            }
            Err(message) => self.set_error(message),
        }
    }

    /// Apply roots restored from a session. The primary root cannot change.
    pub(super) fn apply_workspace_roots(&mut self, roots: &[PathBuf]) {
        let primary = self.workspace.root().to_path_buf();
        let extra = roots
            .iter()
            .filter(|root| root.as_path() != primary)
            .cloned()
            .collect();
        self.workspace.set_extra_roots(extra);
        self.workspace_roots_changed(false);
    }

    /// Remove an additional folder; the primary project stays open.
    pub(super) fn remove_workspace_root(&mut self, root: &Path) {
        if self.workspace.remove_extra_root(root) {
            self.engaged = true;
            self.workspace_roots_changed(true);
            self.set_status(format!("Removed {} from the workspace", root.display()));
        } else {
            self.set_status("That folder is not part of the workspace");
        }
    }

    /// Open a picker listing removable workspace folders.
    pub(super) fn open_workspace_folder_picker(&mut self) {
        let items: Vec<PickerItem> = self
            .workspace
            .extra_roots()
            .iter()
            .map(|root| {
                PickerItem::new(
                    root.display().to_string(),
                    "workspace folder  ·  Enter removes",
                    PickerAction::RemoveWorkspaceRoot(root.clone()),
                )
            })
            .collect();
        if items.is_empty() {
            self.set_status("The workspace has one folder; use Add Folder to Workspace…");
            return;
        }
        let mut picker = Picker::new("Workspace Folders", "Remove folder…  ·  Enter", items);
        picker.refilter();
        self.overlay = Overlay::Picker(picker);
    }

    /// Keep servers and derived scans in step after the folder list changes.
    fn workspace_roots_changed(&mut self, rescan: bool) {
        let roots = self.workspace.roots();
        for job in self.lsp.values_mut() {
            if let Some(server) = job.server.as_mut() {
                server.set_workspace_folders(&roots);
            }
        }
        self.panel.problems_scanned = false;
        self.panel.workspace_problems.clear();
        self.panel.lsp_workspace_problems.clear();
        if rescan && self.panel.open && self.panel.tab == crate::app::panel::PanelTab::Problems {
            self.refresh_project_problems();
        }
    }
}
