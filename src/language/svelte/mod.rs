//! Svelte component provider.
//!
//! Svelte files combine HTML template, JavaScript/TypeScript script and CSS
//! style blocks with `{#if …}`/`{:else}`/`{/if}` template control syntax. The
//! HTML provider highlights tags, embedded script/style and tag diagnostics;
//! this provider adds Svelte block-marker highlighting, block and rune
//! completion, script-declaration symbols and template `id` anchors. The
//! Svelte language server supplies semantic features and Prettier formats.

use crate::language::completion::{Completion, CompletionKind};
use crate::language::detection::LanguageDescriptor;
use crate::language::diagnostics::Diagnostic;
use crate::language::format::FormatOutcome;
use crate::language::html::HtmlProvider;
use crate::language::id::LanguageId;
use crate::language::provider::{
    Capability, Embed, HighlightSpan, HighlightState, LanguageProvider, TokenKind,
};
use crate::language::symbols::{Location, Symbol, word_at};
use crate::language::web::WebProvider;

use std::path::Path;

const SVELTE_BLOCKS: &[&str] = &[
    "#await", "#each", "#if", "#key", "#snippet", ":else", ":then", ":catch", "/await", "/each",
    "/if", "/key", "/snippet", "@const", "@debug", "@html", "@render",
];

const SVELTE_RUNES: &[(&str, &str)] = &[
    ("$bindable", "Declare a bindable component prop."),
    ("$derived", "Create a derived Svelte 5 value."),
    ("$effect", "Run a side effect after reactive updates."),
    ("$inspect", "Log reactive values in development."),
    ("$props", "Read component props in Svelte 5."),
    ("$state", "Create reactive Svelte 5 state."),
];

pub struct SvelteProvider;

impl LanguageProvider for SvelteProvider {
    fn id(&self) -> LanguageId {
        LanguageId::Svelte
    }

    fn display_name(&self) -> &'static str {
        "Svelte"
    }

    fn descriptor(&self) -> LanguageDescriptor {
        LanguageDescriptor {
            id: LanguageId::Svelte,
            extensions: &["svelte"],
            project_markers: &[],
            file_names: &[],
            shebangs: &[],
            content_hints: &["<script", "<style", "{#if", "{#each"],
        }
    }

    fn capabilities(&self) -> &'static [Capability] {
        &[
            Capability::SyntaxHighlighting,
            Capability::Diagnostics,
            Capability::DocumentSymbols,
            Capability::GotoDefinition,
            Capability::GotoReference,
            Capability::Completion,
            Capability::Hover,
            Capability::Formatting,
        ]
    }

    fn diagnostics(&self, text: &str) -> Vec<Diagnostic> {
        HtmlProvider.diagnostics(text)
    }

    fn symbols(&self, text: &str) -> Vec<Symbol> {
        let mut symbols = HtmlProvider.symbols(text);
        for symbol in svelte_script_symbols(text) {
            if !symbols
                .iter()
                .any(|existing| existing.name == symbol.name && existing.line == symbol.line)
            {
                symbols.push(symbol);
            }
        }
        symbols
    }

    fn definition(&self, text: &str, line: usize, col: usize) -> Option<Symbol> {
        let word = word_at(text, line, col)?;
        self.symbols(text)
            .into_iter()
            .find(|symbol| symbol.name == word)
    }

    fn references(&self, text: &str, line: usize, col: usize) -> Vec<Location> {
        match word_at(text, line, col) {
            Some(word) => crate::language::symbols::locations_of_word(text, &word),
            None => Vec::new(),
        }
    }

    fn completions(&self, text: &str, line: usize, col: usize) -> Vec<Completion> {
        let mut completions = HtmlProvider.completions(text, line, col);
        completions.extend(
            SVELTE_BLOCKS
                .iter()
                .map(|block| Completion::new(*block, CompletionKind::Keyword)),
        );
        completions.extend(SVELTE_RUNES.iter().map(|(name, doc)| {
            Completion::new(*name, CompletionKind::Function).with_metadata(
                "Svelte 5 rune".to_string(),
                doc.to_string(),
                None,
            )
        }));
        completions
    }

    fn format(&self, path: &Path, text: &str) -> FormatOutcome {
        crate::language::format::svelte(path, text)
    }

    fn formatter(&self) -> Option<&'static str> {
        Some("prettier")
    }

    fn hover(&self, text: &str, line: usize, col: usize) -> Option<crate::language::hover::Hover> {
        crate::language::hover::describe(text, line, col, &self.symbols(text))
    }

    fn line_comment(&self) -> &'static str {
        "<!--"
    }

    fn highlight(&self, line: &str, state: HighlightState) -> (Vec<HighlightSpan>, HighlightState) {
        let (mut spans, next) = HtmlProvider.highlight(line, state);
        if next.embed == Embed::None && state.embed == Embed::None {
            let mut markers = Vec::new();
            svelte_block_markers(line, &spans, &mut markers);
            if !markers.is_empty() {
                spans.extend(markers);
                spans.sort_by_key(|span| span.range.start);
            }
        }
        (spans, next)
    }
}

