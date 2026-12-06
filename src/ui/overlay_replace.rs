pub fn render_replace_preview(frame: &mut Frame, area: Rect, preview: &ReplacePreview) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    let surface = surface::page(frame, area, &preview.title);
    let inner = surface.inner;
    if inner.height < 3 {
        return;
    }
    let on_panel = Style::default().bg(theme::panel_bg());
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(1), Constraint::Length(1)])
        .split(inner);

    let visible = (chunks[0].height as usize).saturating_sub(1).max(1) / 2;
    let max_scroll = preview.rows.len().saturating_sub(visible);
    let scroll = preview.scroll.min(max_scroll);
    let width = scroll::content_width(chunks[0], preview.rows.len(), visible);
    let mut lines: Vec<Line> = Vec::new();
    for row in preview.rows.iter().skip(scroll).take(visible) {
        lines.push(Line::from(vec![
            Span::styled(format!(" {:>5}  - ", row.line), theme::error()),
            Span::styled(row.before.clone(), theme::error()),
        ]));
        lines.push(Line::from(vec![
            Span::styled("        + ", theme::success()),
            Span::styled(row.after.clone(), theme::success()),
        ]));
    }
    frame.render_widget(
        Paragraph::new(Text::from(lines)).style(on_panel),
        Rect { width, ..chunks[0] },
    );
    scroll::vertical(frame, chunks[0], scroll, preview.rows.len(), visible);

    let matches = if preview.matches == 1 {
        "1 match".to_string()
    } else {
        format!("{} matches", preview.matches)
    };
    let rows = if preview.rows.len() == 1 {
        "1 line".to_string()
    } else {
        format!("{} lines", preview.rows.len())
    };
    surface::footer(
        frame,
        chunks[1],
        &[
            ("↑↓", "scroll"),
            ("Enter", "replace all"),
            ("Esc", "cancel"),
        ],
    );
    let label = format!(" {matches} in {rows} ");
    if label.chars().count() + 1 < chunks[1].width as usize {
        frame.render_widget(
            Paragraph::new(Span::styled(
                label.clone(),
                theme::muted().bg(theme::panel_bg()),
            )),
            Rect {
                x: chunks[1].x + chunks[1].width - label.chars().count() as u16 - 1,
                y: chunks[1].y,
                width: label.chars().count() as u16 + 1,
                height: 1,
            },
        );
    }
}
