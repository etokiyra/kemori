//! XML language provider.
//!
//! XML is tag-oriented, so the provider scans tags, attributes, quoted values,
//! comments, CDATA sections and processing instructions. It outlines elements
//! that carry an `id` or `name` (plus the root), completes the common document
//! constructs, and diagnoses mismatched or unclosed tags. The pinned native
//! LemMinX server adds schema-aware completion, hover and validation.

use crate::language::completion::{Completion, CompletionKind};
use crate::language::data::push_merged;
use crate::language::detection::LanguageDescriptor;
use crate::language::diagnostics::{Diagnostic, Severity, TextPos};
use crate::language::id::LanguageId;
use crate::language::provider::{
    Capability, HighlightSpan, HighlightState, LanguageProvider, LexMode, TokenKind,
};
use crate::language::symbols::{Symbol, SymbolKind};

pub struct XmlProvider;

#[derive(Clone, Debug, PartialEq, Eq)]
struct Tag {
    name: String,
    line: usize,
    col: usize,
    closing: bool,
    self_closing: bool,
    attrs: Vec<(String, String)>,
}

impl LanguageProvider for XmlProvider {
    fn id(&self) -> LanguageId {
        LanguageId::Xml
    }

    fn display_name(&self) -> &'static str {
        "XML"
    }

    fn descriptor(&self) -> LanguageDescriptor {
        LanguageDescriptor {
            id: LanguageId::Xml,
            extensions: &["xml", "xsd", "xsl", "xslt", "svg", "xhtml"],
            project_markers: &[],
            file_names: &[],
            shebangs: &[],
            content_hints: &["<?xml", "<!DOCTYPE", "xmlns=", "<project"],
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
        crate::language::format::xml(text)
    }

    fn formatter(&self) -> Option<&'static str> {
        Some("xmllint")
    }

    fn diagnostics(&self, text: &str) -> Vec<Diagnostic> {
        xml_diagnostics(text)
    }

    fn symbols(&self, text: &str) -> Vec<Symbol> {
        xml_symbols(text)
    }

    fn completions(&self, _text: &str, _line: usize, _col: usize) -> Vec<Completion> {
        [
            (
                "<?xml?>",
                "XML declaration",
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>",
            ),
            ("<!-- -->", "Comment", "<!-- ${1:comment} -->"),
            ("<![CDATA[]]>", "CDATA section", "<![CDATA[${1:data}]]>"),
        ]
        .into_iter()
        .map(|(label, detail, text)| {
            Completion::new(label, CompletionKind::Keyword).with_metadata(
                detail.to_string(),
                text.to_string(),
                None,
            )
        })
        .collect()
    }

    fn hover(&self, text: &str, line: usize, col: usize) -> Option<crate::language::hover::Hover> {
        let word = crate::language::symbols::word_at(text, line, col)?;
        let tags = parse_tags(text);
        if let Some(tag) = tags
            .iter()
            .rev()
            .find(|tag| tag.line == line && tag.name == word)
        {
            let closing = text
                .lines()
                .enumerate()
                .skip(tag.line)
                .find_map(|(index, source)| {
                    let trimmed = source.trim_start();
                    (trimmed.starts_with(&format!("</{}", tag.name))).then_some(index + 1)
                });
            let mut body = vec![format!("element <{}>", tag.name)];
            if let Some(closing) = closing {
                body.push(format!("closing tag on line {closing}"));
            }
            return Some(crate::language::hover::Hover::new(
                format!("<{}>", tag.name),
                Some(SymbolKind::Key),
                body,
            ));
        }
        crate::language::hover::describe(text, line, col, &self.symbols(text))
    }

    fn line_comment(&self) -> &'static str {
        "<!--"
    }

    fn highlight(&self, line: &str, state: HighlightState) -> (Vec<HighlightSpan>, HighlightState) {
        let chars: Vec<char> = line.chars().collect();
        let len = chars.len();
        let mut spans = Vec::new();
        let mut i = 0;
        let mut next = HighlightState::default();

        if state.in_block_comment {
            if let Some(end) = find_seq(&chars, 0, "-->") {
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
            if let Some(end) = find_seq(&chars, 0, "]]>") {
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
        } else if state.mode == LexMode::JsxTag {
            if let Some(end) = scan_tag_tail(&chars, 0, len, &mut spans) {
                i = end;
            } else {
                return (
                    spans,
                    HighlightState {
                        mode: LexMode::JsxTag,
                        ..Default::default()
                    },
                );
            }
        }

        while i < len {
            let c = chars[i];

            if c != '<' {
                if c == '&'
                    && let Some(end) = find_seq(&chars, i, ";")
                {
                    push(&mut spans, i, end, TokenKind::Constant);
                    i = end;
                } else {
                    i += 1;
                }
                continue;
            }

            if chars[i..].starts_with(&['<', '!', '-', '-']) {
                if let Some(end) = find_seq(&chars, i, "-->") {
                    push(&mut spans, i, end, TokenKind::Comment);
                    i = end;
                } else {
                    push(&mut spans, i, len, TokenKind::Comment);
                    next.in_block_comment = true;
                    break;
                }
                continue;
            }
            if chars[i..].starts_with(&['<', '!', '[', 'C', 'D', 'A', 'T', 'A', '[']) {
                if let Some(end) = find_seq(&chars, i, "]]>") {
                    push(&mut spans, i, end, TokenKind::String);
                    i = end;
                } else {
                    push(&mut spans, i, len, TokenKind::String);
                    next.mode = LexMode::MultiLineString { indented: false };
                    break;
                }
                continue;
            }
            if chars[i..].starts_with(&['<', '?']) {
                if let Some(end) = find_seq(&chars, i, "?>") {
                    push(&mut spans, i, end, TokenKind::Attribute);
                    i = end;
                } else {
                    push(&mut spans, i, len, TokenKind::Attribute);
                    break;
                }
                continue;
            }
            if chars[i..].starts_with(&['<', '!']) {
                if let Some(end) = find_seq(&chars, i, ">") {
                    push(&mut spans, i, end, TokenKind::Keyword);
                    i = end;
                } else {
                    push(&mut spans, i, len, TokenKind::Keyword);
                    break;
                }
                continue;
            }

            if let Some(end) = scan_tag(&chars, i, len, &mut spans) {
                i = end;
            } else {
                next.mode = LexMode::JsxTag;
                break;
            }
        }

        (spans, next)
    }
}

fn push(spans: &mut Vec<HighlightSpan>, start: usize, end: usize, kind: TokenKind) {
    if start < end {
        push_merged(spans, HighlightSpan::new(start, end, kind));
    }
}

/// End index (exclusive) of `needle` starting at or after `from`.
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

/// Highlight a tag starting at `<`; return the index after `>`, or `None` when
/// the tag continues on the next line.
fn scan_tag(
    chars: &[char],
    start: usize,
    end: usize,
    spans: &mut Vec<HighlightSpan>,
) -> Option<usize> {
    let mut i = start;
    push(spans, i, i + 1, TokenKind::Operator);
    i += 1;
    if chars.get(i) == Some(&'/') {
        push(spans, i, i + 1, TokenKind::Operator);
        i += 1;
    }
    while i < end && chars[i].is_whitespace() {
        i += 1;
    }
    let name_start = i;
    while i < end && !chars[i].is_whitespace() && !matches!(chars[i], '>' | '/') {
        i += 1;
    }
    push(spans, name_start, i, TokenKind::Type);
    scan_tag_tail(chars, i, end, spans)
}

/// Highlight attributes and the closing `>` of a tag.
fn scan_tag_tail(
    chars: &[char],
    start: usize,
    end: usize,
    spans: &mut Vec<HighlightSpan>,
) -> Option<usize> {
    let mut i = start;
    loop {
        while i < end && chars[i].is_whitespace() {
            i += 1;
        }
        if i >= end {
            return None;
        }
        if chars[i] == '>' {
            push(spans, i, i + 1, TokenKind::Operator);
            return Some(i + 1);
        }
        if chars[i] == '/' && chars.get(i + 1) == Some(&'>') {
            push(spans, i, i + 2, TokenKind::Operator);
            return Some(i + 2);
        }
        let attr_start = i;
        while i < end && !chars[i].is_whitespace() && !matches!(chars[i], '=' | '>' | '/') {
            i += 1;
        }
        push(spans, attr_start, i, TokenKind::Attribute);
        while i < end && chars[i].is_whitespace() {
            i += 1;
        }
        if i < end && chars[i] == '=' {
            push(spans, i, i + 1, TokenKind::Operator);
            i += 1;
            while i < end && chars[i].is_whitespace() {
                i += 1;
            }
            if i < end && matches!(chars[i], '"' | '\'') {
                let quote = chars[i];
                let value_start = i;
                i += 1;
                while i < end && chars[i] != quote {
                    i += 1;
                }
                if i < end {
                    i += 1;
                }
                push(spans, value_start, i, TokenKind::String);
            }
        } else if i == attr_start {
            i += 1;
        }
    }
}

fn new_scanner(chars: &[char]) -> Scanner<'_> {
    Scanner {
        chars,
        i: 0,
        line: 0,
        col: 0,
    }
}

