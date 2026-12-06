pub fn render_launch_config(frame: &mut Frame, area: Rect, state: &LaunchConfigState) {
    let surface = surface::popover(frame, area, area.width.min(76), 10, "Launch configuration");
    let inner = surface.inner;
    if inner.height < 5 {
        return;
    }
    let form = centered(inner, inner.width, inner.height);
    let on_panel = Style::default().bg(theme::panel_bg());
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(1),
            Constraint::Length(1),
            Constraint::Length(1),
        ])
        .split(form);

    let label_width = LaunchConfigState::FIELDS
        .iter()
        .map(|field| field.chars().count())
        .max()
        .unwrap_or(0);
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
        let label_style = if selected {
            theme::accent_bold()
        } else {
            theme::muted()
        };
        let value_style = if selected {
            theme::selectable(theme::menu_selected_bg())
        } else {
            theme::text()
        };
        let mut spans = vec![
            Span::styled(" ", theme::dim()),
            Span::styled(format!("{field:<label_width$}"), label_style),
            Span::styled("  ", theme::dim()),
        ];
        let used: usize = spans.iter().map(|span| span.content.chars().count()).sum();
        let budget = (chunks[0].width as usize).saturating_sub(used + 1);
        spans.push(Span::styled(truncate(text, budget), value_style));
        let mut line = Line::from(spans).style(on_panel);
        if selected {
            line = line.style(theme::selectable(theme::menu_selected_bg()));
        }
        lines.push(line);
    }
    frame.render_widget(Paragraph::new(Text::from(lines)).style(on_panel), chunks[0]);

    let description = match state.selected {
        0 => "The executable or script to launch.",
        1 => "Arguments passed to the program, separated by spaces.",
        2 => "Working directory; empty uses the workspace root.",
        _ => "Environment overrides, one KEY=VALUE pair per comma.",
    };
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(" ", theme::dim()),
            Span::styled(description, theme::muted()),
        ]))
        .style(on_panel),
        chunks[1],
    );
    surface::footer(
        frame,
        chunks[2],
        &[
            ("↑↓", "field"),
            ("Enter", "apply"),
            ("Ctrl+U", "clear"),
            ("Esc", "cancel"),
        ],
    );
}
