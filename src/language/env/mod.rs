//! Dotenv (`.env`) provider.
//!
//! `.env` files carry secrets, so every analysis surface here is deliberately
//! value-blind: symbols contain keys only, hover says the value is hidden,
//! diagnostics never quote a value, and completion offers syntax rather than
//! file contents. The editor still shows the file itself, but nothing Kemori
//! adds to the outline, hover, diagnostics or completion can leak a value into
//! another panel, picker or log.

use crate::language::completion::{Completion, CompletionKind};
use crate::language::data::push_merged;
use crate::language::detection::LanguageDescriptor;
use crate::language::diagnostics::{Diagnostic, Severity, TextPos};
use crate::language::id::LanguageId;
use crate::language::provider::{
    Capability, HighlightSpan, HighlightState, LanguageProvider, TokenKind,
};
use crate::language::symbols::{Symbol, SymbolKind};

pub struct EnvProvider;

impl LanguageProvider for EnvProvider {
    fn id(&self) -> LanguageId {
        LanguageId::Env
    }

    fn display_name(&self) -> &'static str {
        "Env"
    }

    fn descriptor(&self) -> LanguageDescriptor {
        LanguageDescriptor {
            id: LanguageId::Env,
            extensions: &["env"],
            project_markers: &[],
            file_names: &[
                ".env",
                ".env.local",
                ".env.development",
                ".env.development.local",
                ".env.test",
                ".env.test.local",
                ".env.production",
                ".env.production.local",
                ".env.staging",
                ".env.ci",
                ".env.example",
                ".env.sample",
                ".env.template",
            ],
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

    fn scan_by_file_name(&self) -> bool {
        true
    }

    fn diagnostics(&self, text: &str) -> Vec<Diagnostic> {
        env_diagnostics(text)
    }

    fn symbols(&self, text: &str) -> Vec<Symbol> {
        env_symbols(text)
    }

    fn completions(&self, text: &str, _line: usize, _col: usize) -> Vec<Completion> {
        let mut items: Vec<Completion> = [
            ("export", "Export a variable to child processes"),
            ("# comment", "Comment"),
        ]
        .into_iter()
        .map(|(label, detail)| {
            Completion::new(label, CompletionKind::Keyword).with_metadata(
                detail.to_string(),
                String::new(),
                None,
            )
        })
        .collect();
        // Keys are safe to suggest; values must never be read into completion.
        for symbol in env_symbols(text) {
            if !items.iter().any(|item| item.label == symbol.name) {
                items.push(Completion::new(symbol.name, CompletionKind::Variable));
            }
        }
        items
    }

    fn buffer_word_completion(&self) -> bool {
        false
    }

    fn hover(&self, text: &str, line: usize, col: usize) -> Option<crate::language::hover::Hover> {
        let word = crate::language::symbols::word_at(text, line, col)?;
        if word == "export" {
            return Some(crate::language::hover::Hover::new(
                "export",
                None,
                vec!["export a variable to child processes".to_string()],
            ));
        }
        let source = text.lines().nth(line)?;
        if let Some((key, _value)) = entry(source)
            && key == word
        {
            // Never include the value: hover can be copied and read elsewhere.
            return Some(crate::language::hover::Hover::new(
                format!("environment variable {word}"),
                Some(SymbolKind::Variable),
                vec!["value is hidden".to_string()],
            ));
        }
        None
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
        let len = chars.len();
        let mut spans = Vec::new();
        let Some(first) = chars.iter().position(|c| !c.is_whitespace()) else {
            return (spans, HighlightState::default());
        };
        if chars[first] == '#' {
            push(&mut spans, first, len, TokenKind::Comment);
            return (spans, HighlightState::default());
        }

        let (key_start, key_end, separator) = match split(chars.as_slice(), first, len) {
            Some(parts) => parts,
            None => {
                if starts_with_export(&chars, first, len) {
                    push(
                        &mut spans,
                        first,
                        first + "export".len(),
                        TokenKind::Keyword,
                    );
                }
                return (spans, HighlightState::default());
            }
        };
        if starts_with_export(&chars, first, key_start) {
            push(
                &mut spans,
                first,
                first + "export".len(),
                TokenKind::Keyword,
            );
        }
        let key_end = trim_end(&chars, key_start, key_end);
        push(&mut spans, key_start, key_end, TokenKind::Attribute);
        push(&mut spans, separator, separator + 1, TokenKind::Operator);
        let value_start = trim_start(&chars, separator + 1, len);
        highlight_value(&chars, value_start, len, &mut spans);
        (spans, HighlightState::default())
    }
}

fn push(spans: &mut Vec<HighlightSpan>, start: usize, end: usize, kind: TokenKind) {
    if start < end {
        push_merged(spans, HighlightSpan::new(start, end, kind));
    }
}

fn starts_with_export(chars: &[char], start: usize, end: usize) -> bool {
    end >= start + 6
        && chars[start..start + 6].iter().copied().eq("export".chars())
        && (end == start + 6 || chars[start + 6].is_whitespace())
}

fn trim_start(chars: &[char], mut start: usize, end: usize) -> usize {
    while start < end && chars[start].is_whitespace() {
        start += 1;
    }
    start
}

fn trim_end(chars: &[char], start: usize, mut end: usize) -> usize {
    while end > start && chars[end - 1].is_whitespace() {
        end -= 1;
    }
    end
}

/// Key bounds and the `=` position for a dotenv entry.
///
/// Returns `(key_start, key_end_before_trim, separator)`.
fn split(chars: &[char], start: usize, end: usize) -> Option<(usize, usize, usize)> {
    let mut key_start = start;
    if starts_with_export(chars, start, end) {
        key_start = trim_start(chars, start + 6, end);
    }
    let mut i = key_start;
    while i < end {
        if chars[i] == '=' {
            return Some((key_start, i, i));
        }
        i += 1;
    }
    None
}

fn highlight_value(chars: &[char], start: usize, end: usize, spans: &mut Vec<HighlightSpan>) {
    let mut i = start;
    while i < end {
        match chars[i] {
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
            '$' => {
                let stop = variable_end(chars, i, end);
                push(spans, i, stop, TokenKind::Macro);
                i = stop;
            }
            _ => i += 1,
        }
    }
}

fn variable_end(chars: &[char], start: usize, end: usize) -> usize {
    let mut i = start + 1;
    if chars.get(i) == Some(&'{') {
        i += 1;
        while i < end && chars[i] != '}' {
            i += 1;
        }
        return (i + 1).min(end);
    }
    while i < end && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
        i += 1;
    }
    i
}

