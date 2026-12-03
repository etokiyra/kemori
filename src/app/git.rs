//! Extracted from `app/mod.rs`: see `docs/DECISIONS.md`.

use super::*;

impl App {
    /// Display the unified diff for `path`.
    ///
    /// When `staged` is `None`, the working-tree diff is preferred and the
    /// staged diff is shown if the working tree is clean.
    pub(super) fn apply_diff_hunk(&mut self, reverse: bool) {
        let (root, path, staged, patch) = match &self.overlay {
            Overlay::Diff(diff) => {
                let root = match diff.root.clone() {
                    Some(root) => root,
                    None => {
                        self.set_error("This diff cannot be applied");
                        return;
                    }
                };
                let path = match diff.path.clone() {
                    Some(path) => path,
                    None => {
                        self.set_error("This diff has no target file");
                        return;
                    }
                };
                let patch = match diff.current_hunk_patch() {
                    Some(patch) => patch,
                    None => {
                        self.set_error("No hunk to apply");
                        return;
                    }
                };
                (root, path, diff.staged, patch)
            }
            _ => return,
        };

        self.background
            .git_apply_patch(root, path, staged, patch, reverse, Some(staged));
        self.set_status(if reverse {
            "Reverting hunk…".to_string()
        } else {
            "Applying hunk…".to_string()
        });
    }

    /// Stage the selected hunk from the working-tree diff.
    pub(super) fn stage_diff_hunk(&mut self) {
        let (root, path, staged, patch) = match &self.overlay {
            Overlay::Diff(diff) => {
                let (Some(root), Some(path), Some(patch)) = (
                    diff.root.clone(),
                    diff.path.clone(),
                    diff.current_hunk_patch(),
                ) else {
                    self.set_error("This hunk cannot be staged");
                    return;
                };
                (root, path, diff.staged, patch)
            }
            _ => return,
        };
        if staged {
            self.set_status("This hunk is already staged");
            return;
        }
        self.background
            .git_apply_patch(root, path, true, patch, false, None);
        self.set_status("Staging hunk…");
    }

    /// Unstage the selected hunk from the staged diff.
    pub(super) fn unstage_diff_hunk(&mut self) {
        let (root, path, staged, patch) = match &self.overlay {
            Overlay::Diff(diff) => {
                let (Some(root), Some(path), Some(patch)) = (
                    diff.root.clone(),
                    diff.path.clone(),
                    diff.current_hunk_patch(),
                ) else {
                    self.set_error("This hunk cannot be unstaged");
                    return;
                };
                (root, path, diff.staged, patch)
            }
            _ => return,
        };
        if !staged {
            self.set_status("Open the staged diff to unstage a hunk");
            return;
        }
        self.background
            .git_apply_patch(root, path, true, patch, true, None);
        self.set_status("Unstaging hunk…");
    }

    pub(super) fn git_push(&mut self) {
        self.start_git_operation("Push");
    }

    pub(super) fn git_pull(&mut self) {
        self.start_git_operation("Pull");
    }

    pub(super) fn git_fetch(&mut self) {
        self.start_git_operation("Fetch");
    }

    /// Start a push/pull/fetch on the worker, refusing a second concurrent one.
    fn start_git_operation(&mut self, label: &'static str) {
        if let Some(running) = self.pending_git_op {
            self.set_status(format!("{running} is already running"));
            return;
        }
        self.pending_git_op = Some(label);
        let root = self.workspace.root().to_path_buf();
        match label {
            "Push" => self.background.git_push(root),
            "Pull" => self.background.git_pull(root),
            _ => self.background.git_fetch(root),
        }
        self.set_status(format!("{label}ing…"));
    }

    pub(super) fn github_create_repo(&mut self) {
        if let Some(running) = self.pending_git_op {
            self.set_status(format!("{running} is already running"));
            return;
        }
        self.pending_git_op = Some("GitHub");
        let root = self.workspace.root().to_path_buf();
        let name = root
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("kemori-project")
            .to_string();
        self.background.github_create(root, name);
        self.set_status("Creating GitHub repository…");
    }

