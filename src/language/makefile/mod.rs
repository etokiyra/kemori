//! Makefile language provider.
//!
//! Makefiles are line-oriented enough for a useful lexical provider: recipes
//! start with a tab, rules start with one or more targets before a top-level `:`,
//! variables use `=`, `:=`, `?=`, `+=` or `!=`, and `$(…)`/`${…}` references carry
//! functions and automatic variables. The provider highlights those pieces,
//! outlines real targets, completes directives and built-in functions, and warns
//! about duplicate targets or a recipe with no rule. Make has no maintained
//! language server, so the built-in provider is the whole analysis; tasks come
//! from the project's own targets.

use crate::language::completion::{Completion, CompletionKind};
use crate::language::detection::LanguageDescriptor;
use crate::language::diagnostics::{Diagnostic, Severity, TextPos};
use crate::language::id::LanguageId;
use crate::language::provider::{
    Capability, HighlightSpan, HighlightState, LanguageProvider, TokenKind,
};
use crate::language::symbols::{Symbol, SymbolKind};

const DIRECTIVES: &[(&str, &str)] = &[
    ("include", "Read another makefile."),
    (
        "-include",
        "Read another makefile, ignoring a missing file.",
    ),
    (
        "sinclude",
        "Read another makefile, ignoring a missing file.",
    ),
    ("define", "Start a multi-line variable definition."),
    ("endef", "End a multi-line variable definition."),
    ("ifeq", "Start a conditional on equality."),
    ("ifneq", "Start a conditional on inequality."),
    ("ifdef", "Start a conditional on a defined variable."),
    ("ifndef", "Start a conditional on an undefined variable."),
    ("else", "Begin the alternative branch of a conditional."),
    ("endif", "End a conditional."),
    ("export", "Pass a variable to recipe environments."),
    ("unexport", "Stop passing a variable to recipes."),
    (
        "override",
        "Give a variable precedence over command-line values.",
    ),
    ("undefine", "Remove a variable definition."),
    ("vpath", "Declare a search path for prerequisites."),
];

const FUNCTIONS: &[(&str, &str)] = &[
    ("abspath", "Absolute paths for each name."),
    ("addprefix", "Prepend a prefix to every word."),
    ("addsuffix", "Append a suffix to every word."),
    ("basename", "Remove the suffix from each file name."),
    ("call", "Expand a variable as a function with arguments."),
    ("dir", "The directory part of each file name."),
    ("filter", "Words matching one of the patterns."),
    ("filter-out", "Words not matching any of the patterns."),
    ("findstring", "Find a substring in a string."),
    ("firstword", "The first word of a list."),
    ("foreach", "Evaluate a variable for each word."),
    ("join", "Join two word lists pairwise."),
    ("lastword", "The last word of a list."),
    ("notdir", "The non-directory part of each file name."),
    ("patsubst", "Replace a pattern in each word."),
    ("realpath", "Canonical absolute paths for each name."),
    ("shell", "Run a shell command and capture its output."),
    ("sort", "Sort and deduplicate a word list."),
    ("strip", "Remove leading and trailing whitespace."),
    ("subst", "Replace every occurrence of a substring."),
    ("suffix", "The suffix of each file name."),
    ("wildcard", "Expand shell wildcards."),
    ("word", "Extract one word from a list."),
    ("wordlist", "Extract a range of words from a list."),
    ("words", "Count the words in a list."),
];

pub struct MakefileProvider;

impl LanguageProvider for MakefileProvider {
    fn id(&self) -> LanguageId {
        LanguageId::Makefile
    }

