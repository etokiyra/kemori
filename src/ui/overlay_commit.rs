// Commit and blame text overlays; included from `overlay.rs`.

pub fn render_commit(
    frame: &mut Frame,
    area: Rect,
    commit: &crate::app::overlay::CommitView,
) {
    render_text_overlay(frame, area, &commit.title, &commit.lines, commit.scroll);
}

pub fn render_blame(
    frame: &mut Frame,
    area: Rect,
    blame: &crate::app::overlay::BlameView,
) {
    render_text_overlay(frame, area, &blame.title, &blame.lines, blame.scroll);
}

fn render_text_overlay(
    frame: &mut Frame,
    area: Rect,
    title: &str,
    lines: &[String],
    scroll: usize,
) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    let width = ((area.width as u32 * 4 / 5) as u16)
        .clamp(40, 140)
        .min(area.width.max(1));
    let height = area.height.saturating_sub(2).max(3).min(area.height);
    let rect = centered(area, width, height);

    frame.render_widget(Clear, rect);
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(theme::accent())
        .style(Style::default().bg(theme::panel_bg()))
        .title(Line::from(vec![
            Span::styled("✦ ", theme::star()),
            Span::styled(title.to_string(), theme::accent_bold()),
            Span::styled(" ✦", theme::star()),
        ]));
    let inner = block.inner(rect);
    frame.render_widget(block, rect);
    if inner.height == 0 {
        return;
    }

    let visible = (inner.height as usize).saturating_sub(1).max(1);
    let max_scroll = lines.len().saturating_sub(visible);
    let scroll = scroll.min(max_scroll);
    let rendered: Vec<Line> = lines
        .iter()
        .skip(scroll)
        .take(visible)
        .map(|line| Line::from(Span::styled(format!(" {line}"), theme::text_color())))
        .collect();
    let content_area = Rect {
        height: inner.height.saturating_sub(1),
        ..inner
    };
    frame.render_widget(
        Paragraph::new(Text::from(rendered)).style(Style::default().bg(theme::panel_bg())),
        content_area,
    );
    let footer = Line::from(vec![
        Span::styled(" ↑↓ scroll ", theme::muted()),
        Span::styled("·", theme::dim()),
        Span::styled(format!(" {} line(s) ", lines.len()), theme::muted()),
        Span::styled("·", theme::dim()),
        Span::styled(" Esc close ", theme::muted()),
    ]);
    let footer_area = Rect {
        y: inner.y + inner.height.saturating_sub(1),
        height: 1,
        ..inner
    };
    frame.render_widget(
        Paragraph::new(footer).style(Style::default().bg(theme::panel_bg())),
        footer_area,
    );
}
