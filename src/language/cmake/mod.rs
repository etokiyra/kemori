//! CMake language provider.
//!
//! CMake is a command language: every line is built from command invocations,
//! quoted or bracket arguments, `${VARIABLES}` and control-flow commands. The
//! provider highlights those pieces, outlines functions, targets and variables,
//! completes common commands and hovers their documentation. Structural
//! diagnostics come from the shared delimiter checker; the pinned
//! `neocmakelsp` adds real completion, hover, navigation and lint, and
//! `cmake-format` provides the formatter.

use crate::language::completion::{Completion, CompletionKind};
use crate::language::data::{push_merged, scan_quoted};
use crate::language::detection::LanguageDescriptor;
use crate::language::id::LanguageId;
use crate::language::provider::{
    Capability, HighlightSpan, HighlightState, LanguageProvider, LexMode, TokenKind,
};
use crate::language::symbols::{Symbol, SymbolKind};

const COMMANDS: &[(&str, &str)] = &[
    ("add_custom_command", "Add a custom build rule to a target."),
    (
        "add_custom_target",
        "Add a target that always runs its command.",
    ),
    ("add_executable", "Create an executable target."),
    ("add_library", "Create a library target."),
    ("add_subdirectory", "Build a subdirectory's CMake project."),
    ("cmake_minimum_required", "Require a minimum CMake version."),
    (
        "configure_file",
        "Copy a file into the build tree with substitutions.",
    ),
    ("enable_language", "Enable a language for the project."),
    ("enable_testing", "Enable CTest for this directory."),
    ("file", "Read, write and manipulate files."),
    ("find_library", "Find a library by name."),
    ("find_package", "Find and load an external package."),
    ("find_program", "Find an executable by name."),
    ("foreach", "Run a block for each value."),
    ("function", "Define a CMake function."),
    ("if", "Run a block when a condition is true."),
    ("include", "Read and execute another CMake file."),
    ("install", "Describe how to install targets and files."),
    ("list", "Manipulate a semicolon-separated list."),
    ("macro", "Define a CMake macro."),
    ("message", "Write a message to the build log."),
    ("option", "Define a boolean cache option."),
    ("project", "Name the project and enable languages."),
    ("set", "Set a variable."),
    ("set_target_properties", "Set properties on a target."),
    ("string", "Manipulate strings."),
    (
        "target_compile_definitions",
        "Add compile definitions to a target.",
    ),
    (
        "target_compile_features",
        "Require compiler features on a target.",
    ),
    ("target_compile_options", "Add compile options to a target."),
    (
        "target_include_directories",
        "Add include directories to a target.",
    ),
    ("target_link_libraries", "Link libraries into a target."),
    ("target_sources", "Add sources to a target."),
    ("unset", "Remove a variable."),
    ("while", "Run a block while a condition is true."),
];

const CONTROL: &[&str] = &[
    "if",
    "elseif",
    "else",
    "endif",
    "foreach",
    "endforeach",
    "while",
    "endwhile",
    "function",
    "endfunction",
    "macro",
    "endmacro",
    "return",
    "break",
    "continue",
];

const BOOLEANS: &[&str] = &["ON", "OFF", "TRUE", "FALSE", "YES", "NO", "Y", "N"];
const OPERATORS: &[&str] = &[
    "AND",
    "OR",
    "NOT",
    "STREQUAL",
    "STRLESS",
    "STRGREATER",
    "STRMATCHES",
    "EQUAL",
    "LESS",
    "GREATER",
    "MATCHES",
    "IN_LIST",
    "VERSION_EQUAL",
    "VERSION_LESS",
    "VERSION_GREATER",
];

pub struct CMakeProvider;

impl LanguageProvider for CMakeProvider {
    fn id(&self) -> LanguageId {
        LanguageId::CMake
    }

