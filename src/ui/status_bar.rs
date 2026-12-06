//! The Kemori statusline.
//!
//! One row, two halves: context on the left and position on the right. The
//! top bar owns project and branch state, so the statusline stays about the
//! document under the cursor.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use crate::app::App;
use crate::app::mouse::StatusAction;
use crate::language::LanguageId;
use crate::language::diagnostics::{Severity, TextPos};
use crate::ui::{art, theme};

pub fn render(frame: &mut Frame, area: Rect, app: &mut App) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    let on_panel = Style::default().bg(theme::panel_bg());
    let mut spans: Vec<Span> = Vec::new();
    let mut hits: Vec<(Rect, StatusAction)> = Vec::new();
    let document = app.editor.active_document();

    if let Some(doc) = document {
        let language = doc.buffer.language;
        let pill_style = if language == LanguageId::Unknown {
            theme::pill(theme::muted_color(), theme::panel_bg())
        } else {
            theme::pill(theme::accent_soft(), theme::panel_bg())
        };
        let label = format!(" {} ", language.name());
        hits.push((
            Rect {
                x: area.x,
                y: area.y,
                width: label.chars().count() as u16,
                height: 1,
            },
            StatusAction::Language,
        ));
        spans.push(Span::styled(label, pill_style));

        if doc.is_dirty() {
            spans.push(Span::styled(
                " ●",
                Style::default()
                    .fg(theme::star_color())
                    .bg(theme::panel_bg()),
            ));
        }

        if doc.is_large_file() {
            spans.push(Span::styled(
                "  large file",
                Style::default()
                    .fg(theme::warn_color())
                    .bg(theme::panel_bg()),
            ));
        }

        if doc.is_read_only() {
            spans.push(Span::styled(
                "  read-only",
                Style::default()
                    .fg(theme::warn_color())
                    .bg(theme::panel_bg()),
            ));
        }

        if let Some(progress) = app.lsp_progress.values().next() {
            let label = match (progress.percentage, progress.message.is_empty()) {
                (Some(percent), _) => format!("  lsp {} {}%", progress.title, percent),
                (None, false) => format!("  lsp {} {}", progress.title, progress.message),
                (None, true) => format!("  lsp {}", progress.title),
            };
            spans.push(Span::styled(
                label,
                Style::default()
                    .fg(theme::info_color())
                    .bg(theme::panel_bg()),
            ));
        }

        if let Some(selected) = doc.selected_text() {
            let lines = selected.matches('\n').count() + 1;
            let label = if lines > 1 {
                format!("  {lines} lines")
            } else {
                format!("  {} sel", selected.chars().count())
            };
            spans.push(Span::styled(
                label,
                Style::default()
                    .fg(theme::accent_color())
                    .bg(theme::panel_bg()),
            ));
        }

        if doc.has_multiple_cursors() {
            spans.push(Span::styled(
                format!("  {} {} cursors", art::POINTER, doc.cursors.len() + 1),
                Style::default()
                    .fg(theme::multi_cursor())
                    .bg(theme::panel_bg()),
            ));
        }
    } else {
        spans.push(Span::styled(
            " ✦ kemori ready ",
            theme::pill(theme::muted_color(), theme::panel_bg()),
        ));
    }

    let right = document.map(|doc| {
        let position = doc.clamped_cursor();
        let total = doc.buffer.len_lines().max(1);
        let percent = ((position.row + 1) * 100 / total).min(100);
        let ending = if area.width >= 80 {
            format!("{}   ", doc.buffer.line_ending.label())
        } else {
            String::new()
        };
        let indent = if area.width >= 110 {
            match app.settings.indent_width {
                None => "Indent:Auto   ".to_string(),
                Some(width) => format!(
                    "{}{}   ",
                    if app.settings.use_spaces {
                        "Spaces:"
                    } else {
                        "Tabs:"
                    },
                    width
                ),
            }
        } else {
            String::new()
        };
        format!(
            "{ending}{indent}Ln {}, Col {}   {}% ",
            position.row + 1,
            position.col + 1,
            percent
        )
    });
    let right_width = right.as_ref().map_or(0, |text| text.chars().count());
    if right_width > 0 {
        hits.push((
            Rect {
                x: area.x + area.width.saturating_sub(right_width as u16),
                y: area.y,
                width: right_width as u16,
                height: 1,
            },
            StatusAction::Position,
        ));
    }

    // A transient status message wins; otherwise surface the diagnostic under
    // the cursor so problems explain themselves as you move through the file.
    let message = match app.status_message() {
        Some(message) => Some((
            message.to_string(),
            if app.status.error {
                theme::error_color()
            } else {
                theme::accent_color()
            },
        )),
        None => document
            .and_then(|doc| {
                let cursor = doc.clamped_cursor();
                doc.diagnostics()
                    .iter()
                    .find(|diagnostic| diagnostic.covers(TextPos::new(cursor.row, cursor.col)))
            })
            .map(|diagnostic| {
                (
                    format!("{} {}", diagnostic.severity.gutter(), diagnostic.message),
                    severity_color(diagnostic.severity),
                )
            }),
    };

    if let Some((text, color)) = message {
        let base_width: usize = spans.iter().map(|span| span.content.chars().count()).sum();
        let budget = (area.width as usize).saturating_sub(base_width + right_width + 6);
        if budget > 1 {
            let text = truncate(&text, budget);
            hits.push((
                Rect {
                    x: area.x + base_width as u16 + 5,
                    y: area.y,
                    width: text.chars().count() as u16,
                    height: 1,
                },
                StatusAction::Problems,
            ));
            spans.push(Span::styled(
                "  ·  ",
                Style::default().fg(theme::faint()).bg(theme::panel_bg()),
            ));
            spans.push(Span::styled(
                text,
                Style::default().fg(color).bg(theme::panel_bg()),
            ));
        }
    }

    let left_width: usize = spans.iter().map(|span| span.content.chars().count()).sum();
    let pad = (area.width as usize).saturating_sub(left_width + right_width);
    spans.push(Span::styled(" ".repeat(pad), on_panel));
    if let Some(right) = right {
        spans.push(Span::styled(
            right,
            Style::default()
                .fg(theme::accent_soft())
                .bg(theme::panel_bg()),
        ));
    }

    frame.render_widget(Paragraph::new(Line::from(spans)), area);
    app.hits.status_hits = hits;
}

fn truncate(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let mut out: String = text.chars().take(max.saturating_sub(1)).collect();
    out.push('…');
    out
}

fn severity_color(severity: Severity) -> Color {
    match severity {
        Severity::Error => theme::error_color(),
        Severity::Warning => theme::warn_color(),
        Severity::Info => theme::info_color(),
        Severity::Hint => theme::hint_color(),
    }
}
