//! Workspaces and projects.
//!
//! Kemori treats files as living inside projects. A [`Project`] is the directory
//! that establishes language context, discovered by walking up from the file or
//! directory the user opened.

pub mod create;
pub mod file_tree;
pub mod tasks;

use std::path::{Path, PathBuf};

use crate::git::GitInfo;
use crate::language::id::LanguageId;
use file_tree::FileTree;

/// The kind of project, inferred from its marker files.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProjectKind {
    Rust,
    Go,
    Python,
    Java,
    CSharp,
    Php,
    Lua,
    Kotlin,
    Ruby,
    Elixir,
    Dart,
    Swift,
    Perl,
    Nix,
    Zig,
    R,
    Scala,
    Haskell,
    Julia,
    Clojure,
    Erlang,
    Generic,
}

/// Every marker Kemori knows about, paired with the project kind it implies.
pub const KNOWN_MARKERS: &[(&str, ProjectKind)] = &[
    ("Cargo.toml", ProjectKind::Rust),
    ("Cargo.lock", ProjectKind::Rust),
    ("go.mod", ProjectKind::Go),
    ("go.sum", ProjectKind::Go),
    ("pyproject.toml", ProjectKind::Python),
    ("setup.py", ProjectKind::Python),
    ("requirements.txt", ProjectKind::Python),
    ("Pipfile", ProjectKind::Python),
    ("pom.xml", ProjectKind::Java),
    ("build.gradle", ProjectKind::Java),
    ("build.gradle.kts", ProjectKind::Kotlin),
    ("settings.gradle", ProjectKind::Java),
    ("settings.gradle.kts", ProjectKind::Kotlin),
    ("global.json", ProjectKind::CSharp),
    ("composer.json", ProjectKind::Php),
    (".luarc.json", ProjectKind::Lua),
    ("Gemfile", ProjectKind::Ruby),
    ("Rakefile", ProjectKind::Ruby),
    (".ruby-version", ProjectKind::Ruby),
    ("mix.exs", ProjectKind::Elixir),
    ("pubspec.yaml", ProjectKind::Dart),
    ("Package.swift", ProjectKind::Swift),
    ("cpanfile", ProjectKind::Perl),
    ("Makefile.PL", ProjectKind::Perl),
    ("flake.nix", ProjectKind::Nix),
    ("default.nix", ProjectKind::Nix),
    ("shell.nix", ProjectKind::Nix),
    ("build.zig", ProjectKind::Zig),
    ("DESCRIPTION", ProjectKind::R),
    ("build.sbt", ProjectKind::Scala),
    ("build.sc", ProjectKind::Scala),
    ("stack.yaml", ProjectKind::Haskell),
    ("cabal.project", ProjectKind::Haskell),
    ("package.yaml", ProjectKind::Haskell),
    ("hie.yaml", ProjectKind::Haskell),
    ("Project.toml", ProjectKind::Julia),
    ("JuliaProject.toml", ProjectKind::Julia),
    ("deps.edn", ProjectKind::Clojure),
    ("project.clj", ProjectKind::Clojure),
    ("shadow-cljs.edn", ProjectKind::Clojure),
    ("bb.edn", ProjectKind::Clojure),
    ("rebar.config", ProjectKind::Erlang),
    ("erlang.mk", ProjectKind::Erlang),
    ("Emakefile", ProjectKind::Erlang),
];

/// Markers identified by a file-name suffix rather than an exact name, which
/// need a directory listing to detect (`MyApp.csproj`, `App.sln`).
pub const KNOWN_SUFFIX_MARKERS: &[(&str, ProjectKind)] = &[
    (".csproj", ProjectKind::CSharp),
    (".sln", ProjectKind::CSharp),
    (".Rproj", ProjectKind::R),
    (".cabal", ProjectKind::Haskell),
];

