//! The top bar: identity, project, branch, diagnostics and background work.
//!
//! `  ✦ kemori  ·  kemori  ·  ⎇ main  ·  ✖ 2  ⚠ 5          ⟳ rust-analyzer`

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use crate::app::{App, LspStatus};
use crate::ui::{art, theme};

pub fn render(frame: &mut Frame, area: Rect, app: &App) {
    if area.width == 0 || area.height == 0 {
        return;
    }

    let project = app
        .workspace
        .root()
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("project");
    let mut spans = vec![
        Span::styled(" ✦ ", theme::star()),
        Span::styled("kemori", theme::accent_bold()),
        Span::styled("  ·  ", theme::dim()),
        Span::styled(project.to_string(), theme::soft()),
    ];

    if app.workspace.roots().len() > 1 {
        spans.push(Span::styled(
            format!(" +{}", app.workspace.roots().len() - 1),
            theme::dim(),
        ));
    }

    if app.workspace.git.available
        && let Some(branch) = app.workspace.git.branch_label()
    {
        spans.push(Span::styled("  ·  ", theme::dim()));
        spans.push(Span::styled(format!("⎇ {branch}"), theme::accent()));
        let changed = app.workspace.git.files.len();
        if changed > 0 {
            spans.push(Span::styled(format!(" {changed}±"), theme::warn()));
        }
    }

    if let Some(document) = app.editor.active_document() {
        let (errors, warnings) = document.diagnostic_counts();
        if errors > 0 {
            spans.push(Span::styled("  ·  ", theme::dim()));
            spans.push(Span::styled(format!("✖ {errors}"), theme::error()));
        }
        if warnings > 0 {
            spans.push(Span::styled("  ·  ", theme::dim()));
            spans.push(Span::styled(format!("⚠ {warnings}"), theme::warn()));
        }
    }

    let left_width: usize = spans.iter().map(|span| span.content.chars().count()).sum();
    frame.render_widget(Paragraph::new(Line::from(spans)), area);

    let right = if let Some(label) = app.busy() {
        Some((
            format!("{} {label} ", art::spinner(app.anim_phase)),
            theme::accent(),
        ))
    } else if app.lsp_status() == LspStatus::Ready {
        Some(("lsp ready ".to_string(), theme::success()))
    } else if app.lsp_status() == LspStatus::Starting {
        Some(("lsp… ".to_string(), theme::muted()))
    } else {
        None
    };

    if let Some((text, style)) = right {
        let width = text.chars().count();
        if (area.width as usize) > left_width + width + 3 {
            frame.render_widget(
                Paragraph::new(Span::styled(text, style)),
                Rect {
                    x: area.x + area.width - width as u16 - 1,
                    y: area.y,
                    width: width as u16 + 1,
                    height: 1,
                },
            );
        }
    }
}
