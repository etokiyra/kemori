// Help overlay rendering; included from `overlay.rs`.

/// Render the keyboard-shortcuts page with a live filter and a scrollbar.
pub fn render_help(
    frame: &mut Frame,
    area: Rect,
    help: &Help,
    commands: &CommandRegistry,
    phase: usize,
) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    let surface = surface::page(frame, area, "Keyboard shortcuts");
    let inner = surface.inner;
    if inner.height < 4 {
        return;
    }
    let on_panel = Style::default().bg(theme::panel_bg());
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Min(1),
            Constraint::Length(1),
        ])
        .split(inner);

    let mut query = vec![Span::styled(" ❯ ", theme::star())];
    if help.query.is_empty() {
        query.push(Span::styled("filter shortcuts…", theme::muted()));
    } else {
        query.push(Span::styled(help.query.clone(), theme::bright()));
    }
    frame.render_widget(Paragraph::new(Line::from(query)).style(on_panel), chunks[0]);
    let cursor_x = chunks[0].x + 3 + help.query.chars().count() as u16;
    if cursor_x < chunks[0].x + chunks[0].width {
        frame.set_cursor_position((cursor_x, chunks[0].y));
    }
    render_divider(frame, chunks[1]);

    let content = help_lines(commands, phase, &help.query);
    let total = content.len();
    let visible = chunks[2].height as usize;
    let max_scroll = total.saturating_sub(visible);
    let scroll = help.scroll.min(max_scroll);
    let width = scroll::content_width(chunks[2], total, visible);
    let slice: Vec<Line> = content.into_iter().skip(scroll).take(visible).collect();
    frame.render_widget(
        Paragraph::new(Text::from(slice)).style(on_panel),
        Rect { width, ..chunks[2] },
    );
    scroll::vertical(frame, chunks[2], scroll, total, visible);
    surface::footer(
        frame,
        chunks[3],
        &[("↑↓", "scroll"), ("type", "filter"), ("Esc", "close")],
    );
}

/// Build the cheatsheet from the command registry (so it never goes stale) plus
/// a few editor-movement keys that are not commands.
fn help_lines(commands: &CommandRegistry, phase: usize, query: &str) -> Vec<Line<'static>> {
    let mut order: Vec<&'static str> = Vec::new();
    let mut groups: HashMap<&'static str, Vec<(&'static str, &'static str)>> = HashMap::new();
    let query = query.to_lowercase();
    for command in commands.all() {
        let Some(shortcut) = command.shortcut else {
            continue;
        };
        if !query.is_empty()
            && !command.title.to_lowercase().contains(&query)
            && !shortcut.to_lowercase().contains(&query)
            && !command.category.to_lowercase().contains(&query)
        {
            continue;
        }
        if !groups.contains_key(command.category) {
            order.push(command.category);
        }
        groups
            .entry(command.category)
            .or_default()
            .push((shortcut, command.title));
    }

    let editor: Vec<(&'static str, &'static str)> = crate::commands::EDITOR_KEYS
        .iter()
        .copied()
        .filter(|(shortcut, title)| {
            query.is_empty()
                || title.to_lowercase().contains(&query)
                || shortcut.to_lowercase().contains(&query)
                || "editor".contains(&query)
        })
        .collect();

    // Align every shortcut column to the widest entry.
    let key_width = groups
        .values()
        .flatten()
        .map(|(key, _)| key.chars().count())
        .chain(editor.iter().map(|(key, _)| key.chars().count()))
        .max()
        .unwrap_or(0);

    let mut lines: Vec<Line<'static>> = Vec::new();
    for category in order {
        let rows = &groups[category];
        if rows.is_empty() {
            continue;
        }
        if !lines.is_empty() {
            lines.push(Line::from(""));
        }
        lines.push(Line::from(Span::styled(
            format!(" {category}"),
            theme::accent_bold(),
        )));
        for (shortcut, title) in rows {
            lines.push(help_row(shortcut, title, key_width));
        }
    }
    if !editor.is_empty() {
        if !lines.is_empty() {
            lines.push(Line::from(""));
        }
        lines.push(Line::from(Span::styled("Editor", theme::accent_bold())));
        for (shortcut, title) in editor {
            lines.push(help_row(shortcut, title, key_width));
        }
    }
    if lines.is_empty() {
        lines.push(Line::from(Span::styled(
            "  no shortcuts match that filter",
            theme::muted(),
        )));
    }

    // A little familiar to keep it warm, blinking on the blink frame.
    let face = if phase % 12 == 7 {
        "( -ω- )"
    } else {
        "( ･ω･ )"
    };
    lines.push(Line::from(""));
    lines.push(Line::from(vec![
        Span::styled(format!("  {face}  "), theme::soft()),
        Span::styled("Esc to close", theme::muted()),
    ]));
    lines
}

fn help_row(shortcut: &str, title: &str, key_width: usize) -> Line<'static> {
    Line::from(vec![
        Span::styled("  ", theme::dim()),
        Span::styled(format!("{shortcut:<key_width$}"), theme::accent()),
        Span::styled("  ", theme::dim()),
        Span::styled(title.to_string(), theme::text()),
    ])
}