impl ProjectKind {
    pub fn label(self) -> &'static str {
        match self {
            ProjectKind::Rust => "Rust",
            ProjectKind::Go => "Go",
            ProjectKind::Python => "Python",
            ProjectKind::Java => "Java",
            ProjectKind::CSharp => "C#",
            ProjectKind::Php => "PHP",
            ProjectKind::Lua => "Lua",
            ProjectKind::Kotlin => "Kotlin",
            ProjectKind::Ruby => "Ruby",
            ProjectKind::Elixir => "Elixir",
            ProjectKind::Dart => "Dart",
            ProjectKind::Swift => "Swift",
            ProjectKind::Perl => "Perl",
            ProjectKind::Nix => "Nix",
            ProjectKind::Zig => "Zig",
            ProjectKind::R => "R",
            ProjectKind::Scala => "Scala",
            ProjectKind::Haskell => "Haskell",
            ProjectKind::Julia => "Julia",
            ProjectKind::Clojure => "Clojure",
            ProjectKind::Erlang => "Erlang",
            ProjectKind::Generic => "Workspace",
        }
    }

    pub fn language(self) -> LanguageId {
        match self {
            ProjectKind::Rust => LanguageId::Rust,
            ProjectKind::Go => LanguageId::Go,
            ProjectKind::Python => LanguageId::Python,
            ProjectKind::Java => LanguageId::Java,
            ProjectKind::CSharp => LanguageId::CSharp,
            ProjectKind::Php => LanguageId::Php,
            ProjectKind::Lua => LanguageId::Lua,
            ProjectKind::Kotlin => LanguageId::Kotlin,
            ProjectKind::Ruby => LanguageId::Ruby,
            ProjectKind::Elixir => LanguageId::Elixir,
            ProjectKind::Dart => LanguageId::Dart,
            ProjectKind::Swift => LanguageId::Swift,
            ProjectKind::Perl => LanguageId::Perl,
            ProjectKind::Nix => LanguageId::Nix,
            ProjectKind::Zig => LanguageId::Zig,
            ProjectKind::R => LanguageId::R,
            ProjectKind::Scala => LanguageId::Scala,
            ProjectKind::Haskell => LanguageId::Haskell,
            ProjectKind::Julia => LanguageId::Julia,
            ProjectKind::Clojure => LanguageId::Clojure,
            ProjectKind::Erlang => LanguageId::Erlang,
            ProjectKind::Generic => LanguageId::Unknown,
        }
    }
}

/// A detected project.
#[derive(Clone, Debug)]
pub struct Project {
    pub root: PathBuf,
    pub kind: ProjectKind,
    /// Marker file names present at the root.
    pub markers: Vec<String>,
}

impl Project {
    /// Detect the project containing `start`.
    ///
    /// Language markers (`Cargo.toml`, `go.mod`, …) take precedence over the
    /// generic `.git` marker. The nearest ancestor wins.
    pub fn detect(start: &Path) -> Project {
        let start_dir = normalize_start(start);

        // 1. Prefer the nearest language project.
        for ancestor in start_dir.ancestors() {
            let markers = markers_present(ancestor);
            if let Some(kind) = markers.iter().find_map(|m| kind_for_marker(m)) {
                return Project {
                    root: ancestor.to_path_buf(),
                    kind,
                    markers,
                };
            }
        }

        // 2. Fall back to a VCS root, then the starting directory.
        for ancestor in start_dir.ancestors() {
            if ancestor.join(".git").exists() {
                return Project {
                    root: ancestor.to_path_buf(),
                    kind: ProjectKind::Generic,
                    markers: vec![".git".to_string()],
                };
            }
        }

        Project {
            root: start_dir,
            kind: ProjectKind::Generic,
            markers: Vec::new(),
        }
    }

    /// A short description used by the status bar.
    pub fn label(&self) -> String {
        self.kind.label().to_string()
    }
}

/// A project plus the state that surrounds it: file tree and git snapshot.
pub struct Workspace {
    pub project: Project,
    pub tree: FileTree,
    pub git: GitInfo,
    /// Additional folders opened alongside the primary project.
    extra_roots: Vec<PathBuf>,
}