struct Scanner<'a> {
    chars: &'a [char],
    i: usize,
    line: usize,
    col: usize,
}

impl Scanner<'_> {
    fn peek(&self, offset: usize) -> Option<char> {
        self.chars.get(self.i + offset).copied()
    }

    fn bump(&mut self) -> Option<char> {
        let c = self.chars.get(self.i).copied()?;
        self.i += 1;
        if c == '\n' {
            self.line += 1;
            self.col = 0;
        } else {
            self.col += 1;
        }
        Some(c)
    }

    fn starts(&self, text: &str) -> bool {
        text.chars()
            .enumerate()
            .all(|(offset, c)| self.peek(offset) == Some(c))
    }

    fn skip_until(&mut self, terminator: &str) {
        while self.i < self.chars.len() {
            if self.starts(terminator) {
                for _ in terminator.chars() {
                    self.bump();
                }
                return;
            }
            self.bump();
        }
    }
}

fn parse_tags(text: &str) -> Vec<Tag> {
    let chars: Vec<char> = text.chars().collect();
    let mut scan = new_scanner(&chars);
    let mut tags = Vec::new();

    while scan.peek(0).is_some() {
        if scan.peek(0) != Some('<') {
            scan.bump();
            continue;
        }
        if scan.starts("<!--") {
            scan.skip_until("-->");
            continue;
        }
        if scan.starts("<![CDATA[") {
            scan.skip_until("]]>");
            continue;
        }
        if scan.starts("<?") {
            scan.skip_until("?>");
            continue;
        }
        if scan.starts("<!") {
            skip_doctype(&mut scan);
            continue;
        }

        let line = scan.line;
        let col = scan.col;
        scan.bump();
        let closing = scan.peek(0) == Some('/');
        if closing {
            scan.bump();
        }
        while scan.peek(0).is_some_and(char::is_whitespace) {
            scan.bump();
        }
        let mut name = String::new();
        while let Some(c) = scan.peek(0) {
            if c.is_whitespace() || c == '>' || c == '/' {
                break;
            }
            name.push(c);
            scan.bump();
        }
        if name.is_empty() {
            continue;
        }

        let mut attrs = Vec::new();
        let mut self_closing = false;
        let mut closed = false;
        loop {
            while scan.peek(0).is_some_and(char::is_whitespace) {
                scan.bump();
            }
            match scan.peek(0) {
                None => break,
                Some('>') => {
                    scan.bump();
                    closed = true;
                    break;
                }
                Some('/') if scan.peek(1) == Some('>') => {
                    scan.bump();
                    scan.bump();
                    self_closing = true;
                    closed = true;
                    break;
                }
                Some('/') => {
                    scan.bump();
                }
                Some(_) => {
                    let mut attr = String::new();
                    while let Some(c) = scan.peek(0) {
                        if c.is_whitespace() || matches!(c, '=' | '>' | '/') {
                            break;
                        }
                        attr.push(c);
                        scan.bump();
                    }
                    while scan.peek(0).is_some_and(char::is_whitespace) {
                        scan.bump();
                    }
                    let mut value = String::new();
                    if scan.peek(0) == Some('=') {
                        scan.bump();
                        while scan.peek(0).is_some_and(char::is_whitespace) {
                            scan.bump();
                        }
                        if let Some(quote @ ('"' | '\'')) = scan.peek(0) {
                            scan.bump();
                            while let Some(c) = scan.peek(0) {
                                scan.bump();
                                if c == quote {
                                    break;
                                }
                                value.push(c);
                            }
                        } else {
                            while let Some(c) = scan.peek(0) {
                                if c.is_whitespace() || c == '>' {
                                    break;
                                }
                                value.push(c);
                                scan.bump();
                            }
                        }
                    }
                    if !attr.is_empty() {
                        attrs.push((attr, value));
                    }
                }
            }
        }
        tags.push(Tag {
            name,
            line,
            col,
            closing,
            self_closing,
            attrs,
        });
        if !closed {
            break;
        }
    }

    tags
}

