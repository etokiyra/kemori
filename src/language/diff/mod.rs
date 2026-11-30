//! Unified diff and patch provider.
//!
//! Diffs are a display format rather than a language with a formatter or server.
//! The provider highlights file headers, hunk headers and added/removed lines,
//! outlines the affected files and hunks, completes the common markers, and
//! catches malformed hunk headers. There is no formatter: rewriting a diff would
//! change the patch.

use crate::language::completion::{Completion, CompletionKind};
use crate::language::data::push_merged;
use crate::language::detection::LanguageDescriptor;
use crate::language::diagnostics::{Diagnostic, Severity, TextPos};
use crate::language::id::LanguageId;
use crate::language::provider::{
    Capability, HighlightSpan, HighlightState, LanguageProvider, TokenKind,
};
use crate::language::symbols::{Symbol, SymbolKind};

const METADATA: &[&str] = &[
    "index ",
    "old mode ",
    "new mode ",
    "new file mode ",
    "deleted file mode ",
    "similarity index ",
    "dissimilarity index ",
    "rename from ",
    "rename to ",
    "Binary files ",
    "GIT binary patch",
    "literal ",
    "delta ",
];

pub struct DiffProvider;

impl LanguageProvider for DiffProvider {
    fn id(&self) -> LanguageId {
        LanguageId::Diff
    }

    fn display_name(&self) -> &'static str {
        "Diff"
    }

    fn descriptor(&self) -> LanguageDescriptor {
        LanguageDescriptor {
            id: LanguageId::Diff,
            extensions: &["diff", "patch"],
            project_markers: &[],
            file_names: &[],
            shebangs: &[],
            content_hints: &[],
        }
    }

    fn capabilities(&self) -> &'static [Capability] {
        &[
            Capability::SyntaxHighlighting,
            Capability::Diagnostics,
            Capability::DocumentSymbols,
            Capability::Completion,
            Capability::Hover,
        ]
    }

    fn diagnostics(&self, text: &str) -> Vec<Diagnostic> {
        diff_diagnostics(text)
    }

    fn symbols(&self, text: &str) -> Vec<Symbol> {
        diff_symbols(text)
    }

    fn completions(&self, _text: &str, _line: usize, _col: usize) -> Vec<Completion> {
        [
            ("diff --git a/ b/", "Git file header"),
            ("--- a/", "Old file header"),
            ("+++ b/", "New file header"),
            ("@@ -1 +1 @@", "Hunk header"),
            ("\\ No newline at end of file", "No-newline marker"),
        ]
        .into_iter()
        .map(|(label, detail)| {
            Completion::new(label, CompletionKind::Keyword).with_metadata(
                detail.to_string(),
                String::new(),
                None,
            )
        })
        .collect()
    }

    fn hover(&self, text: &str, line: usize, col: usize) -> Option<crate::language::hover::Hover> {
        let source = text.lines().nth(line)?.trim_start();
        if source.starts_with("diff --git") {
            return Some(crate::language::hover::Hover::new(
                "file header",
                None,
                vec!["start of one file's changes".to_string()],
            ));
        }
        if source.starts_with("@@") {
            return Some(crate::language::hover::Hover::new(
                "hunk header",
                None,
                vec!["old range, new range and optional section heading".to_string()],
            ));
        }
        if source.starts_with("+++") {
            return Some(crate::language::hover::Hover::new(
                "new file",
                None,
                vec![source.trim_start_matches('+').trim().to_string()],
            ));
        }
        if source.starts_with("---") {
            return Some(crate::language::hover::Hover::new(
                "old file",
                None,
                vec![source.trim_start_matches('-').trim().to_string()],
            ));
        }
        let word = crate::language::symbols::word_at(text, line, col)?;
        let symbol = self.symbols(text).into_iter().find(|symbol| {
            symbol.name == word || symbol.name.contains(&word) || word.contains(&symbol.name)
        })?;
        Some(crate::language::hover::Hover::new(
            format!("{} {}", symbol.kind.label(), symbol.name),
            Some(symbol.kind),
            vec![format!("line {}", symbol.line + 1)],
        ))
    }

    fn highlight(
        &self,
        line: &str,
        _state: HighlightState,
    ) -> (Vec<HighlightSpan>, HighlightState) {
        let len = line.chars().count();
        let mut spans = Vec::new();

        let kind = if line.starts_with("diff --git")
            || line.starts_with("diff --cc")
            || line.starts_with("Index: ")
            || line.starts_with("*** ")
            || line.starts_with("@@")
        {
            Some(TokenKind::Keyword)
        } else if line.starts_with("+++ ") || line.starts_with("--- ") {
            Some(TokenKind::Attribute)
        } else if line.starts_with("\\ ") {
            Some(TokenKind::Comment)
        } else if METADATA.iter().any(|prefix| line.starts_with(prefix)) {
            Some(TokenKind::Attribute)
        } else if line.starts_with('+') {
            Some(TokenKind::String)
        } else if line.starts_with('-') {
            Some(TokenKind::Comment)
        } else {
            None
        };

        if let Some(kind) = kind {
            push(&mut spans, 0, len, kind);
        }
        (spans, HighlightState::default())
    }
}