impl Workspace {
    /// Open a workspace rooted at the project containing `start` (or the current
    /// directory when `start` is `None`).
    pub fn open(start: Option<&Path>) -> std::io::Result<Workspace> {
        let start = match start {
            Some(path) => path.to_path_buf(),
            None => std::env::current_dir()?,
        };
        // Work with absolute paths so ancestor walking and git detection behave
        // consistently regardless of how the user invoked Kemori.
        let start = if start.is_absolute() {
            start
        } else {
            std::env::current_dir()?.join(&start)
        };
        let start = start.canonicalize().unwrap_or(start);
        let project = Project::detect(&start);
        let tree = FileTree::new(&project.root);
        // Git status is loaded by the background worker so startup never waits on
        // a potentially slow `git status`.
        let git = GitInfo::default();
        Ok(Workspace {
            project,
            tree,
            git,
            extra_roots: Vec::new(),
        })
    }

    pub fn root(&self) -> &Path {
        &self.project.root
    }

    /// Every folder in this workspace, primary first.
    pub fn roots(&self) -> Vec<PathBuf> {
        let mut roots = Vec::with_capacity(self.extra_roots.len() + 1);
        roots.push(self.root().to_path_buf());
        roots.extend(self.extra_roots.iter().cloned());
        roots
    }

    /// Additional folders, excluding the primary project root.
    pub fn extra_roots(&self) -> &[PathBuf] {
        &self.extra_roots
    }

    pub fn is_multi_root(&self) -> bool {
        !self.extra_roots.is_empty()
    }

    /// Replace the additional folders, keeping the primary root fixed.
    ///
    /// Overlapping folders are skipped: a nested root would duplicate every
    /// file in the tree, search and problems scan.
    pub fn set_extra_roots(&mut self, roots: Vec<PathBuf>) {
        let primary = self.root().to_path_buf();
        let mut accepted: Vec<PathBuf> = Vec::new();
        for root in roots {
            if !root.is_dir() {
                continue;
            }
            let root = root.canonicalize().unwrap_or(root);
            if root == primary
                || root.starts_with(&primary)
                || primary.starts_with(&root)
                || accepted
                    .iter()
                    .any(|other| root.starts_with(other) || other.starts_with(&root))
            {
                continue;
            }
            accepted.push(root);
        }
        self.extra_roots = accepted;
        self.tree.set_roots(&self.roots());
    }

    /// Add one folder, refusing overlaps and duplicates.
    pub fn add_extra_root(&mut self, root: &Path) -> Result<(), String> {
        if !root.is_dir() {
            return Err(format!("{} is not a folder", root.display()));
        }
        let root = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
        if root == self.root()
            || root.starts_with(self.root())
            || self.root().starts_with(&root)
            || self
                .extra_roots
                .iter()
                .any(|other| root.starts_with(other) || other.starts_with(&root))
        {
            return Err("That folder overlaps the workspace".to_string());
        }
        self.extra_roots.push(root);
        self.tree.set_roots(&self.roots());
        Ok(())
    }

    /// Remove an additional folder. The primary root cannot be removed.
    pub fn remove_extra_root(&mut self, root: &Path) -> bool {
        let Some(index) = self
            .extra_roots
            .iter()
            .position(|candidate| candidate == root)
        else {
            return false;
        };
        self.extra_roots.remove(index);
        self.tree.set_roots(&self.roots());
        true
    }

    /// Whether `path` belongs to any workspace folder.
    pub fn contains(&self, path: &Path) -> bool {
        path.starts_with(self.root()) || self.extra_roots.iter().any(|root| path.starts_with(root))
    }

    /// A path relative to whichever workspace folder contains it.
    pub fn relative_path(&self, path: &Path) -> String {
        self.roots()
            .into_iter()
            .filter(|root| path.starts_with(root))
            .max_by_key(|root| root.components().count())
            .and_then(|root| path.strip_prefix(root).ok().map(Path::to_path_buf))
            .unwrap_or_else(|| path.to_path_buf())
            .display()
            .to_string()
    }

