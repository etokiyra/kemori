//! The extensible command system.
//!
//! Commands are the single source of truth for what Kemori can do. They power the
//! command palette and give the keymap something stable to target. Actions are
//! dispatched by id in the app layer, which keeps commands free of UI details.

use std::collections::HashMap;

use crate::language::Capability;
use crate::language::lsp::RequestKind;

/// Stable command identifiers.
pub mod ids {
    pub const SAVE: &str = "file.save";
    pub const SAVE_ALL: &str = "file.saveAll";
    pub const SAVE_AS: &str = "file.saveAs";
    pub const OPEN: &str = "file.open";
    pub const QUICK_OPEN: &str = "file.quickOpen";
    pub const CLOSE_TAB: &str = "file.closeTab";
    pub const CLOSE_ALL: &str = "file.closeAll";
    pub const REVERT: &str = "file.revert";
    pub const CONVERT_TO_UTF8: &str = "file.convertToUtf8";
    pub const CONVERT_LF: &str = "file.lineEndingLf";
    pub const CONVERT_CRLF: &str = "file.lineEndingCrlf";
    pub const TRIM_TRAILING_WHITESPACE: &str = "edit.trimTrailingWhitespace";
    pub const TOGGLE_READ_ONLY: &str = "edit.toggleReadOnly";
    pub const ENSURE_FINAL_NEWLINE: &str = "edit.ensureFinalNewline";
    pub const NEW_FILE: &str = "file.new";
    pub const RENAME_FILE: &str = "file.rename";
    pub const DELETE_FILE: &str = "file.delete";
    pub const DUPLICATE_FILE: &str = "file.duplicate";
    pub const COPY_FILE: &str = "file.copy";
    pub const QUIT: &str = "app.quit";
    pub const HOME: &str = "app.home";

    pub const UNDO: &str = "edit.undo";
    pub const REDO: &str = "edit.redo";
    pub const SELECT_ALL: &str = "edit.selectAll";
    pub const SELECT_NEXT: &str = "edit.selectNext";
    pub const SELECT_ALL_OCCURRENCES: &str = "edit.selectAllOccurrences";
    pub const ADD_CURSOR_BELOW: &str = "edit.addCursorBelow";
    pub const ADD_CURSOR_ABOVE: &str = "edit.addCursorAbove";
    pub const COPY: &str = "edit.copy";
    pub const CUT: &str = "edit.cut";
    pub const PASTE: &str = "edit.paste";
    pub const YANK_POP: &str = "edit.yankPop";
    pub const COMPLETE: &str = "edit.complete";
    pub const SNIPPET: &str = "edit.snippet";
    pub const FIND: &str = "edit.find";
    pub const FIND_IN_SELECTION: &str = "edit.findInSelection";
    pub const REPLACE: &str = "edit.replace";
    pub const REPLACE_IN_SELECTION: &str = "edit.replaceInSelection";
    pub const REPLACE_ALL: &str = "edit.replaceAll";
    pub const GOTO_LINE: &str = "edit.gotoLine";
    pub const TOGGLE_COMMENT: &str = "edit.toggleComment";
    pub const INDENT: &str = "edit.indent";
    pub const OUTDENT: &str = "edit.outdent";
    pub const MOVE_LINE_UP: &str = "edit.moveLineUp";
    pub const MOVE_LINE_DOWN: &str = "edit.moveLineDown";
    pub const DUPLICATE_LINE: &str = "edit.duplicateLine";
    pub const DELETE_LINE: &str = "edit.deleteLine";
    pub const MATCHING_BRACKET: &str = "edit.matchingBracket";
    pub const TOGGLE_BREAKPOINT: &str = "debug.toggleBreakpoint";
    pub const DEBUG_START: &str = "debug.start";
    pub const DEBUG_ATTACH: &str = "debug.attach";
    pub const DEBUG_CONTINUE: &str = "debug.continue";
    pub const DEBUG_STEP_OVER: &str = "debug.stepOver";
    pub const DEBUG_STEP_INTO: &str = "debug.stepInto";
    pub const DEBUG_STEP_OUT: &str = "debug.stepOut";
    pub const DEBUG_PAUSE: &str = "debug.pause";
    pub const DEBUG_STOP: &str = "debug.stop";
    pub const DEBUG_STACK: &str = "debug.stack";
    pub const DEBUG_VARIABLES: &str = "debug.variables";
    pub const DEBUG_ADD_WATCH: &str = "debug.addWatch";
    pub const DEBUG_WATCHES: &str = "debug.watches";
    pub const DEBUG_SET_CONDITION: &str = "debug.setCondition";
    pub const DEBUG_SET_LOGPOINT: &str = "debug.setLogpoint";
    pub const FOLD_TOGGLE: &str = "view.foldToggle";
    pub const FOLD_CLOSE: &str = "view.foldClose";
    pub const FOLD_OPEN: &str = "view.foldOpen";
    pub const FOLD_ALL: &str = "view.foldAll";
    pub const UNFOLD_ALL: &str = "view.unfoldAll";