    fn display_name(&self) -> &'static str {
        "CMake"
    }

    fn descriptor(&self) -> LanguageDescriptor {
        LanguageDescriptor {
            id: LanguageId::CMake,
            extensions: &["cmake"],
            project_markers: &[],
            file_names: &["CMakeLists.txt"],
            shebangs: &[],
            content_hints: &["cmake_minimum_required", "project(", "add_executable("],
        }
    }

    fn capabilities(&self) -> &'static [Capability] {
        &[
            Capability::SyntaxHighlighting,
            Capability::Diagnostics,
            Capability::DocumentSymbols,
            Capability::Completion,
            Capability::Hover,
            Capability::Formatting,
        ]
    }

    fn scan_by_file_name(&self) -> bool {
        true
    }

    fn format(
        &self,
        _path: &std::path::Path,
        text: &str,
    ) -> crate::language::format::FormatOutcome {
        crate::language::format::cmake_format(text)
    }

    fn formatter(&self) -> Option<&'static str> {
        Some("cmake-format")
    }

    fn diagnostics(&self, text: &str) -> Vec<crate::language::diagnostics::Diagnostic> {
        crate::language::diagnostics::check_delimiters(self, text)
    }

    fn symbols(&self, text: &str) -> Vec<Symbol> {
        cmake_symbols(text)
    }

    fn completions(&self, _text: &str, _line: usize, _col: usize) -> Vec<Completion> {
        COMMANDS
            .iter()
            .map(|(name, doc)| {
                Completion::new(*name, CompletionKind::Function).with_metadata(
                    "CMake command".to_string(),
                    doc.to_string(),
                    None,
                )
            })
            .collect()
    }

    fn hover(&self, text: &str, line: usize, col: usize) -> Option<crate::language::hover::Hover> {
        let word = crate::language::symbols::word_at(text, line, col)?;
        if let Some((name, doc)) = COMMANDS
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(&word))
        {
            return Some(crate::language::hover::Hover::new(
                format!("{name}(…)"),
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
                format!("{} {word}", symbol.kind.label()),
                Some(symbol.kind),
                vec![source.to_string()],
            ));
        }
        crate::language::hover::describe(text, line, col, &self.symbols(text))
    }

    fn line_comment(&self) -> &'static str {
        "#"
    }

    fn highlight(&self, line: &str, state: HighlightState) -> (Vec<HighlightSpan>, HighlightState) {
        let chars: Vec<char> = line.chars().collect();
        let len = chars.len();
        let mut spans = Vec::new();
        let mut i = 0;
        let mut next = HighlightState::default();

        // A bracket argument or bracket comment opened on an earlier line.
        if state.in_block_comment {
            if let Some(end) = find_bracket_end(&chars, 0) {
                push(&mut spans, 0, end, TokenKind::Comment);
                i = end;
            } else {
                push(&mut spans, 0, len, TokenKind::Comment);
                return (
                    spans,
                    HighlightState {
                        in_block_comment: true,
                        ..Default::default()
                    },
                );
            }
        } else if state.mode == (LexMode::MultiLineString { indented: false }) {
            if let Some(end) = find_bracket_end(&chars, 0) {
                push(&mut spans, 0, end, TokenKind::String);
                i = end;
            } else {
                push(&mut spans, 0, len, TokenKind::String);
                return (
                    spans,
                    HighlightState {
                        mode: LexMode::MultiLineString { indented: false },
                        ..Default::default()
                    },
                );
            }
        }

        while i < len {
            let c = chars[i];
            if c.is_whitespace() {
                i += 1;
                continue;
            }

            if c == '#' {
                if chars.get(i + 1) == Some(&'[') && chars.get(i + 2) == Some(&'[') {
                    if let Some(end) = find_bracket_end(&chars, i + 3) {
                        push(&mut spans, i, end, TokenKind::Comment);
                        i = end;
                    } else {
                        push(&mut spans, i, len, TokenKind::Comment);
                        next.in_block_comment = true;
                        break;
                    }
                } else {
                    push(&mut spans, i, len, TokenKind::Comment);
                    break;
                }
                continue;
            }

            if c == '"' {
                let end = scan_quoted(&chars, i, '"');
                push(&mut spans, i, end, TokenKind::String);
                i = end;
                continue;
            }

            if c == '[' && chars.get(i + 1) == Some(&'[') {
                if let Some(end) = find_bracket_end(&chars, i + 2) {
                    push(&mut spans, i, end, TokenKind::String);
                    i = end;
                } else {
                    push(&mut spans, i, len, TokenKind::String);
                    next.mode = LexMode::MultiLineString { indented: false };
                    break;
                }
                continue;
            }

            if c == '$' {
                let end = scan_variable(&chars, i);
                push(&mut spans, i, end, TokenKind::Macro);
                i = end;
                continue;
            }

            if c.is_ascii_digit()
                || (c == '-' && chars.get(i + 1).is_some_and(char::is_ascii_digit))
            {
                let start = i;
                i += 1;
                while i < len
                    && (chars[i].is_ascii_alphanumeric()
                        || matches!(chars[i], '.' | '_' | '+' | '-'))
                {
                    i += 1;
                }
                push(&mut spans, start, i, TokenKind::Number);
                continue;
            }

            if c.is_ascii_alphabetic() || c == '_' {
                let start = i;
                while i < len && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                    i += 1;
                }
                let word: String = chars[start..i].iter().collect();
                let mut look = i;
                while look < len && chars[look].is_whitespace() {
                    look += 1;
                }
                let is_call = chars.get(look) == Some(&'(');
                let kind = if is_call && CONTROL.iter().any(|name| name.eq_ignore_ascii_case(&word))
                {
                    Some(TokenKind::Keyword)
                } else if is_call {
                    Some(TokenKind::Function)
                } else if BOOLEANS.iter().any(|name| name.eq_ignore_ascii_case(&word)) {
                    Some(TokenKind::Constant)
                } else if OPERATORS
                    .iter()
                    .any(|name| name.eq_ignore_ascii_case(&word))
                {
                    Some(TokenKind::Operator)
                } else {
                    None
                };
                if let Some(kind) = kind {
                    push(&mut spans, start, i, kind);
                }
                continue;
            }

            i += 1;
        }

        (spans, next)
    }
}