    /// Re-read the file tree.
    pub fn refresh(&mut self) {
        self.tree.refresh();
    }

    pub fn marker_names(&self) -> Vec<String> {
        self.project.markers.clone()
    }
}

fn normalize_start(start: &Path) -> PathBuf {
    if start.is_file() {
        start
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."))
    } else {
        start.to_path_buf()
    }
}

fn markers_present(dir: &Path) -> Vec<String> {
    let mut markers: Vec<String> = KNOWN_MARKERS
        .iter()
        .filter(|(name, _)| dir.join(name).exists())
        .map(|(name, _)| (*name).to_string())
        .collect();

    // Suffix markers (`*.csproj`, `*.sln`) need the directory listing.
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            let lower = name.to_ascii_lowercase();
            for (suffix, _) in KNOWN_SUFFIX_MARKERS {
                if lower.ends_with(suffix) {
                    markers.push(name.to_string());
                }
            }
        }
    }
    markers
}

/// The marker file names of the nearest enclosing project for `path`.
///
/// Walks up from `path`'s directory and returns the first directory that
/// declares a known project marker. This lets a file inside a monorepo
/// subproject (`crates/a/Cargo.toml`) get the same corroborating context it
/// would in a single-project checkout. Falls back to `fallback` (usually the
/// workspace root's markers) when nothing is found, so behaviour is unchanged
/// for ordinary workspaces.
pub fn nearest_markers(path: &Path, fallback: &[String]) -> Vec<String> {
    let start = if path.is_dir() {
        Some(path)
    } else {
        path.parent()
    };
    if let Some(start) = start {
        for ancestor in start.ancestors() {
            let markers = markers_present(ancestor);
            if !markers.is_empty() {
                return markers;
            }
        }
    }
    fallback.to_vec()
}

