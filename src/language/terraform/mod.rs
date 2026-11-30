//! Terraform/HCL provider.
//!
//! HCL is block- and attribute-oriented: `resource "type" "name" { … }`,
//! `variable "name" { … }`, attribute assignments with `=`, `#`/`//`/`/* */`
//! comments, quoted strings with `${}` interpolation, heredocs and built-in
//! functions. The provider highlights those forms, outlines blocks, completes
//! block types and functions, and diagnoses missing or duplicate block labels.
//! The pinned `terraform-ls` server adds semantic completion, hover and
//! navigation; `terraform fmt` formats and the Terraform CLI provides tasks.

use crate::language::completion::{Completion, CompletionKind};
use crate::language::data::push_merged;
use crate::language::detection::LanguageDescriptor;
use crate::language::diagnostics::{Diagnostic, Severity, TextPos};
use crate::language::id::LanguageId;
use crate::language::provider::{
    Capability, HighlightSpan, HighlightState, LanguageProvider, TokenKind,
};
use crate::language::symbols::{Symbol, SymbolKind};

const BLOCKS: &[(&str, usize)] = &[
    ("terraform", 0),
    ("locals", 0),
    ("provider", 1),
    ("variable", 1),
    ("output", 1),
    ("module", 1),
    ("resource", 2),
    ("data", 2),
    ("moved", 0),
    ("import", 0),
    ("check", 1),
];

const KEYWORDS: &[&str] = &[
    "resource",
    "data",
    "variable",
    "output",
    "module",
    "provider",
    "terraform",
    "locals",
    "backend",
    "required_providers",
    "required_version",
    "lifecycle",
    "provisioner",
    "connection",
    "dynamic",
    "content",
    "for_each",
    "count",
    "depends_on",
    "moved",
    "import",
    "check",
    "for",
    "in",
    "if",
    "true",
    "false",
    "null",
];

const FUNCTIONS: &[&str] = &[
    "abs",
    "alltrue",
    "anytrue",
    "can",
    "ceil",
    "chomp",
    "cidrhost",
    "cidrnetmask",
    "cidrsubnet",
    "coalesce",
    "compact",
    "concat",
    "contains",
    "csvdecode",
    "dirname",
    "distinct",
    "element",
    "file",
    "filebase64",
    "fileexists",
    "fileset",
    "flatten",
    "floor",
    "format",
    "formatdate",
    "fromjson",
    "join",
    "jsondecode",
    "jsonencode",
    "keys",
    "length",
    "lookup",
    "lower",
    "matchkeys",
    "max",
    "merge",
    "min",
    "one",
    "parseint",
    "pathexpand",
    "range",
    "regex",
    "replace",
    "reverse",
    "setintersection",
    "setproduct",
    "setsubtract",
    "setunion",
    "slice",
    "sort",
    "split",
    "strrev",
    "substr",
    "templatefile",
    "timeadd",
    "timestamp",
    "title",
    "toset",
    "tomap",
    "tonumber",
    "tostring",
    "transpose",
    "trim",
    "trimprefix",
    "trimspace",
    "trimsuffix",
    "try",
    "upper",
    "urlencode",
    "uuid",
    "values",
    "yamlencode",
    "yamldecode",
    "zipmap",
];

pub struct TerraformProvider;

impl LanguageProvider for TerraformProvider {
    fn id(&self) -> LanguageId {
        LanguageId::Terraform
    }