fn entry(line: &str) -> Option<(String, String)> {
    let chars: Vec<char> = line.chars().collect();
    let start = trim_start(&chars, 0, chars.len());
    if chars.get(start) == Some(&'#') {
        return None;
    }
    let (key_start, key_end, separator) = split(&chars, start, chars.len())?;
    let key: String = chars[key_start..trim_end(&chars, key_start, key_end)]
        .iter()
        .collect();
    let value: String = chars[trim_start(&chars, separator + 1, chars.len())..]
        .iter()
        .collect();
    Some((key, value.trim_end().to_string()))
}

fn env_symbols(text: &str) -> Vec<Symbol> {
    let mut found = Vec::new();
    for (line_no, line) in text.lines().enumerate() {
        let Some((key, _)) = entry(line) else {
            continue;
        };
        if key.is_empty() || found.iter().any(|symbol: &Symbol| symbol.name == key) {
            continue;
        }
        let indent = line.chars().take_while(|c| c.is_whitespace()).count();
        let col = if line.trim_start().starts_with("export ") {
            indent + "export ".len()
        } else {
            indent
        };
        found.push(Symbol::new(key, SymbolKind::Variable, line_no, col));
    }
    found
}

fn valid_key(key: &str) -> bool {
    let mut chars = key.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    (first.is_ascii_alphabetic() || first == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn env_diagnostics(text: &str) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    let mut seen: Vec<String> = Vec::new();

    for (line_no, line) in text.lines().enumerate() {
        let trimmed = line.trim_start();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let indent = line.chars().take_while(|c| c.is_whitespace()).count();
        let chars: Vec<char> = line.chars().collect();
        let start = indent;
        if starts_with_export(&chars, start, chars.len())
            && chars[start + 6..].iter().all(|c| c.is_whitespace())
        {
            diagnostics.push(Diagnostic::new(
                TextPos::new(line_no, indent),
                TextPos::new(line_no, indent + 6),
                Severity::Warning,
                "export needs a variable name after it",
            ));
            continue;
        }
        let Some((key_start, key_end, separator)) = split(&chars, start, chars.len()) else {
            diagnostics.push(Diagnostic::new(
                TextPos::new(line_no, indent),
                TextPos::new(line_no, line.chars().count()),
                Severity::Warning,
                "expected KEY=value",
            ));
            continue;
        };
        let key: String = chars[key_start..trim_end(&chars, key_start, key_end)]
            .iter()
            .collect();
        if key.is_empty() {
            diagnostics.push(Diagnostic::new(
                TextPos::new(line_no, key_start),
                TextPos::new(line_no, key_start + 1),
                Severity::Warning,
                "entry has no key before `=`",
            ));
            continue;
        }
        if !valid_key(&key) {
            diagnostics.push(Diagnostic::new(
                TextPos::new(line_no, key_start),
                TextPos::new(line_no, key_start + key.chars().count()),
                Severity::Warning,
                "variable names use letters, digits and underscores",
            ));
        }
        if seen.iter().any(|earlier| earlier == &key) {
            diagnostics.push(Diagnostic::new(
                TextPos::new(line_no, key_start),
                TextPos::new(line_no, key_start + key.chars().count()),
                Severity::Warning,
                format!("`{key}` is defined more than once"),
            ));
        } else {
            seen.push(key);
        }

        let value_start = trim_start(&chars, separator + 1, chars.len());
        if let Some(&quote @ ('"' | '\'')) = chars.get(value_start)
            && !chars[value_start + 1..].contains(&quote)
        {
            diagnostics.push(Diagnostic::new(
                TextPos::new(line_no, value_start),
                TextPos::new(line_no, line.chars().count()),
                Severity::Warning,
                "quoted value is missing its closing quote",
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
        EnvProvider
            .highlight(line, HighlightState::default())
            .0
            .into_iter()
            .map(|span| (chars[span.range.clone()].iter().collect(), span.kind))
            .collect()
    }

    #[test]
    fn descriptor_recognises_dotenv_files() {
        let descriptor = EnvProvider.descriptor();
        assert_eq!(descriptor.id, LanguageId::Env);
        assert!(descriptor.extensions.contains(&"env"));
        assert!(descriptor.file_names.contains(&".env"));
        assert!(descriptor.file_names.contains(&".env.local"));
        assert!(EnvProvider.scan_by_file_name());
    }

    #[test]
    fn highlights_export_keys_values_and_variables() {
        let spans = highlighted("export API_URL=https://example.test/${PATH}");
        assert!(
            spans
                .iter()
                .any(|(text, kind)| text == "export" && *kind == TokenKind::Keyword)
        );
        assert!(
            spans
                .iter()
                .any(|(text, kind)| text == "API_URL" && *kind == TokenKind::Attribute)
        );
        assert!(
            spans
                .iter()
                .any(|(text, kind)| text == "${PATH}" && *kind == TokenKind::Macro)
        );

        let spans = highlighted(r#"TOKEN="secret value""#);
        assert!(
            spans
                .iter()
                .any(|(text, kind)| text == "\"secret value\"" && *kind == TokenKind::String)
        );
    }

    #[test]
    fn highlights_full_line_comments_only() {
        let spans = highlighted("  # API_KEY=secret");
        assert_eq!(spans.len(), 1);
        assert_eq!(spans[0].1, TokenKind::Comment);
    }

    #[test]
    fn symbols_contain_keys_only() {
        let text = "export API_KEY=supersecret\nDB_URL=postgres://user:pass@db/x\n";
        let symbols = env_symbols(text);
        assert_eq!(symbols.len(), 2);
        assert_eq!(symbols[0].name, "API_KEY");
        assert_eq!(symbols[1].name, "DB_URL");
        assert!(
            symbols
                .iter()
                .all(|symbol| !symbol.name.contains("secret") && !symbol.name.contains("pass"))
        );
    }

    #[test]
    fn hover_never_reveals_the_value() {
        let text = "API_KEY=supersecret\n";
        let hover = EnvProvider.hover(text, 0, 1).expect("key hover");
        assert_eq!(hover.title, "environment variable API_KEY");
        assert!(hover.body.iter().all(|line| !line.contains("supersecret")));
    }

    #[test]
    fn diagnostics_never_quote_values() {
        let text =
            "API_KEY=supersecret\nBROKEN LINE\nAPI_KEY=other\nEMPTY=\nquoted=\"unterminated\n";
        let diagnostics = env_diagnostics(text);
        let messages = diagnostics
            .iter()
            .map(|diagnostic| diagnostic.message.as_str())
            .collect::<Vec<_>>();
        assert!(
            messages
                .iter()
                .any(|message| message.contains("expected KEY=value"))
        );
        assert!(
            messages
                .iter()
                .any(|message| message.contains("more than once"))
        );
        assert!(
            messages
                .iter()
                .any(|message| message.contains("closing quote"))
        );
        assert!(
            diagnostics
                .iter()
                .all(|diagnostic| !diagnostic.message.contains("supersecret")
                    && !diagnostic.message.contains("other")
                    && !diagnostic.message.contains("unterminated"))
        );
    }

    #[test]
    fn diagnoses_invalid_and_empty_keys() {
        let diagnostics = env_diagnostics("=value\nBAD KEY=value\nexport\n");
        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| diagnostic.message.contains("no key"))
        );
        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| diagnostic.message.contains("letters, digits"))
        );
        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| diagnostic.message.contains("export needs"))
        );
    }

    #[test]
    fn offers_syntax_completions() {
        let completions = EnvProvider.completions("API_KEY=supersecret\n", 0, 0);
        assert!(completions.iter().any(|item| item.label == "export"));
        assert!(completions.iter().any(|item| item.label == "# comment"));
        assert!(completions.iter().any(|item| item.label == "API_KEY"));
        assert!(
            completions
                .iter()
                .all(|item| !item.label.contains("supersecret")),
            "values must never become completion candidates"
        );
        assert!(!EnvProvider.buffer_word_completion());
    }

    #[test]
    fn detects_common_dotenv_names_and_extension() {
        let dir = std::env::temp_dir().join(format!("kemori-env-detect-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for name in [".env", ".env.local", ".env.example", "app.env"] {
            let path = dir.join(name);
            std::fs::write(&path, "API_KEY=secret\n").unwrap();
            let detected = crate::language::LanguageService::builtin().detect_file(&path, &[]);
            assert_eq!(
                detected.language,
                LanguageId::Env,
                "{name} should be detected as Env"
            );
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