    pub const FORMAT: &str = "language.format";
    pub const FORMAT_SELECTION: &str = "language.formatSelection";
    pub const ORGANIZE_IMPORTS: &str = "language.organizeImports";
    pub const HOVER: &str = "language.hover";
    pub const SETUP: &str = "language.setup";
    pub const SET_LANGUAGE: &str = "language.setLanguage";
    pub const LANGUAGE_SUPPORT: &str = "language.support";
    pub const RESTART_SERVER: &str = "language.restartServer";
    pub const GOTO_DEFINITION: &str = "language.gotoDefinition";
    pub const FIND_REFERENCES: &str = "language.findReferences";
    pub const SHOW_SYMBOLS: &str = "language.symbols";
    pub const RENAME: &str = "language.rename";
    pub const CODE_ACTIONS: &str = "language.codeActions";
    pub const CODE_LENS: &str = "language.codeLens";
    pub const INCOMING_CALLS: &str = "language.incomingCalls";
    pub const OUTGOING_CALLS: &str = "language.outgoingCalls";
    pub const SUPERTYPES: &str = "language.supertypes";
    pub const SUBTYPES: &str = "language.subtypes";
    pub const IMPLEMENTATION: &str = "language.implementation";
    pub const TYPE_DEFINITION: &str = "language.typeDefinition";
    pub const DOCUMENT_LINKS: &str = "language.documentLinks";
    pub const EXPAND_SELECTION: &str = "edit.expandSelection";
    pub const SHRINK_SELECTION: &str = "edit.shrinkSelection";

    pub const DIAGNOSTICS_NEXT: &str = "diagnostics.next";
    pub const DIAGNOSTICS_PREV: &str = "diagnostics.previous";
    pub const DIAGNOSTICS_LIST: &str = "diagnostics.list";
    pub const REFRESH_PROBLEMS: &str = "diagnostics.refreshProject";

    pub const WORKSPACE_SYMBOLS: &str = "project.symbols";
    pub const PROJECT_SEARCH: &str = "project.search";
    pub const RUN_TASKS: &str = "project.tasks";
    pub const RUN_ACTIVE_FILE: &str = "project.runFile";
    pub const CANCEL_TASK: &str = "project.cancelTask";
    pub const RERUN_TASK: &str = "project.rerunTask";
    pub const TASK_HISTORY: &str = "project.taskHistory";
    pub const OPEN_PROJECT: &str = "project.openDir";
    pub const SWITCH_WORKSPACE: &str = "project.switchWorkspace";
    pub const NEW_PROJECT: &str = "project.new";
    pub const SETUP_PROJECT: &str = "project.setup";
    pub const CHANGED_FILES: &str = "git.changedFiles";
    pub const GIT_BRANCH: &str = "git.branch";
    pub const GIT_LOG: &str = "git.log";
    pub const GIT_BLAME: &str = "git.blame";
    pub const GIT_BRANCH_CREATE: &str = "git.branchCreate";
    pub const GIT_COMMIT: &str = "git.commit";
    pub const GIT_TOGGLE_STAGE: &str = "git.toggleStage";
    pub const DIFF: &str = "git.diff";
    pub const GIT_PUSH: &str = "git.push";
    pub const GIT_PULL: &str = "git.pull";
    pub const GIT_FETCH: &str = "git.fetch";
    pub const GITHUB_CREATE_REPO: &str = "github.createRepo";
    pub const HUNK_NEXT: &str = "git.hunkNext";
    pub const HUNK_PREV: &str = "git.hunkPrev";