/// Highlight `{#if}`, `{/if}`, `{:else}` and `{@html}` markers outside tags.
fn svelte_block_markers(line: &str, existing: &[HighlightSpan], out: &mut Vec<HighlightSpan>) {
    let chars: Vec<char> = line.chars().collect();
    let len = chars.len();
    let mut i = 0;
    let mut in_tag = false;
    let mut quote: Option<char> = None;

    while i < len {
        let c = chars[i];
        if let Some(current) = quote {
            if c == current {
                quote = None;
            }
            i += 1;
            continue;
        }
        if in_tag {
            if c == '"' || c == '\'' {
                quote = Some(c);
            } else if c == '>' {
                in_tag = false;
            }
            i += 1;
            continue;
        }
        if c == '<'
            && chars
                .get(i + 1)
                .is_some_and(|next| next.is_alphabetic() || *next == '/' || *next == '!')
        {
            in_tag = true;
            i += 1;
            continue;
        }
        if c == '{'
            && let Some(offset) = chars[i + 1..].iter().position(|c| *c == '}')
        {
            let end = i + 1 + offset + 1;
            let marker: String = chars[i..end].iter().collect();
            let is_marker = marker.starts_with("{#")
                || marker.starts_with("{/")
                || marker.starts_with("{:")
                || marker.starts_with("{@");
            let overlaps = existing
                .iter()
                .any(|span| span.range.start < end && i < span.range.end);
            if is_marker && !overlaps {
                out.push(HighlightSpan::new(i, end, TokenKind::Macro));
            }
            i = end;
            continue;
        }
        i += 1;
    }
}

/// Declarations from every `<script>` block, shifted back into the component.
fn svelte_script_symbols(text: &str) -> Vec<Symbol> {
    let mut symbols = Vec::new();
    let mut in_script = false;
    let mut typescript = false;
    let mut start_row = 0;
    let mut block = String::new();

    for (row, line) in text.lines().enumerate() {
        let lower = line.to_ascii_lowercase();
        if !in_script {
            let Some(open) = lower.find("<script") else {
                continue;
            };
            let Some(tag_end) = line[open..].find('>') else {
                continue;
            };
            in_script = true;
            start_row = row;
            typescript = lower[open..].contains("lang=\"ts")
                || lower[open..].contains("lang='ts'")
                || lower[open..].contains("lang=ts");
            block.clear();
            block.push_str(&line[open + tag_end + 1..]);
            block.push('\n');
            continue;
        }

        if let Some(close) = lower.find("</script") {
            block.push_str(&line[..close]);
            block.push('\n');
            append_script_symbols(&block, start_row, typescript, &mut symbols);
            in_script = false;
            block.clear();
        } else {
            block.push_str(line);
            block.push('\n');
        }
    }
    if in_script {
        append_script_symbols(&block, start_row, typescript, &mut symbols);
    }
    symbols
}

fn append_script_symbols(
    block: &str,
    start_row: usize,
    typescript: bool,
    symbols: &mut Vec<Symbol>,
) {
    let provider = if typescript {
        WebProvider::typescript()
    } else {
        WebProvider::javascript()
    };
    for mut symbol in provider.symbols(block) {
        symbol.line += start_row;
        symbols.push(symbol);
    }
}

#[cfg(test)]
mod tests;
