//! A small background worker pool.
//!
//! Kemori must never block the UI on work that is not the user's keystroke. A few
//! worker threads share a request channel; the app sends requests and drains
//! results as they arrive, so expensive operations stay off the render path and
//! one slow formatter or installer cannot stall unrelated editor services.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use crate::git::{ConflictSide, GitBlameLine, GitCommit, GitInfo, GitStash};
use crate::language::LanguageService;
use crate::language::WorkspaceSymbol;
use crate::language::detection::Confidence;
use crate::language::diagnostics::{Diagnostic, FileDiagnostics};
use crate::language::format::FormatOutcome;
use crate::language::id::LanguageId;
use crate::language::tools::{Tool, ToolRegistry};
use crate::process::Stream;
use crate::project::tasks::Task;
use crate::search::{ReplaceOutcome, SearchMatch, SearchOptions};
pub use crate::task_run::TaskRunOutcome;

/// Work sent to the background thread.
enum Request {
    /// Detect the language of a file within a project.
    Detect { path: PathBuf, markers: Vec<String> },
    /// Compute diagnostics for a document snapshot.
    Diagnostics {
        path: PathBuf,
        language: LanguageId,
        text: String,
        revision: u64,
    },
    /// Format a document snapshot with the language's formatter.
    Format {
        path: PathBuf,
        language: LanguageId,
        text: String,
        revision: u64,
    },
    /// Scan a project for named definitions.
    WorkspaceSymbols { roots: Vec<PathBuf>, revision: u64 },
    /// Detect the languages present in a project, for project setup.
    ProjectLanguages { roots: Vec<PathBuf> },
    /// Run the built-in workspace diagnostics, skipping the open files.
    ProjectDiagnostics {
        roots: Vec<PathBuf>,
        skip: Vec<PathBuf>,
        revision: u64,
    },
    /// Search a project for a text query.
    SearchProject {
        roots: Vec<PathBuf>,
        query: String,
        options: SearchOptions,
        /// A replacement used only to build the per-line preview.
        replacement: Option<String>,
        revision: u64,
    },
    /// Replace a query across a project.
    ReplaceProject {
        roots: Vec<PathBuf>,
        query: String,
        options: SearchOptions,
        replacement: String,
        revision: u64,
        /// Open files with unsaved edits, which must not be overwritten.
        skip: Vec<PathBuf>,
    },
    /// Probe for the external tools Kemori can drive.
    DiscoverTools,
    /// Install a tool through its trusted package manager.
    InstallTool(Tool),
    /// Recompute git status for a repository root.
    RefreshGit { root: PathBuf },
    /// Recompute per-line git gutter markers for open documents.
    GitLineMarkers {
        root: PathBuf,
        paths: Vec<PathBuf>,
        revision: u64,
    },
    /// Show the diff for one path (working tree preferred, then staged).
    GitDiff {
        root: PathBuf,
        path: PathBuf,
        staged: Option<bool>,
    },
    /// List local branches.
    GitBranches { root: PathBuf },
    /// List recent commits.
    GitLog { root: PathBuf, limit: usize },
    /// Load one commit's details and patch.
    GitShowCommit { root: PathBuf, hash: String },
    /// Annotate one working-tree file with blame.
    GitBlame { root: PathBuf, path: PathBuf },
    /// List saved stashes.
    GitStashes { root: PathBuf },
    /// Save working-tree changes to a stash.
    GitStashPush { root: PathBuf, message: String },
    /// Pop a stash.
    GitStashPop { root: PathBuf, index: usize },
    /// Apply a stash without removing it.
    GitStashApply { root: PathBuf, index: usize },
    /// Drop a stash without applying it.
    GitStashDrop { root: PathBuf, index: usize },
    /// Amend the tip commit's message, including already-staged changes.
    GitAmend { root: PathBuf, message: String },
    /// List files with unresolved merge conflicts.
    GitConflicts { root: PathBuf },
    /// Resolve one conflicted file by keeping a side.
    GitResolveConflict {
        root: PathBuf,
        path: PathBuf,
        side: ConflictSide,
    },
    /// Switch to an existing branch.
    GitBranchCheckout { root: PathBuf, branch: String },
    /// Create and switch to a new branch.
    GitBranchCreate { root: PathBuf, name: String },
    /// Delete a local branch.
    GitBranchDelete { root: PathBuf, branch: String },
    /// Apply or revert one hunk.
    GitApplyPatch {
        root: PathBuf,
        path: PathBuf,
        staged: bool,
        patch: String,
        reverse: bool,
        /// Which diff side to reopen; `None` prefers the working tree.
        reopen: Option<bool>,
    },
    /// Push the current branch.
    GitPush { root: PathBuf },
    /// Pull from the upstream.
    GitPull { root: PathBuf },
    /// Fetch from all remotes.
    GitFetch { root: PathBuf },
    /// Create a GitHub repository with `gh` and push.
    GithubCreate { root: PathBuf, name: String },
    /// Stage all changes and commit them.
    GitCommit { root: PathBuf, message: String },
    /// Stage or unstage one path.
    GitStage {
        root: PathBuf,
        path: PathBuf,
        staged: bool,
    },
    /// Scaffold a new project.
    CreateProject {
        parent: PathBuf,
        name: String,
        language: LanguageId,
    },
    /// Run a run/test task provided by the project.
    RunTask { root: PathBuf, task: Task },
}

