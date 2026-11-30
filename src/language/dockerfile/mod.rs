//! Dockerfile language provider.
//!
//! Dockerfiles are line-oriented: instructions start a line, `#` comments run to
//! the end, and quoting follows the shell closely enough for a lexical
//! highlighter. The provider highlights instructions, flags, variables and
//! strings, lists build stages as symbols, completes the instruction set and
//! reports the structural mistakes a lexical scan can prove (a missing `FROM`, a
//! stage without an image, a duplicate stage name).

use crate::language::completion::{Completion, CompletionKind};
use crate::language::data::{push_merged, scan_quoted, scan_single_quoted};
use crate::language::detection::LanguageDescriptor;
use crate::language::diagnostics::{Diagnostic, Severity, TextPos};
use crate::language::id::LanguageId;
use crate::language::provider::{
    Capability, HighlightSpan, HighlightState, LanguageProvider, TokenKind,
};
use crate::language::symbols::{Symbol, SymbolKind};

/// Every Dockerfile instruction, with a one-line explanation for hover and
/// completion detail.
const INSTRUCTIONS: &[(&str, &str)] = &[
    ("ADD", "Copy files, directories or URLs into the image."),
    ("ARG", "Declare a build-time variable."),
    ("CMD", "Set the default command for the container."),
    ("COPY", "Copy files from the build context into the image."),
    ("ENTRYPOINT", "Set the executable the container runs."),
    ("ENV", "Set an environment variable in the image."),
    ("EXPOSE", "Document a port the container listens on."),
    ("FROM", "Start a build stage from a base image."),
    (
        "HEALTHCHECK",
        "Describe how Docker checks that the container is healthy.",
    ),
    ("LABEL", "Attach metadata to the image."),
    (
        "MAINTAINER",
        "Set the image author (deprecated; prefer LABEL).",
    ),
    (
        "ONBUILD",
        "Register an instruction for images built from this one.",
    ),
    ("RUN", "Run a command while building the image."),
    ("SHELL", "Change the shell used by RUN, CMD and ENTRYPOINT."),
    ("STOPSIGNAL", "Set the signal that stops the container."),
    ("USER", "Set the user for RUN and the container process."),
    ("VOLUME", "Declare a mount point for external storage."),
    (
        "WORKDIR",
        "Set the working directory for later instructions.",
    ),
];

const COMPLETION_DETAIL: &str = "Dockerfile instruction";

pub struct DockerfileProvider;

impl LanguageProvider for DockerfileProvider {
    fn id(&self) -> LanguageId {
        LanguageId::Dockerfile
    }

