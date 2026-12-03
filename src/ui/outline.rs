//! The persistent document outline below the file tree.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use crate::app::OutlineEntry;
use crate::ui::{art, theme};

/// Render the active document's symbols, keeping the enclosing one visible.
pub fn render(frame: &mut Frame, area: Rect, entries: &[OutlineEntry]) {
    if area.width < 8 || area.height == 0 {
        return;
    }
    let content_width = area.width - 1;
    let content = Rect {
        width: content_width,
        ..area
    };
    let separator = Rect {
        x: area.x + content_width,
        y: area.y,
        width: 1,
        height: area.height,
    };
    let rules: Vec<Line> = (0..area.height)
        .map(|_| Line::from(Span::styled("│", theme::border(false))))
        .collect();
    frame.render_widget(Paragraph::new(rules), separator);
    frame.render_widget(
        Paragraph::new(header(entries.len(), area.width)),
        Rect {
            height: 1,
            ..content
        },
    );
    if area.height < 2 {
        return;
    }
    let list = Rect {
        y: content.y + 1,
        height: content.height - 1,
        ..content
    };
    if entries.is_empty() {
        frame.render_widget(Paragraph::new(art::familiar_line("no symbols")), list);
        return;
    }

    let height = list.height as usize;
    let current = entries.iter().position(|entry| entry.current).unwrap_or(0);
    let start = if current >= height {
        current + 1 - height
    } else {
        0
    };
    let lines: Vec<Line> = entries
        .iter()
        .enumerate()
        .skip(start)
        .take(height)
        .map(|(index, entry)| entry_line(index == current, entry, list.width))
        .collect();
    frame.render_widget(Paragraph::new(lines), list);
}

fn header(count: usize, width: u16) -> Line<'static> {
    let title = format!("outline {count}");
    let used = 2 + "✦ ".chars().count() + title.chars().count();
    let rule = "─".repeat((width as usize).saturating_sub(1 + used).max(1));
    Line::from(vec![
        Span::styled(" ", theme::text()),
        Span::styled("✦", theme::star()),
        Span::styled(format!(" {title} "), theme::muted()),
        Span::styled(rule, theme::dim()),
    ])
}

fn entry_line(current: bool, entry: &OutlineEntry, width: u16) -> Line<'static> {
    let marker = if current { "▸ " } else { "  " };
    let marker_style = if current {
        theme::accent()
    } else {
        theme::dim()
    };
    let name_style = if current {
        theme::bright_bold()
    } else {
        theme::text()
    };
    let kind = entry.kind.label();
    let prefix_width = 2 + kind.chars().count() + 1;
    let name_budget = (width as usize).saturating_sub(prefix_width + 1);
    let name = truncate(&entry.name, name_budget);
    let mut line = Line::from(vec![
        Span::styled(marker, marker_style),
        Span::styled(format!("{kind} "), theme::dim()),
        Span::styled(name, name_style),
    ]);
    if current {
        line = line.style(theme::selectable(theme::sidebar_selected_bg()));
    }
    line
}

fn truncate(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    if max <= 1 {
        return "…".chars().take(max).collect();
    }
    let mut out: String = text.chars().take(max - 1).collect();
    out.push('…');
    out
}