/// A finished piece of background work.
pub enum Event {
    Detected {
        path: PathBuf,
        language: LanguageId,
        confidence: Confidence,
    },
    Diagnostics {
        path: PathBuf,
        revision: u64,
        diagnostics: Vec<Diagnostic>,
    },
    Formatted {
        path: PathBuf,
        revision: u64,
        outcome: FormatOutcome,
    },
    WorkspaceSymbols {
        revision: u64,
        symbols: Vec<WorkspaceSymbol>,
    },
    /// The languages detected in a project, for project setup.
    ProjectLanguages(Vec<LanguageId>),
    /// Built-in diagnostics for unopened project files.
    ProjectDiagnostics {
        revision: u64,
        problems: Vec<FileDiagnostics>,
    },
    /// The result of a project-wide text search.
    SearchResults {
        revision: u64,
        result: Result<Vec<SearchMatch>, String>,
    },
    /// The result of a project-wide replacement.
    ProjectReplaced {
        revision: u64,
        result: Result<ReplaceOutcome, String>,
    },
    /// The result of probing for external tools.
    Tools(ToolRegistry),
    /// The result of installing a tool.
    ToolInstalled {
        tool: Tool,
        result: Result<String, String>,
    },
    Git(GitInfo),
    /// Per-line gutter markers for open documents, tagged with the request
    /// revision so a stale refresh cannot overwrite a newer one.
    GitLineMarkers {
        revision: u64,
        markers: Vec<(PathBuf, Vec<crate::git::GitLineMarker>)>,
    },
    /// The resolved diff for one path; `staged` says which side was shown.
    GitDiff {
        root: PathBuf,
        path: PathBuf,
        staged: bool,
        result: Result<String, String>,
    },
    /// Local branches for the branch picker.
    GitBranches {
        root: PathBuf,
        result: Result<Vec<String>, String>,
    },
    /// Recent commits for the history picker.
    GitLog {
        root: PathBuf,
        result: Result<Vec<GitCommit>, String>,
    },
    /// A commit's full details for the read-only commit view.
    GitCommitDetails {
        root: PathBuf,
        hash: String,
        result: Result<String, String>,
    },
    /// Blame annotations for one file.
    GitBlame {
        root: PathBuf,
        path: PathBuf,
        result: Result<Vec<GitBlameLine>, String>,
    },
    /// Saved stashes for the stash picker.
    GitStashes {
        root: PathBuf,
        result: Result<Vec<GitStash>, String>,
    },
    /// Files with unresolved merge conflicts.
    GitConflicts {
        root: PathBuf,
        result: Result<Vec<PathBuf>, String>,
    },
    /// The result of resolving one conflicted file.
    GitConflictResolved {
        root: PathBuf,
        path: PathBuf,
        side: ConflictSide,
        result: Result<String, String>,
    },
    /// The result of applying or reverting one hunk.
    GitPatchApplied {
        root: PathBuf,
        path: PathBuf,
        staged: bool,
        reverse: bool,
        reopen: Option<bool>,
        result: Result<(), String>,
    },
    /// A push, pull, fetch or GitHub action, with a label for the status line.
    GitOperation {
        label: &'static str,
        result: Result<String, String>,
    },
    /// The result of staging and committing.
    GitCommitted {
        result: Result<String, String>,
    },
    /// The result of staging or unstaging one path.
    GitStaged {
        path: PathBuf,
        staged: bool,
        result: Result<(), String>,
    },
    /// The result of scaffolding a new project.
    ProjectCreated {
        name: String,
        language: LanguageId,
        outcome: crate::project::create::CreateOutcome,
    },
    /// A live chunk of a run task's output.
    TaskOutput {
        stream: Stream,
        text: String,
    },
    /// The final result of a run task.
    TaskRun(TaskRunOutcome),
}