    fn display_name(&self) -> &'static str {
        "Dockerfile"
    }

    fn descriptor(&self) -> LanguageDescriptor {
        LanguageDescriptor {
            id: LanguageId::Dockerfile,
            extensions: &["dockerfile", "containerfile"],
            project_markers: &[],
            file_names: &["Dockerfile", "Containerfile", "dockerfile"],
            shebangs: &[],
            content_hints: &["FROM ", "RUN ", "COPY ", "ENTRYPOINT ", "WORKDIR "],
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
        dockerfile_diagnostics(text)
    }

    fn symbols(&self, text: &str) -> Vec<Symbol> {
        dockerfile_symbols(text)
    }

    fn completions(&self, _text: &str, _line: usize, _col: usize) -> Vec<Completion> {
        INSTRUCTIONS
            .iter()
            .map(|(name, doc)| {
                Completion::new(*name, CompletionKind::Keyword).with_metadata(
                    COMPLETION_DETAIL.to_string(),
                    doc.to_string(),
                    None,
                )
            })
            .collect()
    }

    fn hover(&self, text: &str, line: usize, col: usize) -> Option<crate::language::hover::Hover> {
        let word = crate::language::symbols::word_at(text, line, col)?;
        if let Some((name, doc)) = INSTRUCTIONS
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(&word))
        {
            return Some(crate::language::hover::Hover::new(
                *name,
                None,
                vec![doc.to_string()],
            ));
        }
        if let Some(symbol) = dockerfile_symbols(text)
            .into_iter()
            .find(|symbol| symbol.name.eq_ignore_ascii_case(&word))
        {
            let source = text.lines().nth(symbol.line).unwrap_or("").trim();
            return Some(crate::language::hover::Hover::new(
                format!("stage {word}"),
                Some(symbol.kind),
                vec![source.to_string()],
            ));
        }
        crate::language::hover::describe(text, line, col, &self.symbols(text))
    }

    fn line_comment(&self) -> &'static str {
        "#"
    }

    fn scan_by_file_name(&self) -> bool {
        true
    }

    fn highlight(
        &self,
        line: &str,
        _state: HighlightState,
    ) -> (Vec<HighlightSpan>, HighlightState) {
        let chars: Vec<char> = line.chars().collect();
        let len = chars.len();
        let first_nonspace = chars.iter().position(|c| !c.is_whitespace());
        let mut spans = Vec::new();
        let mut i = 0;

        while i < len {
            let c = chars[i];

            if c.is_whitespace() {
                i += 1;
                continue;
            }

            // A comment only opens at the start of the line; a `#` inside a RUN
            // command belongs to that shell command.
            if c == '#' && Some(i) == first_nonspace {
                push_merged(&mut spans, HighlightSpan::new(i, len, TokenKind::Comment));
                break;
            }

            if c == '"' || c == '\'' {
                let end = if c == '"' {
                    scan_quoted(&chars, i, '"')
                } else {
                    scan_single_quoted(&chars, i)
                };
                push_merged(&mut spans, HighlightSpan::new(i, end, TokenKind::String));
                i = end;
                continue;
            }

            if c == '$' {
                let end = scan_variable(&chars, i);
                push_merged(&mut spans, HighlightSpan::new(i, end, TokenKind::Constant));
                i = end;
                continue;
            }

            let start = i;
            while i < len && !chars[i].is_whitespace() && !matches!(chars[i], '"' | '\'' | '$') {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            if word.is_empty() {
                i += 1;
                continue;
            }

            let kind = if (Some(start) == first_nonspace
                && INSTRUCTIONS
                    .iter()
                    .any(|(name, _)| name.eq_ignore_ascii_case(&word)))
                || word.eq_ignore_ascii_case("AS")
            {
                Some(TokenKind::Keyword)
            } else if word.starts_with("--") {
                Some(TokenKind::Attribute)
            } else if word.chars().all(|c| c.is_ascii_digit()) {
                Some(TokenKind::Number)
            } else {
                None
            };
            if let Some(kind) = kind {
                push_merged(&mut spans, HighlightSpan::new(start, i, kind));
            }
        }

        (spans, HighlightState::default())
    }
}

/// Scan `$VAR` or `${VAR…}` starting at `start`.
fn scan_variable(chars: &[char], start: usize) -> usize {
    let mut i = start + 1;
    if chars.get(i) == Some(&'{') {
        i += 1;
        while i < chars.len() && chars[i] != '}' {
            i += 1;
        }
        if i < chars.len() {
            i += 1;
        }
        return i;
    }
    while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
        i += 1;
    }
    i
}

/// The alias declared by a `FROM … AS <alias>` line, as a character offset into
/// the part after the instruction.
fn stage_alias(rest: &str) -> Option<(String, usize)> {
    let chars: Vec<char> = rest.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        while i < chars.len() && chars[i].is_whitespace() {
            i += 1;
        }
        let start = i;
        while i < chars.len() && !chars[i].is_whitespace() {
            i += 1;
        }
        let word: String = chars[start..i].iter().collect();
        if word.eq_ignore_ascii_case("AS") {
            while i < chars.len() && chars[i].is_whitespace() {
                i += 1;
            }
            let alias_start = i;
            while i < chars.len() && !chars[i].is_whitespace() {
                i += 1;
            }
            if alias_start < i {
                return Some((chars[alias_start..i].iter().collect(), alias_start));
            }
            return None;
        }
    }
    None
}