    pub(super) fn show_diff(&mut self, path: PathBuf, staged: Option<bool>) {
        let root = self.workspace.root().to_path_buf();
        let name = path
            .strip_prefix(&root)
            .unwrap_or(&path)
            .display()
            .to_string();
        self.pending_git_diff = Some((path.clone(), staged));
        self.background.git_diff(root, path, staged);
        self.set_status(format!("Loading diff for {name}…"));
    }

    /// Show a diff that finished on the worker.
    pub(super) fn apply_git_diff(
        &mut self,
        root: PathBuf,
        path: PathBuf,
        staged: bool,
        result: Result<String, String>,
    ) {
        if self.workspace.root() != root.as_path() {
            return;
        }
        let text = match result {
            Ok(text) => text,
            Err(message) => {
                self.set_error(message);
                return;
            }
        };
        if text.is_empty() {
            self.set_status(format!("No changes to show for {}", path.display()));
            return;
        }
        let name = path
            .strip_prefix(&root)
            .unwrap_or(&path)
            .display()
            .to_string();
        let where_ = if staged { "staged" } else { "working tree" };
        let title = format!("{where_} · {name}");
        self.overlay =
            Overlay::Diff(DiffState::from_unified(title, &text).with_context(root, path, staged));
    }

    /// Build and show the changed-files picker from the current snapshot.
    pub(super) fn show_changed_files(&mut self) {
        let items = self.changed_files_items();
        let mut picker = Picker::new("Changed Files", "Filter files…  ·  Space stages", items);
        picker.refilter();
        self.overlay = Overlay::Picker(picker);
    }

    /// List the files changed in the working tree.
    pub(super) fn open_changed_files(&mut self) {
        if !self.workspace.git.available {
            self.set_status("Not a git repository");
            return;
        }
        if self.workspace.git.files.is_empty() {
            self.set_status("Working tree clean");
            return;
        }
        self.show_changed_files();
    }

    /// Rows for the changed-files picker, sorted by path.
    pub(super) fn changed_files_items(&self) -> Vec<PickerItem> {
        let root = self.workspace.root().to_path_buf();
        let mut entries: Vec<(PathBuf, GitFileStatus)> = self
            .workspace
            .git
            .files
            .iter()
            .map(|(path, status)| (path.clone(), *status))
            .collect();
        entries.sort_by(|a, b| a.0.cmp(&b.0));
        entries
            .into_iter()
            .map(|(path, status)| {
                let relative = path
                    .strip_prefix(&root)
                    .unwrap_or(&path)
                    .display()
                    .to_string();
                let stage = if self.workspace.git.is_staged(&path) {
                    "staged"
                } else {
                    "unstaged"
                };
                PickerItem::new(
                    relative,
                    format!("{} {} · {stage}", status.indicator(), status.label()),
                    PickerAction::OpenPath(path),
                )
            })
            .collect()
    }

    /// Stage or unstage the selected file (tree selection or active document).
    pub(super) fn toggle_stage_target(&mut self) {
        if !self.workspace.git.available {
            self.set_status("Not a git repository");
            return;
        }
        let Some(path) = self.file_op_target() else {
            self.set_status("Select a file to stage");
            return;
        };
        let staged = !self.workspace.git.is_staged(&path);
        self.dispatch_stage(path, staged, true);
    }

    /// Send a stage/unstage request and show a short status hint.
    pub(super) fn dispatch_stage(&mut self, path: PathBuf, staged: bool, refresh_picker: bool) {
        let root = self
            .workspace
            .git
            .repo_root
            .clone()
            .unwrap_or_else(|| self.workspace.root().to_path_buf());
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("file")
            .to_string();
        self.pending_stage_refresh = refresh_picker;
        self.background.stage_path(root, path, staged);
        let action = if staged { "Staging" } else { "Unstaging" };
        self.set_status(format!("{action} {name}…"));
    }

    /// Show the diff for the active file: working tree first, then staged.
    pub(super) fn diff_active_file(&mut self) {
        if !self.workspace.git.available {
            self.set_status("Not a git repository");
            return;
        }
        let Some(path) = self
            .editor
            .active_document()
            .and_then(|doc| doc.buffer.path.clone())
        else {
            self.set_status("No file to diff");
            return;
        };
        self.show_diff(path, None);
    }