fn push(spans: &mut Vec<HighlightSpan>, start: usize, end: usize, kind: TokenKind) {
    if start < end {
        push_merged(spans, HighlightSpan::new(start, end, kind));
    }
}

fn diff_symbols(text: &str) -> Vec<Symbol> {
    let mut found: Vec<Symbol> = Vec::new();
    let mut current_file: Option<String> = None;
    let mut old_file: Option<String> = None;

    for (line_no, line) in text.lines().enumerate() {
        if line.starts_with("diff --git") {
            if let Some(path) = git_header_path(line)
                && !found.iter().any(|symbol| symbol.name == path)
            {
                found.push(Symbol::new(path.clone(), SymbolKind::Module, line_no, 0));
                current_file = Some(path);
            }
            old_file = None;
            continue;
        }
        if line.starts_with("--- ") {
            old_file = path_after_marker(line, "--- ");
            continue;
        }
        if line.starts_with("+++ ") {
            let path = path_after_marker(line, "+++ ");
            let path = match path {
                Some(path) if path != "/dev/null" => Some(path),
                _ => old_file.clone(),
            };
            if let Some(path) = path
                && current_file.as_deref() != Some(path.as_str())
                && !found.iter().any(|symbol| symbol.name == path)
            {
                found.push(Symbol::new(path.clone(), SymbolKind::Module, line_no, 0));
                current_file = Some(path);
            }
            continue;
        }
        if line.starts_with("@@") {
            found.push(Symbol::new(
                line.to_string(),
                SymbolKind::Heading,
                line_no,
                0,
            ));
        }
    }

    found
}

fn git_header_path(line: &str) -> Option<String> {
    let mut parts = line.split_whitespace();
    let _ = parts.next()?;
    let _ = parts.next()?;
    let _old = parts.next()?;
    let new = parts.next()?;
    Some(strip_prefix(new))
}

fn path_after_marker(line: &str, marker: &str) -> Option<String> {
    let rest = line.strip_prefix(marker)?.trim();
    let path = rest.split('\t').next().unwrap_or(rest);
    let path = path.split(" (").next().unwrap_or(path);
    Some(strip_prefix(path))
}

fn strip_prefix(path: &str) -> String {
    let path = path.trim();
    path.strip_prefix("a/")
        .or_else(|| path.strip_prefix("b/"))
        .unwrap_or(path)
        .to_string()
}

fn diff_diagnostics(text: &str) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    for (line_no, line) in text.lines().enumerate() {
        if line.starts_with("@@") {
            let rest = line.trim_start_matches('@');
            if !rest.contains("@@") {
                diagnostics.push(Diagnostic::new(
                    TextPos::new(line_no, 0),
                    TextPos::new(line_no, line.chars().count()),
                    Severity::Warning,
                    "hunk header is missing its closing `@@`",
                ));
                continue;
            }
            let header = rest.split("@@").next().unwrap_or("");
            if !header.contains('+') || !header.contains('-') {
                diagnostics.push(Diagnostic::new(
                    TextPos::new(line_no, 0),
                    TextPos::new(line_no, line.chars().count()),
                    Severity::Warning,
                    "hunk header needs both an old and a new range",
                ));
            }
        } else if (line.starts_with("+++ ") || line.starts_with("--- "))
            && path_after_marker(line, &line[..4]).is_none_or(|path| path.is_empty())
        {
            diagnostics.push(Diagnostic::new(
                TextPos::new(line_no, 0),
                TextPos::new(line_no, line.chars().count()),
                Severity::Warning,
                "file header is missing a path",
            ));
        }
    }
    diagnostics
}