/// Handle to the background worker.
pub struct Background {
    requests: mpsc::SyncSender<Request>,
    events: Receiver<Event>,
    /// Set to cancel the task currently running on a worker.
    task_cancel: Arc<AtomicBool>,
}

/// How many background operations may run at once. A small pool keeps a slow
/// formatter or installer from blocking detection, diagnostics and git.
const WORKER_THREADS: usize = 3;

/// The most queued requests before automatic snapshots are dropped. Control
/// requests still block briefly, but a flood of automatic work cannot grow the
/// queue without bound.
const REQUEST_QUEUE: usize = 128;

/// The most files a project-language scan reads. The walk is `.gitignore`-aware
/// and skips generated directories; the cap keeps a huge tree predictable.
const PROJECT_SCAN_LIMIT: usize = 4000;

impl Background {
    /// Spawn the workers, sharing the language service with the UI thread.
    pub fn spawn(language: Arc<LanguageService>) -> Self {
        let (request_tx, request_rx) = mpsc::sync_channel::<Request>(REQUEST_QUEUE);
        let (event_tx, event_rx) = mpsc::channel::<Event>();
        let request_rx = Arc::new(Mutex::new(request_rx));
        let task_cancel = Arc::new(AtomicBool::new(false));

        for index in 0..WORKER_THREADS {
            let requests = Arc::clone(&request_rx);
            let events = event_tx.clone();
            let language = Arc::clone(&language);
            let task_cancel = Arc::clone(&task_cancel);
            let _ = thread::Builder::new()
                .name(format!("kemori-background-{index}"))
                .spawn(move || {
                    loop {
                        // Hold the lock only while waiting, so the other workers
                        // can run their operations concurrently.
                        let request = {
                            let receiver = match requests.lock() {
                                Ok(receiver) => receiver,
                                Err(poisoned) => poisoned.into_inner(),
                            };
                            receiver.recv()
                        };
                        let Ok(request) = request else { break };
                        handle_request(request, &language, &events, &task_cancel);
                    }
                });
        }
        drop(event_tx);

        Background {
            requests: request_tx,
            events: event_rx,
            task_cancel,
        }
    }

    /// Queue a request that must not be dropped.
    fn send(&self, request: Request) {
        let _ = self.requests.send(request);
    }

    /// Queue an automatic request, dropping it when the queue is saturated.
    ///
    /// Used for diagnostics snapshots, which a later edit supersedes anyway.
    fn try_send(&self, request: Request) {
        let _ = self.requests.try_send(request);
    }

    /// Ask for a file's language to be detected.
    pub fn detect(&self, path: PathBuf, markers: Vec<String>) {
        self.send(Request::Detect { path, markers });
    }

    /// Ask for diagnostics on a document snapshot.
    ///
    /// `revision` lets the app discard results that arrive out of order.
    pub fn diagnose(&self, path: PathBuf, language: LanguageId, text: String, revision: u64) {
        self.try_send(Request::Diagnostics {
            path,
            language,
            text,
            revision,
        });
    }

