//! The navigator column: the project tree with the document outline stacked
//! beneath it. Vertical stacking keeps the editor wide; the outline is a
//! section, not a second permanent column.

use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use crate::app::{App, Focus};
use crate::ui::{file_tree, outline, theme};

pub fn render(frame: &mut Frame, area: Rect, app: &mut App) {
    if area.width < 8 || area.height == 0 {
        return;
    }
    if let Some(filter) = &app.tree_filter {
        app.hits.tree_hit = None;
        file_tree::render_filter(frame, area, filter, app.focus == Focus::FileTree);
        return;
    }

    let show_outline = app.outline_visible && !app.editor.is_empty() && area.height >= 12;
    if !show_outline {
        app.hits.tree_hit = file_tree::render(
            frame,
            area,
            &app.workspace.tree,
            &app.workspace.git,
            app.focus == Focus::FileTree,
        );
        return;
    }

    let entries = app.active_outline();
    let maximum = area.height.saturating_sub(5).min(area.height / 3).max(3);
    let wanted = (entries.len() as u16 + 2).max(3);
    let outline_height = app.outline_height.min(wanted).clamp(3, maximum);
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(3),
            Constraint::Length(1),
            Constraint::Length(outline_height),
        ])
        .split(area);

    app.hits.tree_hit = file_tree::render(
        frame,
        chunks[0],
        &app.workspace.tree,
        &app.workspace.git,
        app.focus == Focus::FileTree,
    );
    render_divider(frame, chunks[1]);
    outline::render(frame, chunks[2], &entries);
}

/// A horizontal section rule that meets the navigator's right-hand hairline.
fn render_divider(frame: &mut Frame, area: Rect) {
    if area.width < 2 {
        return;
    }
    let line = Line::from(vec![
        Span::styled("─".repeat(area.width as usize - 1), theme::dim()),
        Span::styled("┤", theme::border(false)),
    ]);
    frame.render_widget(Paragraph::new(line), area);
}