    pub const TOGGLE_TREE: &str = "view.toggleTree";
    pub const FOCUS_TREE: &str = "view.focusTree";
    pub const TOGGLE_PANEL: &str = "view.togglePanel";
    pub const PANEL_PROBLEMS: &str = "view.panelProblems";
    pub const PANEL_OUTPUT: &str = "view.panelOutput";
    pub const PANEL_TERMINAL: &str = "view.panelTerminal";
    pub const PANEL_DEBUG_CONSOLE: &str = "view.panelDebugConsole";
    pub const PANEL_CLEAR: &str = "view.panelClear";
    pub const PANEL_GROW: &str = "view.panelGrow";
    pub const PANEL_SHRINK: &str = "view.panelShrink";
    pub const TERMINAL_NEW: &str = "view.terminalNew";
    pub const TERMINAL_CLOSE: &str = "view.terminalClose";
    pub const TERMINAL_NEXT: &str = "view.terminalNext";
    pub const TRUST_WORKSPACE: &str = "workspace.trust";
    pub const REVOKE_TRUST: &str = "workspace.revokeTrust";
    pub const TOGGLE_HIDDEN: &str = "view.toggleHidden";
    pub const TOGGLE_INLINE_DIAGNOSTICS: &str = "view.toggleInlineDiagnostics";
    pub const TOGGLE_WRAP: &str = "view.toggleWrap";
    pub const REFRESH: &str = "view.refresh";
    pub const SPLIT: &str = "view.split";
    pub const FOCUS_PANE: &str = "view.focusPane";
    pub const FILTER_TREE: &str = "view.filterTree";
    pub const NEXT_TAB: &str = "view.nextTab";
    pub const PREV_TAB: &str = "view.previousTab";
    pub const PALETTE: &str = "view.commandPalette";
    pub const HELP: &str = "app.help";
    pub const SETTINGS: &str = "app.settings";
    pub const TOGGLE_MOTION: &str = "app.toggleMotion";
    pub const WELCOME_SCENE: &str = "app.welcomeScene";
}

/// Which stepping command to send to the debugger.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DebugStep {
    Over,
    Into,
    Out,
}

/// A single command definition.
#[derive(Clone, Debug)]
pub struct Command {
    pub id: &'static str,
    pub title: &'static str,
    pub category: &'static str,
    pub shortcut: Option<&'static str>,
    /// One-line explanation shown in the palette.
    pub description: &'static str,
    /// Whether the command needs an open document.
    pub needs_doc: bool,
    /// Language capability the command depends on.
    pub capability: Option<Capability>,
}

impl Command {
    fn new(
        id: &'static str,
        title: &'static str,
        category: &'static str,
        shortcut: Option<&'static str>,
    ) -> Self {
        Command {
            id,
            title,
            category,
            shortcut,
            description: "",
            needs_doc: false,
            capability: None,
        }
    }

    fn describes(mut self, description: &'static str) -> Self {
        self.description = description;
        self
    }

    fn needs_doc(mut self) -> Self {
        self.needs_doc = true;
        self
    }

    fn capability(mut self, capability: Capability) -> Self {
        self.capability = Some(capability);
        self
    }

    /// The label shown in the command palette, e.g. `File: Save`.
    pub fn palette_label(&self) -> String {
        format!("{}: {}", self.category, self.title)
    }

    /// The language-server request this command can be served through.
    ///
    /// `Format Document`, `Rename Symbol` and `Code Actions` are LSP-backed:
    /// any attached server that advertises the request serves them, even when
    /// the provider declares no matching built-in [`Capability`]. The provider
    /// capability list describes built-in features only.
    pub fn server_request(&self) -> Option<RequestKind> {
        match self.id {
            ids::FORMAT => Some(RequestKind::Formatting),
            ids::RENAME => Some(RequestKind::Rename),
            ids::CODE_ACTIONS => Some(RequestKind::CodeActions),
            _ => None,
        }
    }
}

/// The registry of everything Kemori can currently do.
pub struct CommandRegistry {
    commands: Vec<Command>,
}

