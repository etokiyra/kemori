//! The expandable variable tree shown by **Debug: Variables…**.
//!
//! Scopes are the roots; a variable with a DAP `variablesReference` can be
//! expanded on demand. Children are fetched asynchronously with the rest of the
//! debugger, so the tree never blocks the event loop.

use super::*;
use crate::app::debug::DebugStatus;
use crate::app::overlay::Overlay;

/// One scope or variable row in the tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VariableEntry {
    pub name: String,
    pub value: String,
    pub kind: String,
    /// The DAP handle for this entry's children; zero means a leaf.
    pub reference: i64,
    pub depth: usize,
    pub parent: Option<usize>,
    pub children: Vec<usize>,
    pub expanded: bool,
    /// Whether a `variables` request for this entry has answered.
    pub loaded: bool,
}

/// The debugger's variable tree, surviving while the overlay is closed.
#[derive(Clone, Debug, Default)]
pub struct VariableTree {
    entries: Vec<VariableEntry>,
    roots: Vec<usize>,
    visible: Vec<usize>,
    /// Selected row in [`VariableTree::visible`].
    pub selected: usize,
}

impl VariableTree {
    /// Remove every node, for a new stop or an ended session.
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// The entry indices currently on screen, in row order.
    pub fn visible(&self) -> &[usize] {
        &self.visible
    }

    pub fn entry(&self, index: usize) -> Option<&VariableEntry> {
        self.entries.get(index)
    }

    pub fn selected_index(&self) -> Option<usize> {
        self.visible.get(self.selected).copied()
    }

    pub fn selected_entry(&self) -> Option<&VariableEntry> {
        self.selected_index().and_then(|index| self.entry(index))
    }

    /// Add a scope as a root. The caller then requests its variables.
    pub fn add_scope(&mut self, name: impl Into<String>, reference: i64) -> usize {
        let index = self.entries.len();
        self.entries.push(VariableEntry {
            name: name.into(),
            value: String::new(),
            kind: String::new(),
            reference,
            depth: 0,
            parent: None,
            children: Vec::new(),
            // Scopes are fetched immediately, so they start open.
            expanded: true,
            loaded: false,
        });
        self.roots.push(index);
        self.rebuild();
        index
    }

    /// Add a variable below `parent`.
    pub fn add_child(
        &mut self,
        parent: usize,
        name: impl Into<String>,
        value: impl Into<String>,
        kind: impl Into<String>,
        reference: i64,
    ) -> usize {
        let depth = self
            .entries
            .get(parent)
            .map(|entry| entry.depth + 1)
            .unwrap_or(0);
        let index = self.entries.len();
        self.entries.push(VariableEntry {
            name: name.into(),
            value: value.into(),
            kind: kind.into(),
            reference,
            depth,
            parent: Some(parent),
            children: Vec::new(),
            expanded: false,
            loaded: false,
        });
        if let Some(entry) = self.entries.get_mut(parent) {
            entry.children.push(index);
        }
        self.rebuild();
        index
    }

    /// Mark an entry's `variables` response as received.
    pub fn mark_loaded(&mut self, index: usize) {
        if let Some(entry) = self.entries.get_mut(index) {
            entry.loaded = true;
        }
    }

    /// Expand an entry whose children are already loaded.
    pub fn expand_loaded(&mut self, index: usize) {
        if let Some(entry) = self.entries.get_mut(index) {
            entry.expanded = true;
        }
        self.rebuild();
    }

    /// Open an entry while its children are being fetched.
    pub fn begin_fetch(&mut self, index: usize) {
        if let Some(entry) = self.entries.get_mut(index) {
            entry.expanded = true;
        }
        self.rebuild();
    }

    pub fn collapse(&mut self, index: usize) {
        if let Some(entry) = self.entries.get_mut(index) {
            entry.expanded = false;
        }
        self.rebuild();
    }

    pub fn parent_of(&self, index: usize) -> Option<usize> {
        self.entries.get(index).and_then(|entry| entry.parent)
    }

    pub fn first_child(&self, index: usize) -> Option<usize> {
        self.entries
            .get(index)
            .and_then(|entry| entry.children.first().copied())
    }

    pub fn select_entry(&mut self, index: usize) {
        if let Some(row) = self.visible.iter().position(|&visible| visible == index) {
            self.selected = row;
        }
    }

    pub fn move_up(&mut self) {
        self.selected = self.selected.saturating_sub(1);
    }

    pub fn move_down(&mut self) {
        if self.selected + 1 < self.visible.len() {
            self.selected += 1;
        }
    }

    fn rebuild(&mut self) {
        self.visible.clear();
        let roots = self.roots.clone();
        for root in roots {
            push_visible(&self.entries, root, &mut self.visible);
        }
        if self.visible.is_empty() {
            self.selected = 0;
        } else if self.selected >= self.visible.len() {
            self.selected = self.visible.len() - 1;
        }
    }
}

fn push_visible(entries: &[VariableEntry], index: usize, out: &mut Vec<usize>) {
    let Some(entry) = entries.get(index) else {
        return;
    };
    out.push(index);
    if entry.expanded {
        for &child in &entry.children {
            push_visible(entries, child, out);
        }
    }
}