    fn display_name(&self) -> &'static str {
        "Makefile"
    }

    fn descriptor(&self) -> LanguageDescriptor {
        LanguageDescriptor {
            id: LanguageId::Makefile,
            extensions: &["mk", "make"],
            project_markers: &[],
            file_names: &["Makefile", "makefile", "GNUmakefile"],
            shebangs: &[],
            content_hints: &["\t", "all:", "$(", "include "],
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

    fn scan_by_file_name(&self) -> bool {
        true
    }

    fn diagnostics(&self, text: &str) -> Vec<Diagnostic> {
        makefile_diagnostics(text)
    }

    fn symbols(&self, text: &str) -> Vec<Symbol> {
        targets(text)
            .into_iter()
            .map(|(name, line, col)| Symbol::new(name, SymbolKind::Function, line, col))
            .collect()
    }

    fn completions(&self, _text: &str, _line: usize, _col: usize) -> Vec<Completion> {
        DIRECTIVES
            .iter()
            .map(|(name, doc)| {
                Completion::new(*name, CompletionKind::Keyword).with_metadata(
                    "make directive".to_string(),
                    doc.to_string(),
                    None,
                )
            })
            .chain(FUNCTIONS.iter().map(|(name, doc)| {
                Completion::new(*name, CompletionKind::Function).with_metadata(
                    "make function".to_string(),
                    doc.to_string(),
                    None,
                )
            }))
            .collect()
    }

    fn hover(&self, text: &str, line: usize, col: usize) -> Option<crate::language::hover::Hover> {
        let word = crate::language::symbols::word_at(text, line, col)?;
        if let Some((name, doc)) = DIRECTIVES.iter().find(|(name, _)| *name == word.as_str()) {
            return Some(crate::language::hover::Hover::new(
                *name,
                None,
                vec![doc.to_string()],
            ));
        }
        if let Some((name, doc)) = FUNCTIONS.iter().find(|(name, _)| *name == word.as_str()) {
            return Some(crate::language::hover::Hover::new(
                format!("{name}()"),
                None,
                vec![doc.to_string()],
            ));
        }
        if let Some(symbol) = self
            .symbols(text)
            .into_iter()
            .find(|symbol| symbol.name == word)
        {
            let source = text.lines().nth(symbol.line).unwrap_or("").trim();
            return Some(crate::language::hover::Hover::new(
                format!("target {word}"),
                Some(symbol.kind),
                vec![source.to_string()],
            ));
        }
        crate::language::hover::describe(text, line, col, &self.symbols(text))
    }

    fn line_comment(&self) -> &'static str {
        "#"
    }

    fn highlight(
        &self,
        line: &str,
        _state: HighlightState,
    ) -> (Vec<HighlightSpan>, HighlightState) {
        let chars: Vec<char> = line.chars().collect();
        let mut spans = Vec::new();
        let recipe = line.starts_with('\t');

        if let Some(comment) = comment_start(&chars) {
            push(&mut spans, comment, chars.len(), TokenKind::Comment);
        }
        let end = comment_start(&chars).unwrap_or(chars.len());

        if recipe {
            highlight_references(&chars, 0, end, &mut spans);
            return (finish(spans), HighlightState::default());
        }

        let first = chars.iter().position(|c| !c.is_whitespace());
        if let Some(first) = first {
            let word_end = chars[first..]
                .iter()
                .position(|c| c.is_whitespace())
                .map(|offset| first + offset)
                .unwrap_or(end);
            let word: String = chars[first..word_end.min(end)].iter().collect();
            if DIRECTIVES.iter().any(|(name, _)| *name == word) {
                push(&mut spans, first, word_end, TokenKind::Keyword);
                highlight_references(&chars, word_end, end, &mut spans);
                return (finish(spans), HighlightState::default());
            }
        }

        let assignment = assignment(&chars, end);
        let colon = top_level(&chars, ':', end)
            .filter(|&colon| assignment.is_none_or(|(operator, _)| colon < operator));
        if let Some(colon) = colon {
            highlight_targets(&chars, 0, colon, &mut spans);
            push(&mut spans, colon, colon + 1, TokenKind::Operator);
        } else if let Some((operator, width)) = assignment {
            let lhs_start = chars[..operator]
                .iter()
                .position(|c| !c.is_whitespace())
                .unwrap_or(operator);
            let mut lhs_end = operator;
            while lhs_end > lhs_start && chars[lhs_end - 1].is_whitespace() {
                lhs_end -= 1;
            }
            if lhs_start < lhs_end && is_variable_name(&chars[lhs_start..lhs_end]) {
                push(&mut spans, lhs_start, lhs_end, TokenKind::Attribute);
                push(&mut spans, operator, operator + width, TokenKind::Operator);
            }
        }

        highlight_references(&chars, 0, end, &mut spans);
        (finish(spans), HighlightState::default())
    }
}

/// Sort spans by start position; different scanners append in independent
/// passes, so comment/reference order is not necessarily source order.
fn finish(mut spans: Vec<HighlightSpan>) -> Vec<HighlightSpan> {
    spans.sort_by_key(|span| span.range.start);
    spans
}