/// Build stages as `(alias, line, character column)`.
fn stages(text: &str) -> Vec<(String, usize, usize)> {
    let mut found = Vec::new();
    for (line_no, line) in text.lines().enumerate() {
        let indent = line.chars().take_while(|c| c.is_whitespace()).count();
        let trimmed = line.trim_start();
        let instruction = trimmed.split_whitespace().next().unwrap_or("");
        if !instruction.eq_ignore_ascii_case("FROM") {
            continue;
        }
        let rest = &trimmed[instruction.len()..];
        if let Some((alias, offset)) = stage_alias(rest) {
            found.push((alias, line_no, indent + instruction.len() + offset));
        }
    }
    found
}

fn dockerfile_symbols(text: &str) -> Vec<Symbol> {
    stages(text)
        .into_iter()
        .map(|(alias, line, col)| Symbol::new(alias, SymbolKind::Module, line, col))
        .collect()
}

fn dockerfile_diagnostics(text: &str) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    let mut first_instruction: Option<(String, usize, usize)> = None;
    let mut aliases: Vec<(String, usize)> = Vec::new();

    for (line_no, line) in text.lines().enumerate() {
        let indent = line.chars().take_while(|c| c.is_whitespace()).count();
        let trimmed = line.trim_start();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let instruction = trimmed.split_whitespace().next().unwrap_or("");
        let upper = instruction.to_ascii_uppercase();
        let instruction_col = indent;
        if first_instruction.is_none() {
            first_instruction = Some((upper.clone(), line_no, instruction_col));
        }

        if upper == "FROM" {
            let rest = trimmed[instruction.len()..].trim();
            if rest.is_empty() {
                diagnostics.push(Diagnostic::new(
                    TextPos::new(line_no, instruction_col),
                    TextPos::new(line_no, instruction_col + instruction.chars().count()),
                    Severity::Warning,
                    "FROM needs a base image",
                ));
            }
            if let Some((alias, _)) = stage_alias(rest) {
                if aliases
                    .iter()
                    .any(|(earlier, _)| earlier.eq_ignore_ascii_case(&alias))
                {
                    diagnostics.push(Diagnostic::new(
                        TextPos::new(line_no, instruction_col),
                        TextPos::new(line_no, instruction_col + instruction.chars().count()),
                        Severity::Warning,
                        format!("stage `{alias}` is defined more than once"),
                    ));
                } else {
                    aliases.push((alias, line_no));
                }
            }
        }
    }

    if let Some((first, line_no, col)) = first_instruction
        && first != "FROM"
        && first != "ARG"
    {
        diagnostics.push(Diagnostic::new(
            TextPos::new(line_no, col),
            TextPos::new(line_no, col + first.chars().count()),
            Severity::Warning,
            "a Dockerfile should start with FROM (ARG may precede it)",
        ));
    }

    diagnostics
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::language::provider::ProviderRegistry;

    fn highlighted(line: &str) -> Vec<(String, TokenKind)> {
        let chars: Vec<char> = line.chars().collect();
        DockerfileProvider
            .highlight(line, HighlightState::default())
            .0
            .into_iter()
            .map(|span| (chars[span.range.clone()].iter().collect(), span.kind))
            .collect()
    }

    #[test]
    fn descriptor_recognises_dockerfiles() {
        let descriptor = DockerfileProvider.descriptor();
        assert_eq!(descriptor.id, LanguageId::Dockerfile);
        assert!(descriptor.file_names.contains(&"Dockerfile"));
        assert!(descriptor.file_names.contains(&"Containerfile"));
        assert!(descriptor.extensions.contains(&"dockerfile"));
        assert!(!descriptor.project_markers.contains(&"Dockerfile"));
    }

    #[test]
    fn highlights_instructions_flags_variables_and_strings() {
        let line = r#"FROM --platform=linux/amd64 node:20 AS build"#;
        let spans = highlighted(line);
        assert!(
            spans
                .iter()
                .any(|(text, kind)| text == "FROM" && *kind == TokenKind::Keyword)
        );
        assert!(
            spans
                .iter()
                .any(|(text, kind)| text == "AS" && *kind == TokenKind::Keyword)
        );
        assert!(
            spans
                .iter()
                .any(|(text, kind)| text == "--platform=linux/amd64"
                    && *kind == TokenKind::Attribute)
        );

        let spans = highlighted(r#"RUN echo $HOME "${PATH}""#);
        assert!(
            spans
                .iter()
                .any(|(text, kind)| text == "$HOME" && *kind == TokenKind::Constant)
        );
        assert!(
            spans
                .iter()
                .any(|(text, kind)| text == "\"${PATH}\"" && *kind == TokenKind::String)
        );
        assert!(
            spans
                .iter()
                .any(|(text, kind)| text == "RUN" && *kind == TokenKind::Keyword)
        );
    }

    #[test]
    fn highlights_a_leading_comment() {
        let spans = highlighted("  # syntax=docker/dockerfile:1");
        assert_eq!(spans.len(), 1);
        assert_eq!(spans[0].1, TokenKind::Comment);
    }

    #[test]
    fn lists_stage_aliases_as_symbols() {
        let text = "FROM node:20 AS build\nRUN npm ci\nFROM scratch AS final\n";
        let symbols = dockerfile_symbols(text);
        assert_eq!(symbols.len(), 2);
        assert_eq!(symbols[0].name, "build");
        assert_eq!(symbols[0].line, 0);
        assert_eq!(symbols[1].name, "final");
        assert_eq!(symbols[1].line, 2);
    }

    #[test]
    fn reports_missing_from_empty_from_and_duplicate_stages() {
        let missing = dockerfile_diagnostics("RUN echo hi\n");
        assert!(
            missing
                .iter()
                .any(|d| d.message.contains("start with FROM"))
        );

        let empty = dockerfile_diagnostics("FROM\n");
        assert!(empty.iter().any(|d| d.message.contains("base image")));

        let duplicate = dockerfile_diagnostics("FROM a AS build\nFROM b AS build\n");
        assert!(
            duplicate
                .iter()
                .any(|d| d.message.contains("defined more than once"))
        );

        let valid = dockerfile_diagnostics("ARG BASE=alpine\nFROM ${BASE} AS build\n");
        assert!(valid.is_empty(), "a valid file should be clean: {valid:?}");
    }

    #[test]
    fn completes_dockerfile_instructions() {
        let completions = DockerfileProvider.completions("", 0, 0);
        assert!(completions.iter().any(|item| item.label == "FROM"));
        assert!(completions.iter().any(|item| item.label == "COPY"));
        assert!(completions.iter().any(|item| item.label == "HEALTHCHECK"));
    }

    #[test]
    fn hovers_instruction_documentation_and_stage_names() {
        let text = "FROM node:20 AS build\nCOPY --from=build /app /app\n";
        let from = DockerfileProvider
            .hover(text, 0, 1)
            .expect("FROM should have hover");
        assert_eq!(from.title, "FROM");
        assert!(from.body[0].contains("build stage"));

        let stage = DockerfileProvider
            .hover(text, 1, 12)
            .expect("the stage reference should have hover");
        assert_eq!(stage.title, "stage build");
    }

    #[test]
    fn detects_a_file_named_dockerfile() {
        let dir =
            std::env::temp_dir().join(format!("kemori-dockerfile-detect-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("Dockerfile");
        std::fs::write(&path, "FROM alpine:3.22\nRUN echo hi\n").unwrap();
        let detected = crate::language::LanguageService::builtin().detect_file(&path, &[]);
        assert_eq!(detected.language, LanguageId::Dockerfile);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn is_registered_in_the_builtin_registry() {
        let registry = ProviderRegistry::builtin();
        assert!(registry.get_opt(LanguageId::Dockerfile).is_some());
    }
}
