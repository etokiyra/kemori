// Diff overlay rendering; included from `overlay.rs`.

/// Render a diff as a review page: clean file header, coloured rows, hunk
/// position and a scrollbar. Raw `---`/`+++` plumbing is not shown.
pub fn render_diff(frame: &mut Frame, area: Rect, diff: &DiffState) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    let surface = surface::page(frame, area, &diff.title);
    let inner = surface.inner;
    if inner.height < 3 {
        return;
    }
    let on_panel = Style::default().bg(theme::panel_bg());
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(1), Constraint::Length(1)])
        .split(inner);

    let rows: Vec<&crate::app::overlay::DiffLine> = diff
        .lines
        .iter()
        .filter(|line| line.kind != DiffLineKind::Header)
        .collect();
    if rows.is_empty() {
        frame.render_widget(
            Paragraph::new(Span::styled(" no changes to show", theme::muted())).style(on_panel),
            chunks[0],
        );
    } else {
        let visible = chunks[0].height as usize;
        let max_scroll = rows.len().saturating_sub(visible);
        let scroll = diff.scroll.min(max_scroll);
        let width = scroll::content_width(chunks[0], rows.len(), visible);
        let lines: Vec<Line> = rows
            .iter()
            .skip(scroll)
            .take(visible)
            .map(|line| {
                let (prefix, style) = match line.kind {
                    DiffLineKind::Add => ("+", theme::success()),
                    DiffLineKind::Remove => ("-", theme::error()),
                    DiffLineKind::Hunk => (" ", theme::accent_bold()),
                    DiffLineKind::Context => (" ", theme::text()),
                    DiffLineKind::Header => (" ", theme::dim()),
                };
                let text = match line.kind {
                    DiffLineKind::Add | DiffLineKind::Remove | DiffLineKind::Context => {
                        line.text.get(1..).unwrap_or(&line.text)
                    }
                    _ => line.text.as_str(),
                };
                Line::from(vec![
                    Span::styled(format!(" {prefix} "), style),
                    Span::styled(text.to_string(), style),
                ])
                .style(on_panel)
            })
            .collect();
        frame.render_widget(
            Paragraph::new(Text::from(lines)).style(on_panel),
            Rect { width, ..chunks[0] },
        );
        scroll::vertical(frame, chunks[0], scroll, rows.len(), visible);
    }

    let hunks = if diff.hunk_starts.is_empty() {
        "no hunks".to_string()
    } else {
        format!("{}/{} hunks", diff.current_hunk + 1, diff.hunk_starts.len())
    };
    let mut hints = vec![("↑↓", "scroll"), ("n/p", "hunk")];
    if diff.path.is_some() {
        hints.push(("s", "stage"));
        hints.push(("a", "apply"));
        hints.push(("r", "revert"));
    }
    hints.push(("Esc", "close"));
    surface::footer(frame, chunks[1], &hints);
    let footer_width = chunks[1].width as usize;
    let label = format!(" {hunks} ");
    if label.chars().count() + 1 < footer_width {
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