impl App {
    /// Open the tree, or explain why there is nothing to inspect.
    pub(super) fn debug_variables_view(&mut self) {
        if self.debug.session.is_none() || self.debug.status != DebugStatus::Stopped {
            self.set_status("No variables — the debugger is not stopped");
            return;
        }
        self.overlay = Overlay::Variables;
    }

    /// Keyboard handling for the variable tree overlay.
    pub(super) fn handle_variables_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') => self.overlay = Overlay::None,
            KeyCode::Up | KeyCode::Char('k') => self.debug.variable_tree.move_up(),
            KeyCode::Down | KeyCode::Char('j') => self.debug.variable_tree.move_down(),
            KeyCode::Right | KeyCode::Char('l') | KeyCode::Enter => self.expand_variable(),
            KeyCode::Left | KeyCode::Char('h') => self.collapse_variable(),
            KeyCode::Char('r') => self.refresh_variables(),
            KeyCode::Char('c') => self.copy_variable(),
            _ => {}
        }
    }

    /// Expand the selected entry, or move into it when it is already open.
    pub(super) fn expand_variable(&mut self) {
        let Some(index) = self.debug.variable_tree.selected_index() else {
            return;
        };
        let Some(entry) = self.debug.variable_tree.entry(index) else {
            return;
        };
        let reference = entry.reference;
        let expanded = entry.expanded;
        let loaded = entry.loaded;
        if reference == 0 {
            return;
        }
        if expanded {
            if let Some(child) = self.debug.variable_tree.first_child(index) {
                self.debug.variable_tree.select_entry(child);
            }
            return;
        }
        if loaded {
            self.debug.variable_tree.expand_loaded(index);
            return;
        }
        let Some(session) = self.debug.session.as_mut() else {
            return;
        };
        match session.variables(reference) {
            Ok(id) => {
                self.debug.variable_tree.begin_fetch(index);
                self.debug.pending_variable_children.insert(id, index);
            }
            Err(err) => self.debug_fail(&err),
        }
    }

    fn collapse_variable(&mut self) {
        let Some(index) = self.debug.variable_tree.selected_index() else {
            return;
        };
        let expanded = self
            .debug
            .variable_tree
            .entry(index)
            .is_some_and(|entry| entry.expanded);
        if expanded {
            self.debug.variable_tree.collapse(index);
        } else if let Some(parent) = self.debug.variable_tree.parent_of(index) {
            self.debug.variable_tree.select_entry(parent);
        }
    }

    fn refresh_variables(&mut self) {
        let Some(frame) = self.debug.frames.first() else {
            self.set_status("No stack frame — the debugger is not stopped");
            return;
        };
        if let Some(session) = self.debug.session.as_mut()
            && let Err(err) = session.scopes(frame.id)
        {
            self.debug_fail(&err);
        }
    }

    fn copy_variable(&mut self) {
        let Some(entry) = self.debug.variable_tree.selected_entry() else {
            return;
        };
        let text = entry.value.clone();
        let name = entry.name.clone();
        if text.is_empty() {
            self.set_status(format!("{name} has no value to copy"));
            return;
        }
        self.clipboard = text.clone();
        crate::terminal::set_clipboard(&text);
        self.set_status(format!("Copied {name}"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_tree() -> VariableTree {
        let mut tree = VariableTree::default();
        let scope = tree.add_scope("Locals", 5);
        tree.add_child(scope, "count", "3", "int", 0);
        let object = tree.add_child(scope, "user", "{...}", "User", 9);
        tree.begin_fetch(object);
        tree.add_child(object, "name", "Ada", "String", 0);
        tree.mark_loaded(object);
        tree
    }

    #[test]
    fn expands_and_collapses_nested_rows() {
        let mut tree = sample_tree();
        assert_eq!(tree.visible().len(), 4, "scope plus every loaded child");
        tree.select_entry(2);
        assert_eq!(tree.selected_entry().unwrap().name, "user");
        tree.collapse(2);
        assert_eq!(tree.visible().len(), 3);
        assert_eq!(tree.selected_entry().unwrap().name, "user");
        tree.expand_loaded(2);
        assert_eq!(tree.visible().len(), 4);
    }

    #[test]
    fn selection_stays_inside_the_visible_rows() {
        let mut tree = sample_tree();
        for _ in 0..20 {
            tree.move_down();
        }
        assert_eq!(tree.selected_entry().unwrap().name, "name");
        for _ in 0..20 {
            tree.move_up();
        }
        assert_eq!(tree.selected_entry().unwrap().name, "Locals");
    }

    #[test]
    fn scope_children_start_hidden_until_added() {
        let mut tree = VariableTree::default();
        let scope = tree.add_scope("Globals", 3);
        assert!(tree.entry(scope).unwrap().expanded);
        assert!(!tree.entry(scope).unwrap().loaded);
        tree.add_child(scope, "g", "1", "int", 0);
        assert_eq!(tree.visible().len(), 2);
    }
}