fn push(spans: &mut Vec<HighlightSpan>, start: usize, end: usize, kind: TokenKind) {
    if start < end {
        push_merged(spans, HighlightSpan::new(start, end, kind));
    }
}

/// End of a `]]` bracket terminator at or after `from`.
fn find_bracket_end(chars: &[char], from: usize) -> Option<usize> {
    let mut i = from;
    while i + 1 < chars.len() {
        if chars[i] == ']' && chars[i + 1] == ']' {
            return Some(i + 2);
        }
        i += 1;
    }
    None
}

/// End of a `${…}`, `$ENV{…}`, `$CACHE{…}` or `$<…>` reference.
fn scan_variable(chars: &[char], start: usize) -> usize {
    let mut i = start + 1;
    if chars.get(i).is_some_and(|c| c.is_ascii_alphabetic()) {
        // `$ENV{NAME}` / `$CACHE{NAME}`: skip the prefix up to `{`.
        while i < chars.len() && chars[i] != '{' && !chars[i].is_whitespace() {
            i += 1;
        }
    }
    let close = match chars.get(i) {
        Some('{') => '}',
        Some('<') => '>',
        _ => return (start + 1).min(chars.len()),
    };
    let mut depth = 1usize;
    i += 1;
    while i < chars.len() {
        if chars[i] == close {
            depth -= 1;
            if depth == 0 {
                return i + 1;
            }
        } else if (close == '}' && chars[i] == '{') || (close == '>' && chars[i] == '<') {
            depth += 1;
        }
        i += 1;
    }
    chars.len()
}

fn cmake_symbols(text: &str) -> Vec<Symbol> {
    let mut found: Vec<Symbol> = Vec::new();
    for (line_no, line) in text.lines().enumerate() {
        let trimmed = line.trim_start();
        if trimmed.starts_with('#') {
            continue;
        }
        let Some((command, rest)) = command_call(trimmed) else {
            continue;
        };
        let lower = command.to_ascii_lowercase();
        let kind = match lower.as_str() {
            "function" | "macro" => SymbolKind::Function,
            "add_executable" | "add_library" | "add_custom_target" => SymbolKind::Type,
            "project" => SymbolKind::Module,
            "set" | "option" => SymbolKind::Constant,
            _ => continue,
        };
        let Some((name, offset)) = first_argument(rest) else {
            continue;
        };
        if name.is_empty() || name.starts_with('$') || found.iter().any(|s| s.name == name) {
            continue;
        }
        let indent = line.chars().take_while(|c| c.is_whitespace()).count();
        let col = indent + command.len() + 1 + offset;
        found.push(Symbol::new(name, kind, line_no, col));
    }
    found
}

/// Split a leading command call into its name and the text after `(`.
fn command_call(line: &str) -> Option<(String, &str)> {
    let open = line.find('(')?;
    let name = line[..open].trim();
    if name.is_empty() || name.chars().any(|c| c.is_whitespace()) {
        return None;
    }
    Some((name.to_string(), &line[open + 1..]))
}