fn skip_doctype(scan: &mut Scanner<'_>) {
    let mut quote = None;
    while let Some(c) = scan.peek(0) {
        scan.bump();
        if let Some(active) = quote {
            if c == active {
                quote = None;
            }
        } else if matches!(c, '"' | '\'') {
            quote = Some(c);
        } else if c == '>' {
            return;
        }
    }
}

fn xml_symbols(text: &str) -> Vec<Symbol> {
    let tags = parse_tags(text);
    let mut found: Vec<Symbol> = Vec::new();
    let mut root_seen = false;
    for tag in tags.iter().filter(|tag| !tag.closing) {
        let mut keyed = false;
        for (name, value) in &tag.attrs {
            if !name.eq_ignore_ascii_case("id") && !name.eq_ignore_ascii_case("name") {
                continue;
            }
            if value.is_empty() || found.iter().any(|symbol| &symbol.name == value) {
                continue;
            }
            found.push(Symbol::new(
                value.clone(),
                SymbolKind::Key,
                tag.line,
                tag.col,
            ));
            keyed = true;
        }
        if !root_seen {
            root_seen = true;
            if !keyed && !found.iter().any(|symbol| symbol.name == tag.name) {
                found.push(Symbol::new(
                    tag.name.clone(),
                    SymbolKind::Key,
                    tag.line,
                    tag.col,
                ));
            }
        }
    }
    found
}

