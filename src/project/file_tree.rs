//! A lazily-loaded file tree.
//!
//! Children are only read from disk when a directory is expanded. This keeps
//! opening a large project fast and predictable.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use crate::filesystem::gitignore::Gitignore;
use crate::filesystem::{self, EntryInfo};

/// A row in the flattened, currently-visible tree.
#[derive(Clone, Debug)]
pub struct VisibleEntry {
    pub path: PathBuf,
    pub name: String,
    pub depth: usize,
    pub is_dir: bool,
    pub expanded: bool,
}

/// A lazy view of a project directory.
pub struct FileTree {
    root: PathBuf,
    /// Every workspace folder, primary first. A single root renders its
    /// children directly; multiple roots add a collapsible row per folder.
    roots: Vec<PathBuf>,
    expanded: HashSet<PathBuf>,
    cache: HashMap<PathBuf, Vec<EntryInfo>>,
    visible: Vec<VisibleEntry>,
    /// Ignore rules from each root's `.gitignore` files.
    ignores: HashMap<PathBuf, Gitignore>,
    /// Currently highlighted row.
    pub selected: usize,
    /// Whether dotfiles and ignored directories are shown.
    pub show_hidden: bool,
}

impl FileTree {
    /// Build a tree rooted at `root`, with the root expanded.
    pub fn new(root: &Path) -> Self {
        let mut tree = FileTree {
            root: root.to_path_buf(),
            roots: vec![root.to_path_buf()],
            expanded: HashSet::new(),
            cache: HashMap::new(),
            visible: Vec::new(),
            ignores: HashMap::from([(root.to_path_buf(), Gitignore::load(root))]),
            selected: 0,
            show_hidden: false,
        };
        tree.expanded.insert(root.to_path_buf());
        tree.rebuild();
        tree
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Every workspace folder, primary first.
    pub fn roots(&self) -> &[PathBuf] {
        &self.roots
    }

    /// Replace the set of workspace folders. The first root becomes primary.
    ///
    /// Missing directories are ignored, duplicates are removed, and each root
    /// starts out expanded so a newly added folder is immediately visible.
    pub fn set_roots(&mut self, roots: &[PathBuf]) {
        let mut unique: Vec<PathBuf> = Vec::new();
        for root in roots {
            if !root.is_dir() {
                continue;
            }
            let root = root.canonicalize().unwrap_or_else(|_| root.clone());
            if !unique.contains(&root) {
                unique.push(root);
            }
        }
        if unique.is_empty() {
            unique.push(self.root.clone());
        }
        self.root = unique[0].clone();
        self.roots = unique;
        self.cache.clear();
        self.ignores.clear();
        for root in &self.roots {
            self.ignores.insert(root.clone(), Gitignore::load(root));
            self.expanded.insert(root.clone());
        }
        self.selected = 0;
        self.rebuild();
    }

    pub fn entries(&self) -> &[VisibleEntry] {
        &self.visible
    }

    pub fn is_empty(&self) -> bool {
        self.visible.is_empty()
    }

    pub fn selected_entry(&self) -> Option<&VisibleEntry> {
        self.visible.get(self.selected)
    }

    /// Toggle visibility of dotfiles and ignored directories.
    pub fn toggle_hidden(&mut self) {
        self.show_hidden = !self.show_hidden;
        self.cache.clear();
        self.rebuild();
    }

    /// Drop all cached directory listings, reload ignore rules and re-read the
    /// visible tree.
    pub fn refresh(&mut self) {
        self.cache.clear();
        self.ignores.clear();
        for root in &self.roots {
            self.ignores.insert(root.clone(), Gitignore::load(root));
        }
        self.rebuild();
    }

    /// The directories currently expanded.
    pub fn expanded_paths(&self) -> Vec<PathBuf> {
        self.expanded.iter().cloned().collect()
    }

    /// Replace the expanded set and rebuild the visible tree. The root is
    /// always expanded; paths outside the project are ignored.
    pub fn set_expanded(&mut self, paths: &[PathBuf]) {
        self.expanded.clear();
        self.expanded.insert(self.root.clone());
        for path in paths {
            let inside = self.roots.iter().any(|root| path.starts_with(root));
            if inside && path.is_dir() {
                self.expanded.insert(path.clone());
            }
        }
        self.refresh();
    }

    /// Select a visible row by index, clamped to the list.
    pub fn select_index(&mut self, index: usize) {
        if !self.visible.is_empty() {
            self.selected = index.min(self.visible.len() - 1);
        }
    }

    pub fn select_up(&mut self) {
        if self.selected > 0 {
            self.selected -= 1;
        }
    }

    pub fn select_down(&mut self) {
        if self.selected + 1 < self.visible.len() {
            self.selected += 1;
        }
    }

    /// Select the row for `path` if it is visible.
    pub fn select_path(&mut self, path: &Path) {
        if let Some(idx) = self.visible.iter().position(|e| e.path == path) {
            self.selected = idx;
        }
    }

    /// Expand the selected directory, or return the file to open.
    pub fn activate_selected(&mut self) -> Option<PathBuf> {
        let entry = self.visible.get(self.selected)?.clone();
        if entry.is_dir {
            self.toggle_dir(&entry.path);
            None
        } else {
            Some(entry.path)
        }
    }

    /// Collapse the selected directory, or move to the parent directory.
    pub fn collapse_selected(&mut self) {
        let Some(entry) = self.visible.get(self.selected).cloned() else {
            return;
        };
        if entry.is_dir && entry.expanded {
            self.toggle_dir(&entry.path);
        } else if let Some(parent) = entry.path.parent()
            && self
                .root_for(&entry.path)
                .is_some_and(|root| parent.starts_with(root))
        {
            self.select_path(parent);
        }
    }

    fn toggle_dir(&mut self, path: &Path) {
        if !self.expanded.remove(path) {
            self.expanded.insert(path.to_path_buf());
        }
        self.rebuild();
    }

    fn rebuild(&mut self) {
        self.visible.clear();
        if self.roots.len() <= 1 {
            let root = self.root.clone();
            self.visit(&root, 0);
        } else {
            for root in self.roots.clone() {
                let expanded = self.expanded.contains(&root);
                self.visible.push(VisibleEntry {
                    path: root.clone(),
                    name: folder_name(&root),
                    depth: 0,
                    is_dir: true,
                    expanded,
                });
                if expanded {
                    self.visit(&root, 1);
                }
            }
        }
        if self.selected >= self.visible.len() {
            self.selected = self.visible.len().saturating_sub(1);
        }
    }

    fn visit(&mut self, dir: &Path, depth: usize) {
        let children = self.children(dir).to_vec();
        for entry in children {
            let expanded = entry.is_dir && self.expanded.contains(&entry.path);
            self.visible.push(VisibleEntry {
                path: entry.path.clone(),
                name: entry.name.clone(),
                depth,
                is_dir: entry.is_dir,
                expanded,
            });
            if expanded {
                self.visit(&entry.path, depth + 1);
            }
        }
    }

    fn children(&mut self, dir: &Path) -> &[EntryInfo] {
        if !self.cache.contains_key(dir) {
            let entries = filesystem::read_dir_sorted(dir)
                .unwrap_or_default()
                .into_iter()
                .filter(|e| self.show_entry(e))
                .collect();
            self.cache.insert(dir.to_path_buf(), entries);
        }
        &self.cache[dir]
    }

    fn show_entry(&self, entry: &EntryInfo) -> bool {
        if self.show_hidden {
            return true;
        }
        if entry.name.starts_with('.') {
            return false;
        }
        if entry.is_dir && filesystem::is_ignored_dir(&entry.name) {
            return false;
        }
        match self
            .root_for(&entry.path)
            .and_then(|root| self.ignores.get(root))
        {
            Some(ignore) => !ignore.is_ignored(&entry.path, entry.is_dir),
            None => true,
        }
    }

    /// The workspace folder containing `path`, preferring the deepest one.
    pub fn root_for(&self, path: &Path) -> Option<&Path> {
        self.roots
            .iter()
            .filter(|root| path.starts_with(root))
            .max_by_key(|root| root.components().count())
            .map(PathBuf::as_path)
    }
}

fn folder_name(root: &Path) -> String {
    root.file_name()
        .and_then(|name| name.to_str())
        .map(str::to_string)
        .unwrap_or_else(|| root.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn temp_project(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("kemori-tree-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("src")).unwrap();
        fs::create_dir_all(dir.join("generated")).unwrap();
        fs::write(dir.join(".gitignore"), "generated/\n*.tmp\n").unwrap();
        fs::write(dir.join("src/main.rs"), "").unwrap();
        fs::write(dir.join("notes.tmp"), "").unwrap();
        dir
    }

    fn names(tree: &FileTree) -> Vec<String> {
        tree.entries().iter().map(|e| e.name.clone()).collect()
    }

    #[test]
    fn hides_gitignored_entries() {
        let dir = temp_project("ignore");
        let tree = FileTree::new(&dir);
        let names = names(&tree);
        assert!(names.iter().any(|n| n == "src"));
        assert!(!names.iter().any(|n| n == "generated"));
        assert!(!names.iter().any(|n| n == "notes.tmp"));
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn multiple_roots_render_each_folder_and_its_files() {
        let base = std::env::temp_dir().join(format!("kemori-tree-multi-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let first = base.join("first");
        let second = base.join("second");
        fs::create_dir_all(&first).unwrap();
        fs::create_dir_all(&second).unwrap();
        fs::write(first.join("one.rs"), "").unwrap();
        fs::write(second.join("two.rs"), "").unwrap();
        let first = first.canonicalize().unwrap();
        let second = second.canonicalize().unwrap();

        let mut tree = FileTree::new(&first);
        tree.set_roots(&[first.clone(), second.clone()]);
        let shown = names(&tree);
        assert!(shown.contains(&"first".to_string()));
        assert!(shown.contains(&"second".to_string()));
        assert!(shown.contains(&"one.rs".to_string()));
        assert!(shown.contains(&"two.rs".to_string()));
        assert_eq!(
            tree.root_for(&second.join("two.rs")),
            Some(second.as_path())
        );

        // Collapsing second hides its files but keeps its folder row.
        tree.set_expanded(std::slice::from_ref(&first));
        let shown = names(&tree);
        assert!(shown.contains(&"second".to_string()));
        assert!(!shown.contains(&"two.rs".to_string()));

        fs::remove_dir_all(&base).ok();
    }

    #[test]
    fn toggling_hidden_reveals_ignored_entries() {
        let dir = temp_project("toggle");
        let mut tree = FileTree::new(&dir);
        tree.toggle_hidden();
        let names = names(&tree);
        assert!(names.iter().any(|n| n == "generated"));
        assert!(names.iter().any(|n| n == "notes.tmp"));
        fs::remove_dir_all(&dir).ok();
    }
}