    /// Prompt for a commit message, then stage everything and commit.
    pub(super) fn commit_changes(&mut self) {
        if !self.workspace.git.available {
            self.set_status("Not a git repository");
            return;
        }
        if self.workspace.git.files.is_empty() {
            self.set_status("Nothing to commit");
            return;
        }
        self.open_prompt(
            PromptKind::CommitMessage,
            "Commit message",
            "describe the change",
        );
    }
}

impl App {
    /// Load local branches and open the branch picker.
    pub(super) fn open_branch_picker(&mut self) {
        if !self.workspace.git.available {
            self.set_status("Not a git repository");
            return;
        }
        let root = self.workspace.root().to_path_buf();
        self.background.git_branches(root);
        self.set_status("Loading branches…");
    }

    /// Build the branch picker from a completed background request.
    pub(super) fn show_branch_picker(&mut self, mut branches: Vec<String>) {
        let current = self.workspace.git.branch.clone();
        branches.sort();
        branches.dedup();
        let mut items = vec![PickerItem::new(
            "Create new branch…",
            "Create a branch and switch to it",
            PickerAction::Command(crate::commands::ids::GIT_BRANCH_CREATE),
        )];
        for branch in branches {
            let is_current = current.as_deref() == Some(branch.as_str());
            let item = if is_current {
                PickerItem::new(
                    branch.clone(),
                    "current branch",
                    PickerAction::Info(format!("Already on {branch}")),
                )
            } else {
                PickerItem::new(
                    branch.clone(),
                    "switch branch",
                    PickerAction::SwitchBranch(branch.clone()),
                )
            };
            items.push(item);
        }
        let mut picker = Picker::new(
            "Branches",
            "Filter branches…  ·  Enter switches  ·  d deletes",
            items,
        );
        picker.refilter();
        self.overlay = Overlay::Picker(picker);
    }

    /// Prompt for a new branch name.
    pub(super) fn open_branch_create_prompt(&mut self) {
        if !self.workspace.git.available {
            self.set_status("Not a git repository");
            return;
        }
        self.open_prompt(PromptKind::NewBranch, "Create branch", "feature/my-change");
    }

    /// Create and switch to a new branch on the worker.
    pub(super) fn create_branch(&mut self, name: String) {
        if let Some(running) = self.pending_git_op {
            self.set_status(format!("{running} is already running"));
            return;
        }
        self.pending_git_op = Some("Create branch");
        let root = self.workspace.root().to_path_buf();
        self.background.git_create_branch(root, name.clone());
        self.set_status(format!("Creating branch {name}…"));
    }

    /// Switch to an existing branch on the worker.
    pub(super) fn checkout_branch(&mut self, branch: String) {
        if let Some(running) = self.pending_git_op {
            self.set_status(format!("{running} is already running"));
            return;
        }
        self.pending_git_op = Some("Switch branch");
        let root = self.workspace.root().to_path_buf();
        self.background.git_checkout(root, branch.clone());
        self.set_status(format!("Switching to {branch}…"));
    }

    /// Delete a local branch on the worker.
    pub(super) fn delete_branch(&mut self, branch: String) {
        if self.workspace.git.branch.as_deref() == Some(branch.as_str()) {
            self.set_error("Cannot delete the current branch");
            return;
        }
        if let Some(running) = self.pending_git_op {
            self.set_status(format!("{running} is already running"));
            return;
        }
        self.pending_git_op = Some("Delete branch");
        let root = self.workspace.root().to_path_buf();
        self.background.git_delete_branch(root, branch.clone());
        self.set_status(format!("Deleting branch {branch}…"));
    }
}

impl App {
    /// Load recent commits and open the history picker.
    pub(super) fn open_git_log(&mut self) {
        if !self.workspace.git.available {
            self.set_status("Not a git repository");
            return;
        }
        let root = self.workspace.root().to_path_buf();
        self.background.git_log(root, 80);
        self.set_status("Loading git history…");
    }