fn push(spans: &mut Vec<HighlightSpan>, start: usize, end: usize, kind: TokenKind) {
    if start < end {
        crate::language::data::push_merged(spans, HighlightSpan::new(start, end, kind));
    }
}

/// The `#` that starts a comment, ignoring escaped hashes and references.
fn comment_start(chars: &[char]) -> Option<usize> {
    top_level_char(chars, '#', chars.len())
}

/// Find `needle` outside quotes and `$(…)`/`${…}` references.
fn top_level(chars: &[char], needle: char, end: usize) -> Option<usize> {
    top_level_char(chars, needle, end)
}

fn top_level_char(chars: &[char], needle: char, end: usize) -> Option<usize> {
    let mut i = 0;
    let mut quote = None;
    while i < end {
        let c = chars[i];
        if let Some(q) = quote {
            if c == q {
                quote = None;
            }
            i += 1;
            continue;
        }
        match c {
            '\'' | '"' => {
                quote = Some(c);
                i += 1;
            }
            '\\' => i += 2,
            '#' if needle == '#' => return Some(i),
            '$' if matches!(chars.get(i + 1), Some('(') | Some('{')) => {
                i = reference_end(chars, i, end);
            }
            _ if c == needle => return Some(i),
            _ => i += 1,
        }
    }
    None
}

/// End of a `$(…)` or `${…}` reference starting at `start`.
fn reference_end(chars: &[char], start: usize, end: usize) -> usize {
    let Some(open) = chars.get(start + 1).copied() else {
        return start + 1;
    };
    let close = if open == '(' { ')' } else { '}' };
    let mut depth = 1usize;
    let mut i = start + 2;
    while i < end {
        match chars[i] {
            c if c == open => depth += 1,
            c if c == close => {
                depth -= 1;
                if depth == 0 {
                    return i + 1;
                }
            }
            '\\' => i += 1,
            _ => {}
        }
        i += 1;
    }
    end
}

/// A variable-assignment operator and its width.
fn assignment(chars: &[char], end: usize) -> Option<(usize, usize)> {
    let equals = top_level(chars, '=', end)?;
    let mut start = equals;
    if equals > 1 && chars[equals - 2] == ':' && chars[equals - 1] == ':' {
        start = equals - 2;
    } else if equals > 0 && matches!(chars[equals - 1], ':' | '?' | '+' | '!') {
        start = equals - 1;
    }
    Some((start, equals + 1 - start))
}

fn is_variable_name(chars: &[char]) -> bool {
    !chars.is_empty()
        && !chars[0].is_whitespace()
        && chars
            .iter()
            .all(|c| !c.is_whitespace() && *c != ':' && *c != '=')
}

fn highlight_targets(chars: &[char], start: usize, end: usize, spans: &mut Vec<HighlightSpan>) {
    let mut i = start;
    while i < end {
        while i < end && chars[i].is_whitespace() {
            i += 1;
        }
        let word_start = i;
        while i < end && !chars[i].is_whitespace() {
            i += 1;
        }
        if word_start < i {
            push(spans, word_start, i, TokenKind::Function);
        }
    }
}

/// Highlight variable references and quoted shell strings in a range.
fn highlight_references(chars: &[char], start: usize, end: usize, spans: &mut Vec<HighlightSpan>) {
    let mut i = start;
    while i < end {
        match chars[i] {
            '$' if matches!(chars.get(i + 1), Some('(') | Some('{')) => {
                let stop = reference_end(chars, i, end);
                push(spans, i, stop, TokenKind::Macro);
                i = stop;
            }
            '$' => {
                let stop = (i + 2).min(end);
                push(spans, i, stop, TokenKind::Macro);
                i = stop;
            }
            '"' | '\'' => {
                let quote = chars[i];
                let mut j = i + 1;
                while j < end && chars[j] != quote {
                    if chars[j] == '\\' {
                        j += 1;
                    }
                    j += 1;
                }
                let stop = (j + 1).min(end);
                push(spans, i, stop, TokenKind::String);
                i = stop;
            }
            _ => i += 1,
        }
    }
}

