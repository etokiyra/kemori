//! Vue single-file-component provider.
//!
//! Vue files combine HTML template, JavaScript/TypeScript script and CSS style
//! blocks. Highlighting and tag diagnostics are delegated to the HTML provider,
//! which already tokenizes `<script>` and `<style>` bodies with the JavaScript
//! and CSS providers. Symbols add the declarations from each script block to the
//! template's `id` anchors. Volar (`vue-language-server`) supplies semantic
//! features and Prettier formats the SFC.

use crate::language::completion::{Completion, CompletionKind};
use crate::language::detection::LanguageDescriptor;
use crate::language::diagnostics::Diagnostic;
use crate::language::format::FormatOutcome;
use crate::language::html::HtmlProvider;
use crate::language::id::LanguageId;
use crate::language::provider::{Capability, HighlightSpan, HighlightState, LanguageProvider};
use crate::language::symbols::{Location, Symbol, word_at};
use crate::language::web::WebProvider;

use std::path::Path;

const VUE_TAGS: &[&str] = &[
    "template",
    "script",
    "style",
    "component",
    "transition",
    "transition-group",
    "keep-alive",
    "teleport",
    "slot",
    "suspense",
];

const VUE_DIRECTIVES: &[&str] = &[
    "v-bind",
    "v-cloak",
    "v-else",
    "v-else-if",
    "v-for",
    "v-html",
    "v-if",
    "v-memo",
    "v-model",
    "v-on",
    "v-once",
    "v-pre",
    "v-show",
    "v-slot",
    "v-text",
];

const COMPOSITION_API: &[(&str, &str)] = &[
    ("computed", "Create a computed ref."),
    ("defineEmits", "Declare the events a component emits."),
    (
        "defineExpose",
        "Expose values from a `<script setup>` component.",
    ),
    (
        "defineOptions",
        "Declare component options in `<script setup>`.",
    ),
    ("defineProps", "Declare the props a component accepts."),
    ("defineSlots", "Declare the slots a component accepts."),
    ("nextTick", "Run after Vue flushes pending DOM updates."),
    ("onBeforeUnmount", "Register a before-unmount hook."),
    ("onMounted", "Register a mounted hook."),
    ("onUnmounted", "Register an unmounted hook."),
    ("provide", "Provide a value to descendant components."),
    ("reactive", "Create a reactive object."),
    ("ref", "Create a reactive reference."),
    ("inject", "Inject a value provided by an ancestor."),
    ("watch", "Observe a reactive source."),
    (
        "watchEffect",
        "Run a function while tracking its dependencies.",
    ),
];

pub struct VueProvider;

impl LanguageProvider for VueProvider {
    fn id(&self) -> LanguageId {
        LanguageId::Vue
    }

    fn display_name(&self) -> &'static str {
        "Vue"
    }

    fn descriptor(&self) -> LanguageDescriptor {
        LanguageDescriptor {
            id: LanguageId::Vue,
            extensions: &["vue"],
            project_markers: &[],
            file_names: &[],
            shebangs: &[],
            content_hints: &["<template", "<script", "<style"],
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
        for symbol in vue_script_symbols(text) {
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
            VUE_TAGS
                .iter()
                .map(|tag| Completion::new(*tag, CompletionKind::Keyword)),
        );
        completions.extend(
            VUE_DIRECTIVES
                .iter()
                .map(|directive| Completion::new(*directive, CompletionKind::Keyword)),
        );
        completions.extend(COMPOSITION_API.iter().map(|(name, doc)| {
            Completion::new(*name, CompletionKind::Function).with_metadata(
                "Vue composition API".to_string(),
                doc.to_string(),
                None,
            )
        }));
        completions
    }

    fn format(&self, path: &Path, text: &str) -> FormatOutcome {
        crate::language::format::prettier(path, text)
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
        HtmlProvider.highlight(line, state)
    }
}

/// Declarations from every `<script>`/`<script setup>` block, with their line
/// numbers shifted back into the component file.
fn vue_script_symbols(text: &str) -> Vec<Symbol> {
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
