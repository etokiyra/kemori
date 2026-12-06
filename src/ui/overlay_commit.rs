// Commit and blame text overlays; included from `overlay.rs`.

pub fn render_commit(frame: &mut Frame, area: Rect, commit: &crate::app::overlay::CommitView) {
    render_text_page(frame, area, &commit.title, &commit.lines, commit.scroll);
}

pub fn render_blame(frame: &mut Frame, area: Rect, blame: &crate::app::overlay::BlameView) {
    render_text_page(frame, area, &blame.title, &blame.lines, blame.scroll);
}

fn render_text_page(frame: &mut Frame, area: Rect, title: &str, lines: &[String], scroll: usize) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    let surface = surface::page(frame, area, title);
    let inner = surface.inner;
    if inner.height < 3 {
        return;
    }
    let on_panel = Style::default().bg(theme::panel_bg());
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(1), Constraint::Length(1)])
        .split(inner);

    let visible = chunks[0].height as usize;
    let max_scroll = lines.len().saturating_sub(visible);
    let scroll = scroll.min(max_scroll);
    let width = scroll::content_width(chunks[0], lines.len(), visible);
    let rendered: Vec<Line> = lines
        .iter()
        .skip(scroll)
        .take(visible)
        .map(|line| Line::from(Span::styled(format!(" {line}"), theme::text())).style(on_panel))
        .collect();
    frame.render_widget(
        Paragraph::new(Text::from(rendered)).style(on_panel),
        Rect { width, ..chunks[0] },
    );
    scroll::vertical(frame, chunks[0], scroll, lines.len(), visible);

    surface::footer(frame, chunks[1], &[("↑↓", "scroll"), ("Esc", "close")]);
    let label = if lines.len() == 1 {
        " 1 line ".to_string()
    } else {
        format!(" {} lines ", lines.len())
    };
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