/// Every real target in `text`, as `(name, line, character column)`.
///
/// Shared with the project task detector so `make <target>` stays in sync with
/// the outline. Pattern rules, special targets (`.PHONY`, `.DELETE_ON_ERROR`)
/// and variable assignments are excluded.
pub fn targets(text: &str) -> Vec<(String, usize, usize)> {
    let mut found: Vec<(String, usize, usize)> = Vec::new();
    for (line_no, line) in text.lines().enumerate() {
        if line.starts_with('\t') {
            continue;
        }
        let chars: Vec<char> = line.chars().collect();
        let end = comment_start(&chars).unwrap_or(chars.len());
        let assignment = assignment(&chars, end);
        let colon = top_level(&chars, ':', end);
        if let Some((operator, _)) = assignment
            && colon.is_none_or(|colon| colon >= operator)
        {
            continue;
        }
        let Some(colon) = colon else {
            continue;
        };
        // `:=` is an assignment even when a previous `=` check missed it.
        if chars.get(colon + 1) == Some(&'=') {
            continue;
        }
        let mut i = 0;
        while i < colon {
            while i < colon && chars[i].is_whitespace() {
                i += 1;
            }
            let start = i;
            while i < colon && !chars[i].is_whitespace() {
                i += 1;
            }
            if start >= i {
                continue;
            }
            let name: String = chars[start..i].iter().collect();
            let ignored = name.starts_with('.')
                || name.contains('%')
                || name.contains('$')
                || name.contains('=')
                || name.is_empty();
            if !ignored && !found.iter().any(|(seen, _, _)| seen == &name) {
                found.push((name, line_no, start));
            }
        }
    }
    found
}

fn makefile_diagnostics(text: &str) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    let mut seen_targets: Vec<String> = Vec::new();
    let mut seen_rule = false;

    for (line_no, line) in text.lines().enumerate() {
        if line.starts_with('\t') {
            if !seen_rule {
                diagnostics.push(Diagnostic::new(
                    TextPos::new(line_no, 0),
                    TextPos::new(line_no, 1),
                    Severity::Warning,
                    "recipe line has no target rule",
                ));
            }
            continue;
        }
        let chars: Vec<char> = line.chars().collect();
        let end = comment_start(&chars).unwrap_or(chars.len());
        if end == 0 || chars[..end].iter().all(|c| c.is_whitespace()) {
            continue;
        }
        let assignment = assignment(&chars, end);
        let colon = top_level(&chars, ':', end);
        if let Some((operator, _)) = assignment
            && colon.is_none_or(|colon| colon >= operator)
        {
            continue;
        }
        let Some(colon) = colon else {
            continue;
        };
        if chars.get(colon + 1) == Some(&'=') {
            continue;
        }
        seen_rule = true;
        let mut i = 0;
        while i < colon {
            while i < colon && chars[i].is_whitespace() {
                i += 1;
            }
            let start = i;
            while i < colon && !chars[i].is_whitespace() {
                i += 1;
            }
            if start >= i {
                continue;
            }
            let name: String = chars[start..i].iter().collect();
            if name.starts_with('.') || name.contains('%') || name.contains('$') {
                continue;
            }
            if seen_targets.iter().any(|seen| seen == &name) {
                diagnostics.push(Diagnostic::new(
                    TextPos::new(line_no, start),
                    TextPos::new(line_no, i),
                    Severity::Warning,
                    format!("target `{name}` is defined more than once"),
                ));
            } else {
                seen_targets.push(name);
            }
        }
    }

    diagnostics
}

#[cfg(test)]
mod tests {
    use super::*;

    fn highlighted(line: &str) -> Vec<(String, TokenKind)> {
        let chars: Vec<char> = line.chars().collect();
        MakefileProvider
            .highlight(line, HighlightState::default())
            .0
            .into_iter()
            .map(|span| (chars[span.range.clone()].iter().collect(), span.kind))
            .collect()
    }

    #[test]
    fn descriptor_recognises_makefiles() {
        let descriptor = MakefileProvider.descriptor();
        assert_eq!(descriptor.id, LanguageId::Makefile);
        assert!(descriptor.file_names.contains(&"Makefile"));
        assert!(descriptor.file_names.contains(&"GNUmakefile"));
        assert!(descriptor.extensions.contains(&"mk"));
        assert!(MakefileProvider.scan_by_file_name());
    }