    /// Build the history picker from a completed background request.
    pub(super) fn show_git_log_picker(&mut self, commits: Vec<crate::git::GitCommit>) {
        if commits.is_empty() {
            self.set_status("No commits yet");
            return;
        }
        let items = commits
            .into_iter()
            .map(|commit| {
                PickerItem::new(
                    commit.subject,
                    format!("{} · {} · {}", commit.short, commit.author, commit.date),
                    PickerAction::ShowCommit(commit.hash),
                )
            })
            .collect();
        let mut picker = Picker::new(
            "Git History",
            "Filter commits…  ·  Enter shows details",
            items,
        );
        picker.refilter();
        self.overlay = Overlay::Picker(picker);
    }

    /// Ask for one commit's details and open the read-only view when it lands.
    pub(super) fn show_commit(&mut self, hash: String) {
        if !self.workspace.git.available {
            self.set_status("Not a git repository");
            return;
        }
        let root = self.workspace.root().to_path_buf();
        self.background.git_show_commit(root, hash);
        self.set_status("Loading commit…");
    }

    /// Open a commit's details and patch in a scrollable read-only overlay.
    pub(super) fn show_commit_view(&mut self, hash: &str, text: &str) {
        let short = &hash[..hash.len().min(8)];
        self.overlay = Overlay::Commit(crate::app::overlay::CommitView::new(
            format!("Commit {short}"),
            text,
        ));
    }
}

impl App {
    /// Annotate the active file with git blame on the worker.
    pub(super) fn blame_active_file(&mut self) {
        if !self.workspace.git.available {
            self.set_status("Not a git repository");
            return;
        }
        let Some(path) = self
            .editor
            .active_document()
            .and_then(|doc| doc.buffer.path.clone())
        else {
            self.set_status("No file to blame");
            return;
        };
        let root = self.workspace.root().to_path_buf();
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("file")
            .to_string();
        self.background.git_blame(root, path);
        self.set_status(format!("Loading blame for {name}…"));
    }

    /// Format completed blame annotations into the read-only overlay.
    pub(super) fn show_blame_view(&mut self, path: &Path, lines: Vec<crate::git::GitBlameLine>) {
        if lines.is_empty() {
            self.set_status("No blame annotations");
            return;
        }
        let relative = path
            .strip_prefix(self.workspace.root())
            .unwrap_or(path)
            .display()
            .to_string();
        let lines = lines
            .into_iter()
            .map(|line| {
                format!(
                    "{:>7}  {}  {}  {}  │ {}",
                    line.line, line.short, line.author, line.date, line.text
                )
            })
            .collect();
        self.overlay = Overlay::Blame(crate::app::overlay::BlameView::new(
            format!("Blame · {relative}"),
            lines,
        ));
    }
}

impl App {
    /// Prompt for a stash message.
    pub(super) fn open_stash_prompt(&mut self) {
        if !self.workspace.git.available {
            self.set_status("Not a git repository");
            return;
        }
        self.open_prompt(
            PromptKind::StashMessage,
            "Stash message",
            "work in progress",
        );
    }

    /// Load saved stashes and open the stash picker.
    pub(super) fn open_stash_picker(&mut self) {
        if !self.workspace.git.available {
            self.set_status("Not a git repository");
            return;
        }
        let root = self.workspace.root().to_path_buf();
        self.background.git_stashes(root);
        self.set_status("Loading stashes…");
    }

    /// Build the stash picker from a completed background request.
    pub(super) fn show_stash_picker(&mut self, stashes: Vec<crate::git::GitStash>) {
        if stashes.is_empty() {
            self.set_status("No stashes");
            return;
        }
        let items = stashes
            .into_iter()
            .map(|stash| {
                PickerItem::new(
                    stash.message,
                    format!("{} · {}", stash.selector, stash.date),
                    PickerAction::StashPop(stash.index),
                )
            })
            .collect();
        let mut picker = Picker::new(
            "Stashes",
            "Filter stashes…  ·  Enter pops  ·  a applies  ·  d drops",
            items,
        );
        picker.refilter();
        self.overlay = Overlay::Picker(picker);
    }

