//! Jump history and breadcrumb/outline context.

use super::*;
use crate::language::symbols::{Symbol, SymbolKind};

/// One point in the navigation history.
#[derive(Clone)]
pub(super) struct JumpLocation {
    pub(super) path: PathBuf,
    pub(super) cursor: Position,
    pub(super) selection: Option<Selection>,
    pub(super) scroll_top: usize,
    pub(super) scroll_left: usize,
    pub(super) scroll_subline: usize,
}

/// One row in the persistent document outline.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutlineEntry {
    pub name: String,
    pub kind: SymbolKind,
    pub current: bool,
}

/// Bounded history plus the breadcrumb symbol cache.
#[derive(Default)]
pub(super) struct NavigationState {
    pub(super) back: Vec<JumpLocation>,
    pub(super) forward: Vec<JumpLocation>,
    pub(super) outline_cache: Option<(Option<PathBuf>, u64, Vec<Symbol>)>,
}

impl App {
    /// Record the active cursor before a navigation jump.
    pub(super) fn record_jump(&mut self) {
        let Some(location) = self.current_jump() else {
            return;
        };
        if let Some(last) = self.nav.back.last()
            && last.path == location.path
            && last.cursor == location.cursor
            && last.selection == location.selection
        {
            return;
        }
        self.nav.back.push(location);
        if self.nav.back.len() > 100 {
            self.nav.back.remove(0);
        }
        self.nav.forward.clear();
    }

    /// Return to the previous jump target.
    pub(super) fn jump_back(&mut self) {
        let Some(target) = self.nav.back.pop() else {
            self.set_status("No earlier location");
            return;
        };
        if let Some(current) = self.current_jump() {
            self.nav.forward.push(current);
            if self.nav.forward.len() > 100 {
                self.nav.forward.remove(0);
            }
        }
        self.restore_jump(target);
        self.set_status("Jumped back");
    }

    /// Return to the next jump target after going back.
    pub(super) fn jump_forward(&mut self) {
        let Some(target) = self.nav.forward.pop() else {
            self.set_status("No later location");
            return;
        };
        if let Some(current) = self.current_jump() {
            self.nav.back.push(current);
            if self.nav.back.len() > 100 {
                self.nav.back.remove(0);
            }
        }
        self.restore_jump(target);
        self.set_status("Jumped forward");
    }

    /// Clear history when the workspace changes.
    pub(super) fn reset_jump_history(&mut self) {
        self.nav.back.clear();
        self.nav.forward.clear();
        self.nav.outline_cache = None;
    }

    fn current_jump(&self) -> Option<JumpLocation> {
        let doc = self.editor.active_document()?;
        let path = doc.buffer.path.clone()?;
        Some(JumpLocation {
            path,
            cursor: doc.cursor,
            selection: doc.selection,
            scroll_top: doc.scroll_top,
            scroll_left: doc.scroll_left,
            scroll_subline: doc.scroll_subline,
        })
    }

    fn restore_jump(&mut self, location: JumpLocation) {
        self.open_path(location.path);
        if let Some(doc) = self.editor.active_document_mut() {
            doc.cursor = location.cursor;
            doc.selection = location.selection;
            doc.scroll_top = location.scroll_top;
            doc.scroll_left = location.scroll_left;
            doc.scroll_subline = location.scroll_subline;
            doc.preferred_col = None;
            doc.cursors.clear();
        }
        self.focus = Focus::Editor;
    }

    /// Path components plus the enclosing provider symbol, for the breadcrumb row.
    pub fn active_breadcrumbs(&mut self) -> Vec<String> {
        let Some((path, symbols, row)) = self.outline_context() else {
            return Vec::new();
        };
        let mut crumbs = Vec::new();
        if let Some(path) = &path {
            let relative = self.workspace.relative_path(path);
            crumbs.extend(
                relative
                    .split(std::path::MAIN_SEPARATOR)
                    .filter(|part| !part.is_empty())
                    .map(str::to_string),
            );
        }
        if let Some(symbol) = enclosing_symbol(&symbols, row) {
            crumbs.push(symbol.name.clone());
        }
        crumbs
    }

    /// Symbols for the active document, with the enclosing one marked current.
    pub fn active_outline(&mut self) -> Vec<OutlineEntry> {
        let Some((_, symbols, row)) = self.outline_context() else {
            return Vec::new();
        };
        let current = enclosing_symbol(&symbols, row).map(|symbol| symbol.line);
        symbols
            .into_iter()
            .map(|symbol| OutlineEntry {
                current: Some(symbol.line) == current,
                name: symbol.name,
                kind: symbol.kind,
            })
            .collect()
    }

    fn outline_context(&mut self) -> Option<(Option<PathBuf>, Vec<Symbol>, usize)> {
        let (path, version, language, cursor) = self.editor.active_document().map(|doc| {
            (
                doc.buffer.path.clone(),
                doc.buffer.version,
                doc.buffer.language,
                doc.cursor,
            )
        })?;
        let stale =
            !self
                .nav
                .outline_cache
                .as_ref()
                .is_some_and(|(cached_path, cached_version, _)| {
                    *cached_path == path && *cached_version == version
                });
        if stale {
            let text = self
                .editor
                .active_document()
                .map(|doc| doc.buffer.text())
                .unwrap_or_default();
            let symbols = self.language.provider(language).symbols(&text);
            self.nav.outline_cache = Some((path.clone(), version, symbols));
        }
        let symbols = self.nav.outline_cache.as_ref()?.2.clone();
        Some((path, symbols, cursor.row))
    }
}

fn enclosing_symbol(symbols: &[Symbol], row: usize) -> Option<&Symbol> {
    symbols
        .iter()
        .filter(|symbol| symbol.line <= row)
        .max_by_key(|symbol| symbol.line)
}
