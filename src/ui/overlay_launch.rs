pub fn render_launch_config(frame: &mut Frame, area: Rect, state: &LaunchConfigState) {
    let width = ((area.width as u32 * 3 / 4) as u16)
        .clamp(48, 82)
        .min(area.width.max(1));
    let height = 9u16.min(area.height.max(1));
    let rect = centered(area, width, height);
    let on_panel = Style::default().bg(theme::panel_bg());
    frame.render_widget(Clear, rect);
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(theme::accent())
        .style(on_panel)
        .title(Line::from(vec![
            Span::styled("✦ ", theme::star()),
            Span::styled("Launch configuration", theme::accent_bold()),
            Span::styled(" ✦", theme::star()),
        ]));
    let inner = block.inner(rect);
    frame.render_widget(block, rect);
    if inner.height < 4 {
        return;
    }

    let mut lines = Vec::new();
    for (index, field) in LaunchConfigState::FIELDS.iter().enumerate() {
        let selected = index == state.selected;
        let value = if selected {
            state.value()
        } else {
            match index {
                0 => &state.config.program,
                1 => &state.config.arguments,
                2 => &state.config.cwd,
                _ => &state.config.environment,
            }
        };
        let placeholder = match index {
            0 => "inferred program",
            1 => "arguments",
            2 => "workspace root",
            _ => "KEY=VALUE, …",
        };
        let text = if value.is_empty() { placeholder } else { value };
        let style = if selected {
            theme::selectable(theme::menu_selected_bg())
        } else {
            theme::text()
        };
        lines.push(Line::from(vec![
            Span::styled(format!(" {field:<17}"), theme::muted()),
            Span::styled(truncate(text, inner.width.saturating_sub(20) as usize), style),
        ]));
    }
    lines.push(Line::from(Span::styled(
        " ↑↓ field · Enter apply · Esc cancel · Ctrl+U clear ",
        theme::dim(),
    )));
    frame.render_widget(Paragraph::new(Text::from(lines)), inner);
}
