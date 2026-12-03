//! Applying parsed command-line options to a running app.

use super::*;

impl App {
    /// Open or prepare whatever the command line asked for.
    pub(crate) fn apply_cli(&mut self, cli: &crate::cli::Cli) {
        self.lsp_disabled = cli.no_lsp;
        let Some(target) = &cli.target else {
            if cli.diff {
                self.queue_cli_changed_files();
            }
            return;
        };
        let path = target
            .path
            .canonicalize()
            .unwrap_or_else(|_| target.path.clone());
        if cli.diff {
            if !path.exists() {
                self.set_error(format!("{} does not exist", path.display()));
                return;
            }
            if path.is_file() {
                self.show_diff(path, None);
            } else {
                self.open_target(path);
                self.queue_cli_changed_files();
            }
            return;
        }
        if target.line.is_some() || cli.wait {
            self.open_cli_target(path, target.position());
        }
    }

    /// Ask for a fresh git snapshot, then show the changed-files picker.
    fn queue_cli_changed_files(&mut self) {
        self.pending_cli_changed_files = true;
        self.request_git_refresh();
    }

    /// Open a CLI target directly, preserving an optional cursor position.
    pub(super) fn open_cli_target(&mut self, path: PathBuf, position: Option<(usize, usize)>) {
        if !path.exists() {
            self.set_error(format!("{} does not exist", path.display()));
            return;
        }
        let is_file = path.is_file();
        if position.is_some() && !is_file {
            self.set_error("Line positions require a file, not a project");
            return;
        }
        self.open_target(path);
        if is_file && let Some((row, column)) = position {
            self.jump_to(Position::new(row, column));
        }
    }
}