fn kind_for_marker(marker: &str) -> Option<ProjectKind> {
    if let Some((_, kind)) = KNOWN_MARKERS
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(marker))
    {
        return Some(*kind);
    }
    let lower = marker.to_ascii_lowercase();
    KNOWN_SUFFIX_MARKERS
        .iter()
        .find(|(suffix, _)| lower.ends_with(suffix))
        .map(|(_, kind)| *kind)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn adds_and_removes_a_second_workspace_root() {
        let base = std::env::temp_dir().join(format!("kemori-ws-multi-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let first = base.join("first");
        let second = base.join("second");
        fs::create_dir_all(&first).unwrap();
        fs::create_dir_all(&second).unwrap();
        fs::write(first.join("Cargo.toml"), "[package]").unwrap();
        fs::write(second.join("note.txt"), "hello").unwrap();
        let second = second.canonicalize().unwrap();

        let mut workspace = Workspace::open(Some(&first)).unwrap();
        workspace.add_extra_root(&second).unwrap();
        assert!(workspace.is_multi_root());
        assert_eq!(workspace.roots().len(), 2);
        assert!(workspace.contains(&second.join("note.txt")));
        assert_eq!(
            workspace.relative_path(&second.join("note.txt")),
            "note.txt"
        );
        assert!(workspace.add_extra_root(&second).is_err());
        assert!(workspace.remove_extra_root(&second));
        assert!(!workspace.is_multi_root());
        assert!(!workspace.remove_extra_root(&second));

        fs::remove_dir_all(&base).ok();
    }

    #[test]
    fn detects_rust_project_from_nested_file() {
        let dir = std::env::temp_dir().join(format!("kemori-proj-test-{}", std::process::id()));
        let src = dir.join("src");
        fs::create_dir_all(&src).unwrap();
        fs::write(dir.join("Cargo.toml"), "[package]").unwrap();
        let file = src.join("main.rs");
        fs::write(&file, "fn main() {}").unwrap();

        let project = Project::detect(&file);
        assert_eq!(project.kind, ProjectKind::Rust);
        assert_eq!(
            project.root.canonicalize().unwrap(),
            dir.canonicalize().unwrap()
        );

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn detects_java_and_csharp_projects() {
        let dir = std::env::temp_dir().join(format!("kemori-proj-jvm-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        fs::write(dir.join("pom.xml"), "<project/>").unwrap();
        assert_eq!(Project::detect(&dir).kind, ProjectKind::Java);
        assert_eq!(ProjectKind::Java.language(), LanguageId::Java);
        fs::remove_file(dir.join("pom.xml")).unwrap();

        // A `*.csproj` suffix marker is recognised without an exact name.
        fs::write(dir.join("MyApp.csproj"), "<Project/>").unwrap();
        assert_eq!(Project::detect(&dir).kind, ProjectKind::CSharp);
        assert_eq!(ProjectKind::CSharp.language(), LanguageId::CSharp);

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn detects_php_project_from_composer_json() {
        let dir = std::env::temp_dir().join(format!("kemori-proj-php-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("composer.json"), "{}").unwrap();

        assert_eq!(Project::detect(&dir).kind, ProjectKind::Php);
        assert_eq!(ProjectKind::Php.language(), LanguageId::Php);

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn detects_kotlin_project_from_gradle_kts() {
        let dir = std::env::temp_dir().join(format!("kemori-proj-kt-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("build.gradle.kts"), "plugins {}\n").unwrap();

        assert_eq!(Project::detect(&dir).kind, ProjectKind::Kotlin);
        assert_eq!(ProjectKind::Kotlin.language(), LanguageId::Kotlin);

        // A Groovy-DSL Gradle build stays a Java project.
        fs::remove_file(dir.join("build.gradle.kts")).unwrap();
        fs::write(dir.join("build.gradle"), "plugins {}\n").unwrap();
        assert_eq!(Project::detect(&dir).kind, ProjectKind::Java);

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn detects_new_project_markers() {
        for (marker, kind) in [
            ("Gemfile", ProjectKind::Ruby),
            ("mix.exs", ProjectKind::Elixir),
            ("pubspec.yaml", ProjectKind::Dart),
            ("Package.swift", ProjectKind::Swift),
            ("cpanfile", ProjectKind::Perl),
            ("flake.nix", ProjectKind::Nix),
            ("default.nix", ProjectKind::Nix),
            ("DESCRIPTION", ProjectKind::R),
            ("build.sbt", ProjectKind::Scala),
            ("stack.yaml", ProjectKind::Haskell),
            ("Project.toml", ProjectKind::Julia),
            ("deps.edn", ProjectKind::Clojure),
            ("rebar.config", ProjectKind::Erlang),
        ] {
            let dir = std::env::temp_dir().join(format!(
                "kemori-proj-{}-{}",
                marker.replace('.', "-"),
                std::process::id()
            ));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join(marker), "").unwrap();
            assert_eq!(Project::detect(&dir).kind, kind, "marker {marker}");
            fs::remove_dir_all(&dir).ok();
        }
    }

    #[test]
    fn detects_a_haskell_cabal_package() {
        let dir = std::env::temp_dir().join(format!("kemori-proj-cabal-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("example.cabal"), "name: example\n").unwrap();
        assert_eq!(Project::detect(&dir).kind, ProjectKind::Haskell);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn nearest_markers_finds_nested_subprojects() {
        let dir = std::env::temp_dir().join(format!("kemori-mono-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let sub = dir.join("crates/a/src");
        fs::create_dir_all(&sub).unwrap();
        fs::write(dir.join("crates/a/Cargo.toml"), "[package]").unwrap();
        let file = sub.join("lib.rs");
        fs::write(&file, "pub fn a() {}\n").unwrap();

        assert_eq!(nearest_markers(&file, &[]), vec!["Cargo.toml".to_string()]);

        // Falls back when no ancestor declares a marker.
        let plain = dir.join("notes/readme.txt");
        fs::create_dir_all(dir.join("notes")).unwrap();
        fs::write(&plain, "hi").unwrap();
        assert_eq!(
            nearest_markers(&plain, &["go.mod".to_string()]),
            vec!["go.mod".to_string()]
        );

        fs::remove_dir_all(&dir).ok();
    }
}