fn xml_diagnostics(text: &str) -> Vec<Diagnostic> {
    let tags = parse_tags(text);
    let mut diagnostics = Vec::new();
    let mut stack: Vec<&Tag> = Vec::new();

    for tag in &tags {
        if tag.self_closing {
            continue;
        }
        if tag.closing {
            if let Some(position) = stack.iter().rposition(|open| open.name == tag.name) {
                if position + 1 != stack.len()
                    && let Some(open) = stack.last()
                {
                    diagnostics.push(Diagnostic::new(
                        TextPos::new(tag.line, tag.col),
                        TextPos::new(tag.line, tag.col + tag.name.chars().count() + 2),
                        Severity::Error,
                        format!(
                            "closing `</{}>` does not match open `<{}>`",
                            tag.name, open.name
                        ),
                    ));
                }
                stack.truncate(position);
            } else if let Some(open) = stack.last() {
                diagnostics.push(Diagnostic::new(
                    TextPos::new(tag.line, tag.col),
                    TextPos::new(tag.line, tag.col + tag.name.chars().count() + 2),
                    Severity::Error,
                    format!(
                        "closing `</{}>` does not match open `<{}>`",
                        tag.name, open.name
                    ),
                ));
            } else {
                diagnostics.push(Diagnostic::new(
                    TextPos::new(tag.line, tag.col),
                    TextPos::new(tag.line, tag.col + tag.name.chars().count() + 2),
                    Severity::Error,
                    format!("closing `</{}>` has no open tag", tag.name),
                ));
            }
        } else {
            stack.push(tag);
        }
    }

    for tag in stack {
        diagnostics.push(Diagnostic::new(
            TextPos::new(tag.line, tag.col),
            TextPos::new(tag.line, tag.col + tag.name.chars().count() + 1),
            Severity::Error,
            format!("unclosed `<{}>` element", tag.name),
        ));
    }

    diagnostics
}

#[cfg(test)]
mod tests;