/// The first argument of a command, with its character offset in `rest`.
fn first_argument(rest: &str) -> Option<(String, usize)> {
    let mut chars = Vec::new();
    let mut offset = 0;
    let mut started = false;
    for (index, c) in rest.chars().enumerate() {
        if c == ')' {
            if started {
                break;
            }
            return None;
        }
        if c.is_whitespace() {
            if started {
                break;
            }
            offset = index + 1;
            continue;
        }
        started = true;
        chars.push(c);
    }
    if chars.is_empty() {
        return None;
    }
    Some((chars.into_iter().collect(), offset))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn highlighted(line: &str) -> Vec<(String, TokenKind)> {
        let chars: Vec<char> = line.chars().collect();
        CMakeProvider
            .highlight(line, HighlightState::default())
            .0
            .into_iter()
            .map(|span| (chars[span.range.clone()].iter().collect(), span.kind))
            .collect()
    }

    #[test]
    fn descriptor_recognises_cmake_files() {
        let descriptor = CMakeProvider.descriptor();
        assert_eq!(descriptor.id, LanguageId::CMake);
        assert!(descriptor.file_names.contains(&"CMakeLists.txt"));
        assert!(descriptor.extensions.contains(&"cmake"));
        assert!(CMakeProvider.scan_by_file_name());
    }

    #[test]
    fn highlights_commands_variables_and_conditions() {
        let spans = highlighted("target_link_libraries(app PRIVATE ${LIB})");
        assert!(spans
            .iter()
            .any(|(text, kind)| text == "target_link_libraries" && *kind == TokenKind::Function));
        assert!(
            spans
                .iter()
                .any(|(text, kind)| text == "${LIB}" && *kind == TokenKind::Macro)
        );

        let spans = highlighted("if (BUILD_TESTS AND NOT WIN32)");
        assert!(
            spans
                .iter()
                .any(|(text, kind)| text == "if" && *kind == TokenKind::Keyword)
        );
        assert!(
            spans
                .iter()
                .any(|(text, kind)| text == "AND" && *kind == TokenKind::Operator)
        );
        assert!(
            spans
                .iter()
                .any(|(text, kind)| text == "NOT" && *kind == TokenKind::Operator)
        );
    }

    #[test]
    fn highlights_comments_strings_and_bracket_arguments() {
        let spans = highlighted("message(\"hello # world\") # done");
        assert!(
            spans
                .iter()
                .any(|(text, kind)| text == "\"hello # world\"" && *kind == TokenKind::String)
        );
        assert!(
            spans
                .iter()
                .any(|(text, kind)| text == "# done" && *kind == TokenKind::Comment)
        );

        let spans = highlighted("set(SOURCE [[raw ( text ]])");
        assert!(
            spans
                .iter()
                .any(|(text, kind)| text == "[[raw ( text ]]" && *kind == TokenKind::String)
        );
    }

    #[test]
    fn carries_bracket_arguments_across_lines() {
        let (_, state) = CMakeProvider.highlight("set(X [[line one", HighlightState::default());
        assert_eq!(state.mode, LexMode::MultiLineString { indented: false });
        let (spans, state) = CMakeProvider.highlight("line two]])", state);
        assert_eq!(state.mode, LexMode::None);
        assert_eq!(spans[0].kind, TokenKind::String);
    }

    #[test]
    fn outlines_functions_targets_and_variables() {
        let text = "project(demo)\nfunction(helper value)\nendfunction()\nadd_executable(app main.c)\noption(BUILD_TESTS \"tests\" ON)\n";
        let symbols = cmake_symbols(text);
        let names: Vec<&str> = symbols.iter().map(|symbol| symbol.name.as_str()).collect();
        assert_eq!(names, vec!["demo", "helper", "app", "BUILD_TESTS"]);
        assert_eq!(symbols[0].kind, SymbolKind::Module);
        assert_eq!(symbols[1].kind, SymbolKind::Function);
        assert_eq!(symbols[2].kind, SymbolKind::Type);
        assert_eq!(symbols[3].kind, SymbolKind::Constant);
    }

    #[test]
    fn completes_common_commands() {
        let completions = CMakeProvider.completions("", 0, 0);
        assert!(
            completions
                .iter()
                .any(|item| item.label == "add_executable")
        );
        assert!(
            completions
                .iter()
                .any(|item| item.label == "target_link_libraries")
        );
    }

    #[test]
    fn hovers_commands_and_symbols() {
        let text = "add_executable(app main.c)\n";
        let hover = CMakeProvider.hover(text, 0, 3).expect("command hover");
        assert!(hover.title.starts_with("add_executable"));
        let hover = CMakeProvider.hover(text, 0, 17).expect("target hover");
        assert_eq!(hover.title, "type app");
    }

    #[test]
    fn reports_unbalanced_parentheses() {
        let diagnostics = CMakeProvider.diagnostics("add_executable(app main.c\n");
        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| diagnostic.message.contains("unclosed"))
        );
        assert!(
            CMakeProvider
                .diagnostics("add_executable(app main.c)\n")
                .is_empty()
        );
    }

    #[test]
    fn detects_a_file_named_cmake_lists() {
        let dir = std::env::temp_dir().join(format!("kemori-cmake-detect-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("CMakeLists.txt");
        std::fs::write(
            &path,
            "cmake_minimum_required(VERSION 3.25)\nproject(demo)\n",
        )
        .unwrap();
        let detected = crate::language::LanguageService::builtin().detect_file(&path, &[]);
        assert_eq!(detected.language, LanguageId::CMake);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