    #[test]
    fn highlights_targets_variables_directives_and_references() {
        let spans = highlighted("build: $(SOURCES) | dist");
        assert!(
            spans
                .iter()
                .any(|(text, kind)| text == "build" && *kind == TokenKind::Function)
        );
        assert!(
            spans
                .iter()
                .any(|(text, kind)| text == "$(SOURCES)" && *kind == TokenKind::Macro)
        );

        let spans = highlighted("CFLAGS := -O2");
        assert!(
            spans
                .iter()
                .any(|(text, kind)| text == "CFLAGS" && *kind == TokenKind::Attribute)
        );
        assert!(
            spans
                .iter()
                .any(|(text, kind)| text == ":=" && *kind == TokenKind::Operator)
        );

        let spans = highlighted("include common.mk");
        assert!(
            spans
                .iter()
                .any(|(text, kind)| text == "include" && *kind == TokenKind::Keyword)
        );

        let spans = highlighted("X ::= 1");
        assert!(
            spans
                .iter()
                .any(|(text, kind)| text == "::=" && *kind == TokenKind::Operator)
        );
    }

    #[test]
    fn highlights_comments_and_recipe_references() {
        let spans = highlighted("build: # compile it");
        assert!(
            spans
                .iter()
                .any(|(text, kind)| text == "# compile it" && *kind == TokenKind::Comment)
        );
        let spans = highlighted("\t$(CC) -o $@ $<");
        assert!(
            spans
                .iter()
                .any(|(text, kind)| text == "$(CC)" && *kind == TokenKind::Macro)
        );
        assert!(
            spans
                .iter()
                .any(|(text, kind)| text == "$@" && *kind == TokenKind::Macro)
        );
    }

    #[test]
    fn lists_real_targets_only() {
        let text = "VAR := x\n.PHONY: all test\nall: build test\nbuild:\n\ttrue\ntest:\n\ttrue\n%.o: %.c\n\tcc -c $<\n";
        let found = targets(text);
        assert_eq!(
            found
                .iter()
                .map(|(name, _, _)| name.as_str())
                .collect::<Vec<_>>(),
            vec!["all", "build", "test"]
        );
    }

    #[test]
    fn warns_about_duplicate_targets_and_orphan_recipes() {
        let duplicate = makefile_diagnostics("build:\n\ttrue\nbuild:\n\ttrue\n");
        assert!(
            duplicate
                .iter()
                .any(|diagnostic| diagnostic.message.contains("defined more than once"))
        );
        let orphan = makefile_diagnostics("\techo hi\n");
        assert!(
            orphan
                .iter()
                .any(|diagnostic| diagnostic.message.contains("no target"))
        );
        assert!(makefile_diagnostics("build:\n\ttrue\n").is_empty());
    }

    #[test]
    fn completes_directives_and_functions() {
        let completions = MakefileProvider.completions("", 0, 0);
        assert!(completions.iter().any(|item| item.label == "include"));
        assert!(completions.iter().any(|item| item.label == "wildcard"));
        assert!(completions.iter().any(|item| item.label == "patsubst"));
    }

    #[test]
    fn hovers_targets_and_functions() {
        let text = "build: $(wildcard src/*.c)\n\ttrue\n";
        let target = MakefileProvider.hover(text, 0, 1).expect("target hover");
        assert_eq!(target.title, "target build");

        let function = MakefileProvider.hover(text, 0, 10).expect("function hover");
        assert_eq!(function.title, "wildcard()");
    }

    #[test]
    fn detects_a_file_named_makefile() {
        let dir =
            std::env::temp_dir().join(format!("kemori-makefile-detect-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("Makefile");
        std::fs::write(&path, "all:\n\ttrue\n").unwrap();
        let detected = crate::language::LanguageService::builtin().detect_file(&path, &[]);
        assert_eq!(detected.language, LanguageId::Makefile);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod fuzz_regressions {
    use super::*;

    #[test]
    fn comment_and_reference_spans_are_source_ordered() {
        let line = "{{ mustache }} ${interpolation} #{ruby}";
        let (spans, _) = MakefileProvider.highlight(line, HighlightState::default());
        assert!(
            spans
                .windows(2)
                .all(|pair| pair[0].range.end <= pair[1].range.start),
            "spans were not ordered: {spans:?}"
        );
    }
}