    fn display_name(&self) -> &'static str {
        "Terraform"
    }

    fn descriptor(&self) -> LanguageDescriptor {
        LanguageDescriptor {
            id: LanguageId::Terraform,
            extensions: &["tf", "tfvars", "hcl"],
            project_markers: &[],
            file_names: &["terraform.tfvars", "terraform.tfvars.json"],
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
            Capability::Formatting,
        ]
    }

    fn format(
        &self,
        _path: &std::path::Path,
        text: &str,
    ) -> crate::language::format::FormatOutcome {
        crate::language::format::terraform(text)
    }

    fn formatter(&self) -> Option<&'static str> {
        Some("terraform")
    }

    fn diagnostics(&self, text: &str) -> Vec<crate::language::diagnostics::Diagnostic> {
        terraform_diagnostics(text)
    }

    fn symbols(&self, text: &str) -> Vec<Symbol> {
        terraform_symbols(text)
    }

    fn completions(&self, _text: &str, _line: usize, _col: usize) -> Vec<Completion> {
        BLOCKS
            .iter()
            .map(|(name, _)| {
                Completion::new(*name, CompletionKind::Keyword).with_metadata(
                    "Terraform block".to_string(),
                    String::new(),
                    None,
                )
            })
            .chain(FUNCTIONS.iter().map(|name| {
                Completion::new(*name, CompletionKind::Function).with_metadata(
                    "Terraform function".to_string(),
                    String::new(),
                    None,
                )
            }))
            .collect()
    }

    fn hover(&self, text: &str, line: usize, col: usize) -> Option<crate::language::hover::Hover> {
        let word = crate::language::symbols::word_at(text, line, col)?;
        if let Some((name, _)) = BLOCKS.iter().find(|(name, _)| *name == word) {
            return Some(crate::language::hover::Hover::new(
                *name,
                None,
                vec![format!("Terraform `{name}` block")],
            ));
        }
        if FUNCTIONS.iter().any(|name| *name == word) {
            return Some(crate::language::hover::Hover::new(
                format!("{word}()"),
                Some(SymbolKind::Function),
                vec!["Terraform built-in function".to_string()],
            ));
        }
        if let Some(symbol) = self.symbols(text).into_iter().find(|symbol| {
            symbol.name == word
                || symbol.name.split('.').any(|part| part == word)
                || symbol.name.ends_with(&format!(".{word}"))
        }) {
            let source = text.lines().nth(symbol.line).unwrap_or("").trim();
            return Some(crate::language::hover::Hover::new(
                format!("{} {}", symbol.kind.label(), symbol.name),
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
        let mut next = HighlightState::default();
        let mut i = 0;

        if state.in_block_comment {
            if let Some(end) = find_seq(&chars, 0, "*/") {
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
        }

        while i < len {
            let c = chars[i];
            if c.is_whitespace() {
                i += 1;
                continue;
            }
            if chars[i..].starts_with(&['/', '/']) || c == '#' {
                push(&mut spans, i, len, TokenKind::Comment);
                break;
            }
            if chars[i..].starts_with(&['/', '*']) {
                if let Some(end) = find_seq(&chars, i, "*/") {
                    push(&mut spans, i, end, TokenKind::Comment);
                    i = end;
                } else {
                    push(&mut spans, i, len, TokenKind::Comment);
                    next.in_block_comment = true;
                    break;
                }
                continue;
            }
            if chars[i..].starts_with(&['<', '<']) {
                // Heredoc opener: the body is left plain; the marker itself is
                // a string token so braces immediately after are not mistaken.
                push(&mut spans, i, len, TokenKind::String);
                break;
            }
            if c == '"' {
                let mut j = i + 1;
                while j < len && chars[j] != '"' {
                    if chars[j] == '\\' {
                        j += 1;
                    }
                    j += 1;
                }
                let stop = (j + 1).min(len);
                push(&mut spans, i, stop, TokenKind::String);
                i = stop;
                continue;
            }
            if c.is_ascii_digit() {
                let start = i;
                i += 1;
                while i < len && (chars[i].is_ascii_alphanumeric() || matches!(chars[i], '.' | '_'))
                {
                    i += 1;
                }
                push(&mut spans, start, i, TokenKind::Number);
                continue;
            }
            if matches!(
                c,
                '{' | '}'
                    | '('
                    | ')'
                    | '['
                    | ']'
                    | '='
                    | ','
                    | ':'
                    | '.'
                    | '?'
                    | '+'
                    | '-'
                    | '*'
                    | '/'
                    | '%'
                    | '<'
                    | '>'
                    | '!'
                    | '&'
                    | '|'
            ) {
                push(&mut spans, i, i + 1, TokenKind::Operator);
                i += 1;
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
                let kind = if KEYWORDS.iter().any(|name| *name == word) {
                    Some(TokenKind::Keyword)
                } else if FUNCTIONS.iter().any(|name| *name == word)
                    && chars.get(look) == Some(&'(')
                {
                    Some(TokenKind::Function)
                } else if chars.get(look) == Some(&'=') {
                    Some(TokenKind::Attribute)
                } else if word.chars().next().is_some_and(|c| c.is_ascii_uppercase()) {
                    Some(TokenKind::Type)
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

fn find_seq(chars: &[char], from: usize, needle: &str) -> Option<usize> {
    let needle: Vec<char> = needle.chars().collect();
    let mut i = from;
    while i + needle.len() <= chars.len() {
        if chars[i..i + needle.len()] == needle[..] {
            return Some(i + needle.len());
        }
        i += 1;
    }
    None
}

/// Skip a heredoc body, starting after the opener on `line`.
fn heredoc_delimiter(line: &str) -> Option<String> {
    let marker = line.find("<<")?;
    let rest = line[marker + 2..].trim_start();
    let rest = rest.strip_prefix('-').unwrap_or(rest);
    let name: String = rest
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect();
    (!name.is_empty()).then_some(name)
}

fn terraform_symbols(text: &str) -> Vec<Symbol> {
    let mut found: Vec<Symbol> = Vec::new();
    let mut heredoc: Option<String> = None;
    let mut in_block_comment = false;

    for (line_no, line) in text.lines().enumerate() {
        if let Some(delimiter) = heredoc.take() {
            if line.trim() == delimiter {
                continue;
            }
            heredoc = Some(delimiter);
            continue;
        }
        if in_block_comment {
            if line.contains("*/") {
                in_block_comment = false;
            }
            continue;
        }
        let trimmed = line.trim_start();
        if trimmed.starts_with("/*") {
            if !trimmed.contains("*/") {
                in_block_comment = true;
            }
            continue;
        }
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with("//") {
            continue;
        }
        if let Some(delimiter) = heredoc_delimiter(trimmed) {
            heredoc = Some(delimiter);
            continue;
        }
        let Some((block, labels)) = block_header(trimmed) else {
            continue;
        };
        let indent = line.chars().take_while(|c| c.is_whitespace()).count();
        let name = block_name(block, &labels);
        if name.is_empty() || found.iter().any(|symbol| symbol.name == name) {
            continue;
        }
        let kind = match block {
            "resource" | "data" => SymbolKind::Type,
            "module" | "provider" | "terraform" | "locals" => SymbolKind::Module,
            _ => SymbolKind::Key,
        };
        found.push(Symbol::new(name, kind, line_no, indent));
    }
    found
}

fn terraform_diagnostics(text: &str) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    let mut addresses: Vec<String> = Vec::new();
    let mut heredoc: Option<String> = None;
    let mut in_block_comment = false;

    for (line_no, line) in text.lines().enumerate() {
        if let Some(delimiter) = heredoc.take() {
            if line.trim() == delimiter {
                continue;
            }
            heredoc = Some(delimiter);
            continue;
        }
        if in_block_comment {
            if line.contains("*/") {
                in_block_comment = false;
            }
            continue;
        }
        let trimmed = line.trim_start();
        if trimmed.starts_with("/*") {
            if !trimmed.contains("*/") {
                in_block_comment = true;
            }
            continue;
        }
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with("//") {
            continue;
        }
        if let Some(delimiter) = heredoc_delimiter(trimmed) {
            heredoc = Some(delimiter);
            continue;
        }
        let Some((block, labels)) = block_header(trimmed) else {
            continue;
        };
        let Some((_, expected)) = BLOCKS.iter().find(|(name, _)| *name == block) else {
            continue;
        };
        if labels.len() < *expected {
            diagnostics.push(Diagnostic::new(
                TextPos::new(line_no, 0),
                TextPos::new(line_no, line.chars().count()),
                Severity::Warning,
                format!(
                    "`{block}` block needs {expected} label{}",
                    if *expected == 1 { "" } else { "s" }
                ),
            ));
            continue;
        }
        let address = block_name(block, &labels);
        if addresses.iter().any(|seen| seen == &address) {
            diagnostics.push(Diagnostic::new(
                TextPos::new(line_no, 0),
                TextPos::new(line_no, line.chars().count()),
                Severity::Warning,
                format!("block `{address}` is defined more than once"),
            ));
        } else {
            addresses.push(address);
        }
    }

    diagnostics
}

/// A block keyword and its quoted labels from a line such as
/// `resource "aws_instance" "web" {`.
fn block_header(line: &str) -> Option<(&str, Vec<String>)> {
    let mut parts = line.split_whitespace();
    let block = parts.next()?;
    if !BLOCKS.iter().any(|(name, _)| *name == block) {
        return None;
    }
    let mut labels = Vec::new();
    for part in parts {
        if part.starts_with('{') {
            break;
        }
        let label = part.trim_matches('"').trim_end_matches('{');
        if !label.is_empty() && label != "\"" {
            labels.push(label.to_string());
        }
    }
    Some((block, labels))
}

fn block_name(block: &str, labels: &[String]) -> String {
    match block {
        "resource" if labels.len() >= 2 => format!("{}.{}", labels[0], labels[1]),
        "data" if labels.len() >= 2 => format!("data.{}.{}", labels[0], labels[1]),
        "variable" if !labels.is_empty() => format!("variable.{}", labels[0]),
        "output" if !labels.is_empty() => format!("output.{}", labels[0]),
        "module" if !labels.is_empty() => format!("module.{}", labels[0]),
        "provider" if !labels.is_empty() => format!("provider.{}", labels[0]),
        "check" if !labels.is_empty() => format!("check.{}", labels[0]),
        _ => block.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn highlighted(line: &str) -> Vec<(String, TokenKind)> {
        let chars: Vec<char> = line.chars().collect();
        TerraformProvider
            .highlight(line, HighlightState::default())
            .0
            .into_iter()
            .map(|span| (chars[span.range.clone()].iter().collect(), span.kind))
            .collect()
    }

    #[test]
    fn descriptor_recognises_terraform_files() {
        let descriptor = TerraformProvider.descriptor();
        assert_eq!(descriptor.id, LanguageId::Terraform);
        assert!(descriptor.extensions.contains(&"tf"));
        assert!(descriptor.extensions.contains(&"tfvars"));
        assert!(descriptor.extensions.contains(&"hcl"));
    }

    #[test]
    fn highlights_blocks_attributes_strings_and_functions() {
        let spans = highlighted(r#"resource "aws_instance" "web" { ami = "ami-1" }"#);
        assert!(
            spans
                .iter()
                .any(|(text, kind)| text == "resource" && *kind == TokenKind::Keyword)
        );
        assert!(
            spans
                .iter()
                .any(|(text, kind)| text == "\"aws_instance\"" && *kind == TokenKind::String)
        );

        let spans = highlighted(r#"name = upper("x")"#);
        assert!(
            spans
                .iter()
                .any(|(text, kind)| text == "name" && *kind == TokenKind::Attribute)
        );
        assert!(
            spans
                .iter()
                .any(|(text, kind)| text == "upper" && *kind == TokenKind::Function)
        );

        let spans = highlighted(r#"value = "x""#);
        assert!(
            spans
                .iter()
                .any(|(text, kind)| text == "\"x\"" && *kind == TokenKind::String)
        );
    }

    #[test]
    fn highlights_comments_and_heredocs() {
        let spans = highlighted("# comment");
        assert_eq!(spans[0].1, TokenKind::Comment);
        let spans = highlighted("value = <<-EOT");
        assert!(
            spans
                .iter()
                .any(|(text, kind)| text == "<<-EOT" && *kind == TokenKind::String)
        );
        let (_, state) = TerraformProvider.highlight("/* start", HighlightState::default());
        assert!(state.in_block_comment);
    }

    #[test]
    fn outlines_resources_variables_and_modules() {
        let text = "resource \"aws_instance\" \"web\" {\n  ami = \"x\"\n}\nvariable \"name\" {}\nmodule \"vpc\" {}\ndata \"aws_ami\" \"latest\" {}\n";
        let symbols = terraform_symbols(text);
        let names: Vec<&str> = symbols.iter().map(|symbol| symbol.name.as_str()).collect();
        assert_eq!(
            names,
            vec![
                "aws_instance.web",
                "variable.name",
                "module.vpc",
                "data.aws_ami.latest"
            ]
        );
        assert_eq!(symbols[0].kind, SymbolKind::Type);
        assert_eq!(symbols[2].kind, SymbolKind::Module);
    }

    #[test]
    fn diagnoses_missing_and_duplicate_labels() {
        let missing = terraform_diagnostics("resource \"aws_instance\" {\n}\n");
        assert!(
            missing
                .iter()
                .any(|diagnostic| diagnostic.message.contains("needs 2 labels"))
        );
        let duplicate = terraform_diagnostics(
            "resource \"aws_instance\" \"web\" {}\nresource \"aws_instance\" \"web\" {}\n",
        );
        assert!(
            duplicate
                .iter()
                .any(|diagnostic| diagnostic.message.contains("more than once"))
        );
        assert!(terraform_diagnostics("resource \"aws_instance\" \"web\" {}\n").is_empty());
    }

    #[test]
    fn ignores_block_headers_inside_heredocs() {
        let text = "output \"x\" {\n  value = <<-EOT\nresource \"fake\" \"thing\" {\nEOT\n}\n";
        assert!(terraform_diagnostics(text).is_empty());
        let symbols = terraform_symbols(text);
        assert_eq!(symbols.len(), 1);
        assert_eq!(symbols[0].name, "output.x");
    }

    #[test]
    fn completes_blocks_and_functions() {
        let completions = TerraformProvider.completions("", 0, 0);
        assert!(completions.iter().any(|item| item.label == "resource"));
        assert!(completions.iter().any(|item| item.label == "variable"));
        assert!(completions.iter().any(|item| item.label == "templatefile"));
    }

    #[test]
    fn hovers_blocks_functions_and_definitions() {
        let text = "resource \"aws_instance\" \"web\" {}\n";
        let block = TerraformProvider.hover(text, 0, 2).expect("block hover");
        assert_eq!(block.title, "resource");
        let definition = TerraformProvider
            .hover(text, 0, 20)
            .expect("resource hover");
        assert!(definition.title.contains("aws_instance.web"));
    }

    #[test]
    fn detects_terraform_files() {
        let dir =
            std::env::temp_dir().join(format!("kemori-terraform-detect-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for name in ["main.tf", "terraform.tfvars", "override.hcl"] {
            let path = dir.join(name);
            std::fs::write(&path, "variable \"name\" {}\n").unwrap();
            let detected = crate::language::LanguageService::builtin().detect_file(&path, &[]);
            assert_eq!(detected.language, LanguageId::Terraform, "{name}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