    /// Save working-tree changes to a stash on the worker.
    pub(super) fn stash_changes(&mut self, message: String) {
        if let Some(running) = self.pending_git_op {
            self.set_status(format!("{running} is already running"));
            return;
        }
        self.pending_git_op = Some("Stash");
        let root = self.workspace.root().to_path_buf();
        self.background.git_stash_push(root, message);
        self.set_status("Stashing changes…");
    }

    /// Pop a stash on the worker.
    pub(super) fn stash_pop(&mut self, index: usize) {
        if let Some(running) = self.pending_git_op {
            self.set_status(format!("{running} is already running"));
            return;
        }
        self.pending_git_op = Some("Pop stash");
        let root = self.workspace.root().to_path_buf();
        self.background.git_stash_pop(root, index);
        self.set_status("Popping stash…");
    }

    /// Apply a stash without dropping it.
    pub(super) fn stash_apply(&mut self, index: usize) {
        if let Some(running) = self.pending_git_op {
            self.set_status(format!("{running} is already running"));
            return;
        }
        self.pending_git_op = Some("Apply stash");
        let root = self.workspace.root().to_path_buf();
        self.background.git_stash_apply(root, index);
        self.set_status("Applying stash…");
    }

    /// Drop a stash without applying it.
    pub(super) fn stash_drop(&mut self, index: usize) {
        if let Some(running) = self.pending_git_op {
            self.set_status(format!("{running} is already running"));
            return;
        }
        self.pending_git_op = Some("Drop stash");
        let root = self.workspace.root().to_path_buf();
        self.background.git_stash_drop(root, index);
        self.set_status("Dropping stash…");
    }
}

impl App {
    /// Prompt for a replacement message for the tip commit.
    pub(super) fn open_amend_prompt(&mut self) {
        if !self.workspace.git.available {
            self.set_status("Not a git repository");
            return;
        }
        self.open_prompt(
            PromptKind::AmendMessage,
            "Amend last commit",
            "new commit message",
        );
    }

    /// Amend the tip commit on the worker.
    pub(super) fn amend_last_commit(&mut self, message: String) {
        if let Some(running) = self.pending_git_op {
            self.set_status(format!("{running} is already running"));
            return;
        }
        self.pending_git_op = Some("Amend commit");
        let root = self.workspace.root().to_path_buf();
        self.background.git_amend(root, message);
        self.set_status("Amending commit…");
    }
}

impl App {
    /// Load conflicted files and open the conflict picker.
    pub(super) fn open_conflict_picker(&mut self) {
        if !self.workspace.git.available {
            self.set_status("Not a git repository");
            return;
        }
        let root = self.workspace.root().to_path_buf();
        self.background.git_conflicts(root);
        self.set_status("Loading conflicts…");
    }

    /// Build the conflict picker from a completed background request.
    pub(super) fn show_conflict_picker(&mut self, paths: Vec<PathBuf>) {
        if paths.is_empty() {
            self.set_status("No merge conflicts");
            return;
        }
        let root = self.workspace.root().to_path_buf();
        let items = paths
            .into_iter()
            .map(|path| {
                let relative = path
                    .strip_prefix(&root)
                    .unwrap_or(&path)
                    .display()
                    .to_string();
                PickerItem::new(
                    relative,
                    "conflict  ·  o current  ·  t incoming  ·  b both",
                    PickerAction::OpenPath(path),
                )
            })
            .collect();
        let mut picker = Picker::new(
            "Conflicts",
            "Filter conflicts…  ·  Enter opens  ·  o/t/b resolves",
            items,
        );
        picker.refilter();
        self.overlay = Overlay::Picker(picker);
    }

    /// Keep one side of a conflicted file on the worker.
    pub(super) fn resolve_conflict(&mut self, path: PathBuf, side: crate::git::ConflictSide) {
        if let Some(running) = self.pending_git_op {
            self.set_status(format!("{running} is already running"));
            return;
        }
        self.pending_git_op = Some("Resolve conflict");
        let root = self.workspace.root().to_path_buf();
        self.background.git_resolve_conflict(root, path, side);
        self.set_status(format!("Resolving conflict with {} side…", side.label()));
    }
}