    /// Ask for a document snapshot to be formatted.
    pub fn format(&self, path: PathBuf, language: LanguageId, text: String, revision: u64) {
        self.send(Request::Format {
            path,
            language,
            text,
            revision,
        });
    }

    /// Ask for a project-wide symbol scan.
    pub fn workspace_symbols(&self, roots: Vec<PathBuf>, revision: u64) {
        let _ = self
            .requests
            .send(Request::WorkspaceSymbols { roots, revision });
    }

    /// Ask for the languages present in a project, for project setup.
    pub fn detect_project_languages(&self, roots: Vec<PathBuf>) {
        let _ = self.requests.send(Request::ProjectLanguages { roots });
    }

    /// Ask for the built-in diagnostics of every unopened project file.
    pub fn project_diagnostics(&self, roots: Vec<PathBuf>, skip: Vec<PathBuf>, revision: u64) {
        let _ = self.requests.send(Request::ProjectDiagnostics {
            roots,
            skip,
            revision,
        });
    }

    /// Ask for a project-wide text search.
    pub fn search_project(
        &self,
        roots: Vec<PathBuf>,
        query: String,
        options: SearchOptions,
        replacement: Option<String>,
        revision: u64,
    ) {
        let _ = self.requests.send(Request::SearchProject {
            roots,
            query,
            options,
            replacement,
            revision,
        });
    }

    /// Ask for a project-wide replacement.
    pub fn replace_project(
        &self,
        roots: Vec<PathBuf>,
        query: String,
        options: SearchOptions,
        replacement: String,
        revision: u64,
        skip: Vec<PathBuf>,
    ) {
        let _ = self.requests.send(Request::ReplaceProject {
            roots,
            query,
            options,
            replacement,
            revision,
            skip,
        });
    }

    /// Ask for the external tools to be probed.
    pub fn discover_tools(&self) {
        let _ = self.requests.send(Request::DiscoverTools);
    }

    /// Ask for a tool to be installed through its trusted package manager.
    pub fn install_tool(&self, tool: Tool) {
        let _ = self.requests.send(Request::InstallTool(tool));
    }

    /// Ask for git status to be refreshed.
    pub fn refresh_git(&self, root: PathBuf) {
        let _ = self.requests.send(Request::RefreshGit { root });
    }

    /// Ask for gutter markers for the given open documents.
    pub fn git_line_markers(&self, root: PathBuf, paths: Vec<PathBuf>, revision: u64) {
        let _ = self.requests.send(Request::GitLineMarkers {
            root,
            paths,
            revision,
        });
    }

    /// Ask for a path's diff. `staged` of `None` prefers the working tree and
    /// falls back to the index when the working tree is clean.
    pub fn git_diff(&self, root: PathBuf, path: PathBuf, staged: Option<bool>) {
        let _ = self.requests.send(Request::GitDiff { root, path, staged });
    }

    /// Ask for the repository's local branches.
    pub fn git_branches(&self, root: PathBuf) {
        let _ = self.requests.send(Request::GitBranches { root });
    }

    /// Ask for recent commits.
    pub fn git_log(&self, root: PathBuf, limit: usize) {
        let _ = self.requests.send(Request::GitLog { root, limit });
    }

    /// Ask for one commit's details.
    pub fn git_show_commit(&self, root: PathBuf, hash: String) {
        let _ = self.requests.send(Request::GitShowCommit { root, hash });
    }

    /// Ask for blame annotations for one file.
    pub fn git_blame(&self, root: PathBuf, path: PathBuf) {
        let _ = self.requests.send(Request::GitBlame { root, path });
    }

    /// Ask for the saved stash list.
    pub fn git_stashes(&self, root: PathBuf) {
        let _ = self.requests.send(Request::GitStashes { root });
    }

    /// Ask to save working-tree changes to a stash.
    pub fn git_stash_push(&self, root: PathBuf, message: String) {
        let _ = self.requests.send(Request::GitStashPush { root, message });
    }

    /// Ask to pop a stash.
    pub fn git_stash_pop(&self, root: PathBuf, index: usize) {
        let _ = self.requests.send(Request::GitStashPop { root, index });
    }

