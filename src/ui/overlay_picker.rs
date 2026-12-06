// Command palette and quick open; included from `overlay.rs`.

/// Render a filterable list (command palette / quick open).
pub fn render_picker(frame: &mut Frame, area: Rect, picker: &Picker) {
    let width = ((area.width as u32 * 4 / 5) as u16).clamp(36, 80);
    let rows = if picker.filtered.is_empty() {
        10
    } else {
        picker.filtered.len().min(12) as u16 + 4
    };
    let height = rows.max(6).min(area.height);
    let surface = surface::popover(frame, area, width, height, &picker.title);
    let inner = surface.inner;
    if inner.height < 3 {
        return;
    }
    let on_panel = Style::default().bg(theme::panel_bg());

    let show_footer = inner.height >= 7;
    let constraints = if show_footer {
        vec![
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Min(1),
            Constraint::Length(1),
        ]
    } else {
        vec![
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Min(1),
        ]
    };
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints(constraints)
        .split(inner);

    let input = if picker.query.is_empty() {
        Span::styled(picker.placeholder.clone(), theme::muted())
    } else {
        Span::styled(picker.query.clone(), theme::bright())
    };
    let mut query_spans = vec![Span::styled(" ❯ ", theme::star()), input];
    if !picker.filtered.is_empty() {
        let counter = format!("{}/{}", picker.selected + 1, picker.filtered.len());
        let used: usize = query_spans
            .iter()
            .map(|span| span.content.chars().count())
            .sum();
        let pad = (chunks[0].width as usize).saturating_sub(used + counter.chars().count() + 1);
        query_spans.push(Span::raw(" ".repeat(pad)));
        query_spans.push(Span::styled(counter, theme::dim()));
    }
    frame.render_widget(
        Paragraph::new(Line::from(query_spans)).style(on_panel),
        chunks[0],
    );
    let cursor_x = chunks[0].x + 3 + picker.query.chars().count() as u16;
    if cursor_x < chunks[0].x + chunks[0].width {
        frame.set_cursor_position((cursor_x, chunks[0].y));
    }
    frame.render_widget(
        Paragraph::new(Span::styled("─".repeat(inner.width as usize), theme::dim()))
            .style(on_panel),
        chunks[1],
    );

    let list_area = chunks[2];
    if picker.filtered.is_empty() {
        let empty = picker_empty(picker, list_area.height as usize);
        frame.render_widget(Paragraph::new(Text::from(empty)).style(on_panel), list_area);
        if show_footer {
            surface::footer(frame, chunks[3], &picker_hints(picker));
        }
        return;
    }

    let visible = list_area.height as usize;
    let start = if picker.selected >= visible {
        picker.selected + 1 - visible
    } else {
        0
    };
    let list_width = scroll::content_width(list_area, picker.filtered.len(), visible) as usize;
    let shortcut_width = (0..picker.filtered.len())
        .filter_map(|index| picker.item(index))
        .map(|item| item.shortcut.chars().count())
        .max()
        .unwrap_or(0);
    let show_shortcut = list_width >= shortcut_width + 28;
    let mut lines: Vec<Line> = Vec::new();

    for index in start..(start + visible).min(picker.filtered.len()) {
        let Some(item) = picker.item(index) else {
            continue;
        };
        let selected = index == picker.selected;
        let label_style = if !item.enabled {
            theme::muted()
        } else if selected {
            theme::bright_bold()
        } else {
            theme::text()
        };
        let marker = if selected {
            Span::styled(" ❯ ", theme::star())
        } else {
            Span::raw("   ")
        };
        let description = if item.enabled {
            item.detail.as_str()
        } else {
            item.hint.as_deref().unwrap_or("")
        };

        let reserved_shortcut = if show_shortcut && !item.shortcut.is_empty() {
            shortcut_width + 2
        } else {
            0
        };
        let label_width = item.label.chars().count();
        let budget = list_width
            .saturating_sub(3 + label_width + 2 + reserved_shortcut)
            .max(1);
        let description = if description.is_empty() {
            String::new()
        } else {
            truncate(description, budget)
        };

        let mut spans = vec![marker, Span::styled(item.label.clone(), label_style)];
        if !description.is_empty() {
            spans.push(Span::styled("  ", theme::dim()));
            let style = if item.enabled {
                theme::dim()
            } else {
                theme::muted()
            };
            spans.push(Span::styled(description, style));
        }
        if show_shortcut && !item.shortcut.is_empty() {
            let used: usize = spans.iter().map(|span| span.content.chars().count()).sum();
            let pad = list_width.saturating_sub(used + item.shortcut.chars().count() + 1);
            spans.push(Span::raw(" ".repeat(pad.max(1))));
            spans.push(Span::styled(item.shortcut.clone(), theme::accent()));
        }

        let mut line = Line::from(spans).style(on_panel);
        if selected {
            line = line.style(theme::selectable(theme::menu_selected_bg()));
        }
        lines.push(line);
    }

    frame.render_widget(
        Paragraph::new(Text::from(lines)).style(on_panel),
        Rect {
            width: list_width as u16,
            ..list_area
        },
    );
    scroll::vertical(frame, list_area, start, picker.filtered.len(), visible);
    if show_footer {
        surface::footer(frame, chunks[3], &picker_hints(picker));
    }
}

/// Footer hints for a picker, including any surface-specific actions.
fn picker_hints(picker: &Picker) -> Vec<(&'static str, &'static str)> {
    let mut hints = vec![("↑↓", "move"), ("Enter", "select")];
    if picker.title == "Changed Files" {
        hints.push(("Space", "stage"));
        hints.push(("d", "diff"));
    }
    hints.push(("Esc", "close"));
    hints
}