#[cfg(test)]
mod tests {
    use super::*;

    fn highlighted(line: &str) -> Vec<(String, TokenKind)> {
        let chars: Vec<char> = line.chars().collect();
        DiffProvider
            .highlight(line, HighlightState::default())
            .0
            .into_iter()
            .map(|span| (chars[span.range.clone()].iter().collect(), span.kind))
            .collect()
    }

    #[test]
    fn descriptor_recognises_diff_files() {
        let descriptor = DiffProvider.descriptor();
        assert_eq!(descriptor.id, LanguageId::Diff);
        assert!(descriptor.extensions.contains(&"diff"));
        assert!(descriptor.extensions.contains(&"patch"));
    }

    #[test]
    fn highlights_headers_hunks_added_and_removed_lines() {
        assert_eq!(
            highlighted("diff --git a/x.rs b/x.rs")[0].1,
            TokenKind::Keyword
        );
        assert_eq!(
            highlighted("@@ -1,2 +1,3 @@ fn main")[0].1,
            TokenKind::Keyword
        );
        assert_eq!(highlighted("+++ b/x.rs")[0].1, TokenKind::Attribute);
        assert_eq!(highlighted("--- a/x.rs")[0].1, TokenKind::Attribute);
        assert_eq!(highlighted("+fn main() {}")[0].1, TokenKind::String);
        assert_eq!(highlighted("-old line")[0].1, TokenKind::Comment);
        assert!(highlighted(" context line").is_empty());
    }

    #[test]
    fn outlines_files_and_hunks() {
        let text = "diff --git a/src/lib.rs b/src/lib.rs\nindex 1..2 100644\n--- a/src/lib.rs\n+++ b/src/lib.rs\n@@ -1,2 +1,3 @@\n fn main() {}\n+// new\n@@ -10,2 +11,2 @@\n-old\n+new\n";
        let symbols = diff_symbols(text);
        let names: Vec<&str> = symbols.iter().map(|symbol| symbol.name.as_str()).collect();
        assert_eq!(names[0], "src/lib.rs");
        assert_eq!(
            symbols
                .iter()
                .filter(|s| s.kind == SymbolKind::Heading)
                .count(),
            2
        );
    }

    #[test]
    fn diagnoses_malformed_hunks_and_file_headers() {
        let diagnostics = diff_diagnostics("@@ -1 +1\n");
        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| diagnostic.message.contains("closing `@@`"))
        );
        let missing_range = diff_diagnostics("@@ -1 @@\n");
        assert!(
            missing_range
                .iter()
                .any(|diagnostic| diagnostic.message.contains("old and a new range"))
        );
        let missing_path = diff_diagnostics("+++ \n");
        assert!(
            missing_path
                .iter()
                .any(|diagnostic| diagnostic.message.contains("missing a path"))
        );
        assert!(diff_diagnostics("@@ -1,2 +1,3 @@\n-old\n+new\n").is_empty());
    }

    #[test]
    fn offers_marker_completions() {
        let completions = DiffProvider.completions("", 0, 0);
        assert!(
            completions
                .iter()
                .any(|item| item.label == "diff --git a/ b/")
        );
        assert!(completions.iter().any(|item| item.label == "@@ -1 +1 @@"));
    }

    #[test]
    fn hovers_headers_and_hunks() {
        let text = "diff --git a/x b/x\n@@ -1 +1 @@\n+new\n";
        let header = DiffProvider.hover(text, 0, 0).expect("header hover");
        assert_eq!(header.title, "file header");
        let hunk = DiffProvider.hover(text, 1, 0).expect("hunk hover");
        assert_eq!(hunk.title, "hunk header");
    }

    #[test]
    fn detects_diff_and_patch_files() {
        let dir = std::env::temp_dir().join(format!("kemori-diff-detect-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for name in ["change.diff", "fix.patch"] {
            let path = dir.join(name);
            std::fs::write(&path, "--- a/x\n+++ b/x\n@@ -1 +1 @@\n-a\n+b\n").unwrap();
            let detected = crate::language::LanguageService::builtin().detect_file(&path, &[]);
            assert_eq!(detected.language, LanguageId::Diff, "{name}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