    /// Ask to apply a stash without removing it.
    pub fn git_stash_apply(&self, root: PathBuf, index: usize) {
        let _ = self.requests.send(Request::GitStashApply { root, index });
    }

    /// Ask to drop a stash.
    pub fn git_stash_drop(&self, root: PathBuf, index: usize) {
        let _ = self.requests.send(Request::GitStashDrop { root, index });
    }

    /// Ask to amend the tip commit's message.
    pub fn git_amend(&self, root: PathBuf, message: String) {
        let _ = self.requests.send(Request::GitAmend { root, message });
    }

    /// Ask for files with unresolved merge conflicts.
    pub fn git_conflicts(&self, root: PathBuf) {
        let _ = self.requests.send(Request::GitConflicts { root });
    }

    /// Ask to resolve one conflicted file.
    pub fn git_resolve_conflict(&self, root: PathBuf, path: PathBuf, side: ConflictSide) {
        let _ = self
            .requests
            .send(Request::GitResolveConflict { root, path, side });
    }

    /// Ask to switch to an existing branch.
    pub fn git_checkout(&self, root: PathBuf, branch: String) {
        let _ = self
            .requests
            .send(Request::GitBranchCheckout { root, branch });
    }

    /// Ask to create and switch to a new branch.
    pub fn git_create_branch(&self, root: PathBuf, name: String) {
        let _ = self.requests.send(Request::GitBranchCreate { root, name });
    }

    /// Ask to delete a local branch.
    pub fn git_delete_branch(&self, root: PathBuf, branch: String) {
        let _ = self
            .requests
            .send(Request::GitBranchDelete { root, branch });
    }

    /// Ask to apply or revert one hunk.
    pub fn git_apply_patch(
        &self,
        root: PathBuf,
        path: PathBuf,
        staged: bool,
        patch: String,
        reverse: bool,
        reopen: Option<bool>,
    ) {
        let _ = self.requests.send(Request::GitApplyPatch {
            root,
            path,
            staged,
            patch,
            reverse,
            reopen,
        });
    }

    /// Ask to push the current branch.
    pub fn git_push(&self, root: PathBuf) {
        let _ = self.requests.send(Request::GitPush { root });
    }

    /// Ask to pull from the upstream.
    pub fn git_pull(&self, root: PathBuf) {
        let _ = self.requests.send(Request::GitPull { root });
    }

    /// Ask to fetch from all remotes.
    pub fn git_fetch(&self, root: PathBuf) {
        let _ = self.requests.send(Request::GitFetch { root });
    }

    /// Ask `gh` to create and push a GitHub repository.
    pub fn github_create(&self, root: PathBuf, name: String) {
        let _ = self.requests.send(Request::GithubCreate { root, name });
    }

    /// Ask to stage all changes and commit them.
    pub fn commit_all(&self, root: PathBuf, message: String) {
        let _ = self.requests.send(Request::GitCommit { root, message });
    }

    /// Ask to stage or unstage one path.
    pub fn stage_path(&self, root: PathBuf, path: PathBuf, staged: bool) {
        let _ = self.requests.send(Request::GitStage { root, path, staged });
    }

    /// Ask to scaffold a new project.
    pub fn create_project(&self, parent: PathBuf, name: String, language: LanguageId) {
        let _ = self.requests.send(Request::CreateProject {
            parent,
            name,
            language,
        });
    }

    /// Ask for a project task to run in the project root.
    pub fn run_task(&self, root: PathBuf, task: Task) {
        self.task_cancel.store(false, Ordering::Relaxed);
        let _ = self.requests.send(Request::RunTask { root, task });
    }

    /// Cancel the task currently running on a worker, if any.
    pub fn cancel_task(&self) {
        self.task_cancel.store(true, Ordering::Relaxed);
    }

    /// Take the next finished event, if any.
    pub fn try_recv(&self) -> Option<Event> {
        self.events.try_recv().ok()
    }

    /// Wait up to `timeout` for the next event.
    pub fn recv_timeout(&self, timeout: Duration) -> Option<Event> {
        self.events.recv_timeout(timeout).ok()
    }
}

include!("background_requests.rs");