impl CommandRegistry {
    /// Commands built into Kemori. A plugin/extensibility layer will append to this.
    pub fn builtin() -> Self {
        use ids::*;
        let commands = vec![
            Command::new(SAVE, "Save", "File", Some("Ctrl+S"))
                .describes("Write the active file to disk")
                .needs_doc(),
            Command::new(SAVE_ALL, "Save All", "File", Some("Ctrl+Shift+A"))
                .describes("Save every modified file")
                .needs_doc(),
            Command::new(SAVE_AS, "Save As…", "File", Some("Ctrl+Shift+S"))
                .describes("Write the active file to a new path")
                .needs_doc(),
            Command::new(OPEN, "Open File…", "File", Some("Ctrl+O"))
                .describes("Open a file by path"),
            Command::new(QUICK_OPEN, "Quick Open…", "File", Some("Ctrl+P"))
                .describes("Jump to a file in the project"),
            Command::new(CLOSE_TAB, "Close Tab", "File", Some("Ctrl+W"))
                .describes("Close the active tab")
                .needs_doc(),
            Command::new(CLOSE_ALL, "Close All Tabs", "File", None)
                .describes("Close every open tab"),
            Command::new(REVERT, "Revert File", "File", None)
                .describes("Discard changes and reload the file from disk")
                .needs_doc(),
            Command::new(CONVERT_TO_UTF8, "Convert to UTF-8", "File", None)
                .describes("Convert a read-only non-UTF-8 file to UTF-8 so it can be saved")
                .needs_doc(),
            Command::new(CONVERT_LF, "Line Endings: LF", "File", None)
                .describes("Save this file with Unix line endings")
                .needs_doc(),
            Command::new(CONVERT_CRLF, "Line Endings: CRLF", "File", None)
                .describes("Save this file with Windows line endings")
                .needs_doc(),
            Command::new(NEW_FILE, "New File…", "File", Some("Ctrl+N"))
                .describes("Create a file in the selected folder"),
            Command::new(RENAME_FILE, "Rename…", "File", None)
                .describes("Rename the selected file or folder"),
            Command::new(DELETE_FILE, "Delete…", "File", None)
                .describes("Delete the selected file or folder"),
            Command::new(DUPLICATE_FILE, "Duplicate File", "File", None)
                .describes("Create a copy of the selected file and open it"),
            Command::new(COPY_FILE, "Copy File…", "File", None)
                .describes("Copy the selected file to a chosen path"),
            Command::new(QUIT, "Quit", "File", Some("Ctrl+Q")).describes("Leave Kemori"),
            Command::new(HOME, "Welcome Screen", "File", None)
                .describes("Close all tabs and return to the home screen"),
            Command::new(WELCOME_SCENE, "Change Welcome Scene", "View", None)
                .describes("Cycle the animated scene on the welcome screen"),
            Command::new(TOGGLE_MOTION, "Toggle Animations", "View", None)
                .describes("Turn the welcome and busy animations on or off"),
            Command::new(UNDO, "Undo", "Edit", Some("Ctrl+Z"))
                .describes("Undo the last change")
                .needs_doc(),
            Command::new(REDO, "Redo", "Edit", Some("Ctrl+Shift+Z"))
                .describes("Redo the last undone change")
                .needs_doc(),
            Command::new(SELECT_ALL, "Select All", "Edit", Some("Ctrl+A"))
                .describes("Select the whole file")
                .needs_doc(),
            Command::new(
                SELECT_NEXT,
                "Select Next Occurrence",
                "Edit",
                Some("Ctrl+D"),
            )
            .describes("Add a cursor at the next occurrence of the selection")
            .needs_doc(),
            Command::new(
                SELECT_ALL_OCCURRENCES,
                "Select All Occurrences",
                "Edit",
                Some("Ctrl+Shift+L"),
            )
            .describes("Put a cursor on every occurrence of the selection")
            .needs_doc(),
            Command::new(
                EXPAND_SELECTION,
                "Expand Selection",
                "Edit",
                Some("Shift+Alt+→"),
            )
            .describes("Grow the selection to the next language-server range")
            .needs_doc(),
            Command::new(
                SHRINK_SELECTION,
                "Shrink Selection",
                "Edit",
                Some("Shift+Alt+←"),
            )
            .describes("Shrink the selection to the previous language-server range")
            .needs_doc(),
            Command::new(
                ADD_CURSOR_BELOW,
                "Add Cursor Below",
                "Edit",
                Some("Ctrl+Alt+↓"),
            )
            .describes("Add a caret on the line below each cursor")
            .needs_doc(),
            Command::new(
                ADD_CURSOR_ABOVE,
                "Add Cursor Above",
                "Edit",
                Some("Ctrl+Alt+↑"),
            )
            .describes("Add a caret on the line above each cursor")
            .needs_doc(),
            Command::new(COPY, "Copy", "Edit", Some("Ctrl+C"))
                .describes("Copy the selection")
                .needs_doc(),
            Command::new(CUT, "Cut", "Edit", Some("Ctrl+X"))
                .describes("Cut the selection")
                .needs_doc(),
            Command::new(PASTE, "Paste", "Edit", Some("Ctrl+V"))
                .describes("Paste the clipboard")
                .needs_doc(),
            Command::new(YANK_POP, "Yank Pop", "Edit", Some("Alt+Y"))
                .describes("Replace the last paste with an earlier kill")
                .needs_doc(),
            Command::new(COMPLETE, "Complete", "Edit", Some("Ctrl+Space"))
                .describes("Suggest completions for the word being typed")
                .needs_doc(),
            Command::new(SNIPPET, "Insert Snippet…", "Edit", None)
                .describes("Insert a built-in snippet and step through its tab stops")
                .needs_doc(),
            Command::new(FIND, "Find", "Edit", Some("Ctrl+F"))
                .describes("Search the active file")
                .needs_doc(),
            Command::new(FIND_IN_SELECTION, "Find in Selection", "Edit", None)
                .describes("Search only inside the current selection")
                .needs_doc(),
            Command::new(REPLACE, "Replace", "Edit", Some("Ctrl+H"))
                .describes("Search and replace in the active file")
                .needs_doc(),
            Command::new(REPLACE_IN_SELECTION, "Replace in Selection", "Edit", None)
                .describes("Search and replace only inside the current selection")
                .needs_doc(),
            Command::new(REPLACE_ALL, "Replace All", "Edit", Some("Alt+Enter"))
                .describes("Replace every match in the active file")
                .needs_doc(),
            Command::new(GOTO_LINE, "Go to Line…", "Edit", Some("Ctrl+G"))
                .describes("Jump to a line number")
                .needs_doc(),
            Command::new(TOGGLE_COMMENT, "Toggle Comment", "Edit", Some("Ctrl+/"))
                .describes("Comment or uncomment the selected lines")
                .needs_doc(),
            Command::new(
                TRIM_TRAILING_WHITESPACE,
                "Trim Trailing Whitespace",
                "Edit",
                None,
            )
            .describes("Remove trailing spaces and tabs from every line")
            .needs_doc(),
            Command::new(
                TOGGLE_READ_ONLY,
                "Toggle Read-Only Mode",
                "Edit",
                Some("Ctrl+Alt+R"),
            )
            .describes("Block edits and saves for the active document")
            .needs_doc(),
            Command::new(ENSURE_FINAL_NEWLINE, "Ensure Final Newline", "Edit", None)
                .describes("Add a newline at the end of the file when it is missing")
                .needs_doc(),
            Command::new(INDENT, "Indent", "Edit", Some("Tab"))
                .describes("Indent the selection or current line")
                .needs_doc(),
            Command::new(OUTDENT, "Outdent", "Edit", Some("Shift+Tab"))
                .describes("Outdent the selection or current line")
                .needs_doc(),
            Command::new(MOVE_LINE_UP, "Move Line Up", "Edit", Some("Alt+↑"))
                .describes("Move the current line or selection up")
                .needs_doc(),
            Command::new(MOVE_LINE_DOWN, "Move Line Down", "Edit", Some("Alt+↓"))
                .describes("Move the current line or selection down")
                .needs_doc(),
            Command::new(
                DUPLICATE_LINE,
                "Duplicate Line",
                "Edit",
                Some("Ctrl+Shift+D"),
            )
            .describes("Duplicate the current line")
            .needs_doc(),
            Command::new(DELETE_LINE, "Delete Line", "Edit", Some("Ctrl+Shift+K"))
                .describes("Delete the current line or selection")
                .needs_doc(),
            Command::new(
                MATCHING_BRACKET,
                "Go to Matching Bracket",
                "Edit",
                Some("Alt+M"),
            )
            .describes("Jump to the bracket matching the one under the cursor")
            .needs_doc(),
            Command::new(TOGGLE_BREAKPOINT, "Toggle Breakpoint", "Debug", Some("F9"))
                .describes("Toggle a breakpoint on the current line")
                .needs_doc(),
            Command::new(DEBUG_START, "Start Debugging", "Debug", None)
                .describes("Start the debugger for the active file")
                .needs_doc(),
            Command::new(DEBUG_ATTACH, "Attach to Debugger…", "Debug", None)
                .describes("Attach to a process id or host:port with the active language's adapter")
                .needs_doc(),
            Command::new(DEBUG_CONTINUE, "Debug: Continue", "Debug", None)
                .describes("Continue from the current breakpoint (F5 while debugging)"),
            Command::new(DEBUG_STEP_OVER, "Debug: Step Over", "Debug", Some("F10"))
                .describes("Run the current statement and stop at the next one"),
            Command::new(DEBUG_STEP_INTO, "Debug: Step Into", "Debug", Some("F11"))
                .describes("Step into the function on the current line"),
            Command::new(
                DEBUG_STEP_OUT,
                "Debug: Step Out",
                "Debug",
                Some("Shift+F11"),
            )
            .describes("Run until the current function returns"),
            Command::new(DEBUG_PAUSE, "Debug: Pause", "Debug", None)
                .describes("Pause a running debuggee"),
            Command::new(DEBUG_STOP, "Debug: Stop", "Debug", Some("Shift+F5"))
                .describes("End the debug session and terminate the debuggee"),
            Command::new(DEBUG_STACK, "Debug: Stack Frames…", "Debug", None)
                .describes("Inspect the stack of the stopped debuggee"),
            Command::new(DEBUG_VARIABLES, "Debug: Variables…", "Debug", None)
                .describes("Inspect scopes and expand nested values at the last stop"),
            Command::new(DEBUG_ADD_WATCH, "Debug: Add Watch…", "Debug", None)
                .describes("Evaluate an expression at every stop"),
            Command::new(DEBUG_WATCHES, "Debug: Watch Expressions…", "Debug", None)
                .describes("Inspect watch expressions and their last values"),
            Command::new(
                DEBUG_SET_CONDITION,
                "Debug: Set Breakpoint Condition…",
                "Debug",
                None,
            )
            .describes("Run a breakpoint only when an expression is true")
            .needs_doc(),
            Command::new(DEBUG_SET_LOGPOINT, "Debug: Set Logpoint…", "Debug", None)
                .describes("Log a message at the current line without stopping")
                .needs_doc(),
            Command::new(FORMAT, "Format Document", "Language", Some("Ctrl+Shift+I"))
                .describes("Format the active file with its language formatter")
                .needs_doc()
                .capability(Capability::Formatting),
            Command::new(FORMAT_SELECTION, "Format Selection", "Language", None)
                .describes("Format only the selected range with the language server")
                .needs_doc(),
            Command::new(ORGANIZE_IMPORTS, "Organize Imports", "Language", None)
                .describes("Ask the language server to organize the file's imports")
                .needs_doc(),
            Command::new(HOVER, "Hover", "Language", Some("Ctrl+Shift+H"))
                .describes("Show information about the symbol under the cursor")
                .needs_doc()
                .capability(Capability::Hover),
            Command::new(SETUP, "Language Setup…", "Language", None)
                .describes("See which language tools Kemori found"),
            Command::new(SET_LANGUAGE, "Set Language…", "Language", None)
                .describes("Override the detected language for the active file")
                .needs_doc(),
            Command::new(LANGUAGE_SUPPORT, "Language Support…", "Language", None)
                .describes("See what Kemori supports for each language"),
            Command::new(RESTART_SERVER, "Restart Language Server", "Language", None)
                .describes("Reconnect the language server for the active file")
                .needs_doc(),
            Command::new(GOTO_DEFINITION, "Go to Definition", "Language", Some("F12"))
                .describes("Jump to where the symbol is defined")
                .needs_doc()
                .capability(Capability::GotoDefinition),
            Command::new(IMPLEMENTATION, "Go to Implementation", "Language", None)
                .describes("Jump to an implementation of the symbol")
                .needs_doc(),
            Command::new(TYPE_DEFINITION, "Go to Type Definition", "Language", None)
                .describes("Jump to the declared type of the expression")
                .needs_doc(),
            Command::new(DOCUMENT_LINKS, "Document Links…", "Language", None)
                .describes("List links the language server extracts from the file")
                .needs_doc(),
            Command::new(
                FIND_REFERENCES,
                "Find References",
                "Language",
                Some("Shift+F12"),
            )
            .describes("Find every use of the symbol")
            .needs_doc()
            .capability(Capability::GotoReference),
            Command::new(
                SHOW_SYMBOLS,
                "Go to Symbol…",
                "Language",
                Some("Ctrl+Shift+O"),
            )
            .describes("Jump to a symbol in the file")
            .needs_doc()
            .capability(Capability::DocumentSymbols),
            Command::new(RENAME, "Rename Symbol", "Language", Some("F2"))
                .describes("Rename a symbol across the project")
                .needs_doc()
                .capability(Capability::Rename),
            Command::new(CODE_ACTIONS, "Code Actions", "Language", Some("Ctrl+."))
                .describes("Show quick fixes and refactors for the cursor")
                .needs_doc()
                .capability(Capability::CodeActions),
            Command::new(CODE_LENS, "Code Lens…", "Language", Some("Ctrl+Shift+."))
                .describes("Run a code lens reported by the language server")
                .needs_doc(),
            Command::new(INCOMING_CALLS, "Incoming Calls…", "Language", None)
                .describes("Show the language server's call hierarchy for the symbol")
                .needs_doc(),
            Command::new(OUTGOING_CALLS, "Outgoing Calls…", "Language", None)
                .describes("Show what the symbol under the cursor calls")
                .needs_doc(),
            Command::new(SUPERTYPES, "Supertypes…", "Language", None)
                .describes("Show the supertypes of the type under the cursor")
                .needs_doc(),
            Command::new(SUBTYPES, "Subtypes…", "Language", None)
                .describes("Show the subtypes of the type under the cursor")
                .needs_doc(),
            Command::new(
                DIAGNOSTICS_NEXT,
                "Next Diagnostic",
                "Diagnostics",
                Some("F8"),
            )
            .describes("Jump to the next problem in the file")
            .needs_doc(),
            Command::new(
                DIAGNOSTICS_PREV,
                "Previous Diagnostic",
                "Diagnostics",
                Some("Shift+F8"),
            )
            .describes("Jump to the previous problem in the file")
            .needs_doc(),
            Command::new(
                DIAGNOSTICS_LIST,
                "Show Diagnostics",
                "Diagnostics",
                Some("Ctrl+Shift+M"),
            )
            .describes("List every problem in open files")
            .needs_doc(),
            Command::new(
                REFRESH_PROBLEMS,
                "Refresh Project Problems",
                "Diagnostics",
                None,
            )
            .describes("Run built-in diagnostics over every unopened project file"),
            Command::new(
                WORKSPACE_SYMBOLS,
                "Go to Symbol in Workspace…",
                "Project",
                Some("Ctrl+T"),
            )
            .describes("Search every definition in the project"),
            Command::new(
                PROJECT_SEARCH,
                "Search in Project…",
                "Project",
                Some("Ctrl+Shift+F"),
            )
            .describes("Find text across every file in the project"),
            Command::new(OPEN_PROJECT, "Open Project…", "Project", None)
                .describes("Open a folder as a project"),
            Command::new(SWITCH_WORKSPACE, "Switch Workspace…", "Project", None)
                .describes("Switch between open projects"),
            Command::new(NEW_PROJECT, "Create New Project…", "Project", None)
                .describes("Scaffold a new Rust, Go, Python or Shell project"),
            Command::new(SETUP_PROJECT, "Set Up Project…", "Project", None)
                .describes("Install the language tooling this project needs"),
            Command::new(RUN_TASKS, "Run Task…", "Project", Some("Ctrl+Shift+R"))
                .describes("Run one of the project's own commands"),
            Command::new(RUN_ACTIVE_FILE, "Run Active File", "Project", None)
                .describes("Run a standalone script with its language's interpreter")
                .needs_doc(),
            Command::new(CANCEL_TASK, "Cancel Task", "Project", None)
                .describes("Stop the task that is currently running"),
            Command::new(RERUN_TASK, "Rerun Last Task", "Project", None)
                .describes("Run the last project task again"),
            Command::new(TASK_HISTORY, "Task Output History…", "Project", None)
                .describes("Reopen a completed task's output from this session"),
            Command::new(CHANGED_FILES, "Changed Files…", "Git", Some("Ctrl+Shift+G"))
                .describes("List the files changed in the working tree"),
            Command::new(GIT_BRANCH, "Switch Branch…", "Git", None)
                .describes("Switch to a local branch, or create one"),
            Command::new(GIT_BRANCH_CREATE, "Create Branch…", "Git", None)
                .describes("Create a new local branch and switch to it"),
            Command::new(GIT_LOG, "Git History…", "Git", None)
                .describes("Browse recent commits and open a commit's details"),
            Command::new(GIT_BLAME, "Show Blame", "Git", None)
                .describes("Annotate the active file with the commits that last changed each line")
                .needs_doc(),
            Command::new(GIT_COMMIT, "Commit Changes…", "Git", Some("Ctrl+Shift+C"))
                .describes("Stage all changes and commit with a message"),
            Command::new(GIT_TOGGLE_STAGE, "Stage / Unstage File", "Git", None)
                .describes("Toggle the selected file in the git index"),
            Command::new(DIFF, "Diff File", "Git", Some("Alt+D"))
                .describes("Show the unified diff for the active file")
                .needs_doc(),
            Command::new(GIT_PUSH, "Push", "Git", Some("Ctrl+Shift+U"))
                .describes("Push the current branch to its upstream")
                .needs_doc(),
            Command::new(GIT_PULL, "Pull", "Git", Some("Ctrl+Shift+Y"))
                .describes("Pull from the upstream")
                .needs_doc(),
            Command::new(GIT_FETCH, "Fetch", "Git", None).describes("Fetch from all remotes"),
            Command::new(
                GITHUB_CREATE_REPO,
                "Create GitHub Repository…",
                "GitHub",
                None,
            )
            .describes("Create a GitHub repository for this project and push"),
            Command::new(HUNK_NEXT, "Next Hunk", "Git", Some("Alt+]"))
                .describes("Jump to the next changed hunk in the active file")
                .needs_doc(),
            Command::new(HUNK_PREV, "Previous Hunk", "Git", Some("Alt+["))
                .describes("Jump to the previous changed hunk in the active file")
                .needs_doc(),
            Command::new(
                TOGGLE_TREE,
                "File Panel: Focus / Hide",
                "View",
                Some("Ctrl+B"),
            )
            .describes("Focus the project sidebar, or hide it when focused"),
            Command::new(
                FOCUS_TREE,
                "Focus File Tree / Editor",
                "View",
                Some("Ctrl+E"),
            )
            .describes("Move keyboard focus between the tree and the editor"),
            Command::new(
                TOGGLE_PANEL,
                "Bottom Panel: Focus / Hide",
                "View",
                Some("Ctrl+J"),
            )
            .describes("Open the panel focused, or hide it when it owns the keyboard"),
            Command::new(PANEL_PROBLEMS, "Panel: Problems", "View", None)
                .describes("Show diagnostics across the open files"),
            Command::new(PANEL_OUTPUT, "Panel: Output", "View", None)
                .describes("Show the output of the last task"),
            Command::new(
                PANEL_TERMINAL,
                "Panel: Terminal",
                "View",
                Some("Ctrl+Shift+T"),
            )
            .describes("Show the integrated terminal, rooted at the project"),
            Command::new(PANEL_DEBUG_CONSOLE, "Panel: Debug Console", "View", None)
                .describes("Show messages from the debug-adapter preview"),
            Command::new(TERMINAL_NEW, "Terminal: New Session", "Terminal", None)
                .describes("Start another shell in the project root"),
            Command::new(TERMINAL_CLOSE, "Terminal: Close Session", "Terminal", None)
                .describes("Close the active shell and its processes"),
            Command::new(TERMINAL_NEXT, "Terminal: Next Session", "Terminal", None)
                .describes("Switch to the next terminal session"),
            Command::new(PANEL_CLEAR, "Panel: Clear", "View", None)
                .describes("Clear the output or the debug console"),
            Command::new(PANEL_GROW, "Panel: Grow", "View", None)
                .describes("Make the bottom panel taller"),
            Command::new(PANEL_SHRINK, "Panel: Shrink", "View", None)
                .describes("Make the bottom panel shorter"),
            Command::new(TOGGLE_HIDDEN, "Toggle Hidden Files", "View", None)
                .describes("Show or hide dotfiles and ignored directories"),
            Command::new(
                TOGGLE_INLINE_DIAGNOSTICS,
                "Toggle Inline Diagnostics",
                "View",
                Some("Alt+I"),
            )
            .describes("Show or hide diagnostic messages at the end of each line"),
            Command::new(TOGGLE_WRAP, "Toggle Soft Wrap", "View", Some("Alt+Z"))
                .describes("Wrap long lines to the width of the editor"),
            Command::new(FOLD_TOGGLE, "Toggle Fold", "View", Some("Ctrl+K z"))
                .describes("Collapse or expand the fold at the cursor")
                .needs_doc(),
            Command::new(FOLD_CLOSE, "Fold at Cursor", "View", Some("Ctrl+K c"))
                .describes("Collapse the fold at the cursor")
                .needs_doc(),
            Command::new(FOLD_OPEN, "Unfold at Cursor", "View", Some("Ctrl+K o"))
                .describes("Expand the fold at the cursor")
                .needs_doc(),
            Command::new(FOLD_ALL, "Fold All", "View", Some("Ctrl+K 0"))
                .describes("Collapse every fold in the file")
                .needs_doc(),
            Command::new(UNFOLD_ALL, "Unfold All", "View", Some("Ctrl+K j"))
                .describes("Expand every fold in the file")
                .needs_doc(),
            Command::new(REFRESH, "Refresh File Tree", "View", Some("F5"))
                .describes("Re-read the project tree and git status"),
            Command::new(SPLIT, "Split Editor", "View", Some("Alt+V"))
                .describes("Show two files side by side"),
            Command::new(FOCUS_PANE, "Focus Other Pane", "View", Some("Alt+O"))
                .describes("Move editing focus between the two panes")
                .needs_doc(),
            Command::new(FILTER_TREE, "Filter File Tree", "View", Some("/"))
                .describes("Fuzzy-filter the project files from the sidebar"),
            Command::new(NEXT_TAB, "Next Tab", "View", Some("Ctrl+Tab"))
                .describes("Switch to the next open tab"),
            Command::new(PREV_TAB, "Previous Tab", "View", Some("Ctrl+Shift+Tab"))
                .describes("Switch to the previous open tab"),
            Command::new(PALETTE, "Command Palette", "View", Some("Ctrl+Shift+P"))
                .describes("Search every command Kemori offers"),
            Command::new(HELP, "Keyboard Shortcuts", "Help", Some("F1"))
                .describes("Show every shortcut at a glance"),
            Command::new(SETTINGS, "Settings", "General", None)
                .describes("Adjust Kemori's appearance, editor and completion preferences"),
            Command::new(TRUST_WORKSPACE, "Trust This Project", "Workspace", None)
                .describes("Allow this project's tasks, terminal and debugger to run"),
            Command::new(REVOKE_TRUST, "Revoke Workspace Trust", "Workspace", None)
                .describes("Ask again before running this project's code"),
        ];
        CommandRegistry { commands }
    }

    pub fn all(&self) -> &[Command] {
        &self.commands
    }

    pub fn get(&self, id: &str) -> Option<&Command> {
        self.commands.iter().find(|c| c.id == id)
    }
}

include!("keys.rs");

#[cfg(test)]
mod tests;
