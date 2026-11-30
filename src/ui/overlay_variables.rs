// The debugger's expandable variables overlay.

/// Render the scope/variable tree with its selected row highlighted.
pub fn render_variables(frame: &mut Frame, area: Rect, tree: &VariableTree) {
    let width = ((area.width as u32 * 3 / 5) as u16).clamp(40, area.width.max(1));
    let height = area.height.saturating_sub(2).clamp(8, 22).min(area.height);
    let inner = draw_panel(frame, area, panel_title("Variables"), width, height);
    if inner.height < 3 {
        return;
    }
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Min(1),
            Constraint::Length(1),
        ])
        .split(inner);
    render_divider(frame, chunks[0]);

    let on_panel = Style::default().bg(theme::panel_bg());
    if tree.visible().is_empty() {
        frame.render_widget(
            Paragraph::new(Text::from(vec![
                Line::from(Span::styled("  no variables yet", theme::muted())),
                Line::from(Span::styled(
                    "  stop at a breakpoint to inspect scopes",
                    theme::dim(),
                )),
            ]))
            .style(on_panel),
            chunks[1],
        );
    } else {
        let rows = chunks[1].height as usize;
        let start = if tree.selected >= rows {
            tree.selected + 1 - rows
        } else {
            0
        };
        let mut lines = Vec::with_capacity(rows);
        for (row, &index) in tree.visible().iter().enumerate().skip(start).take(rows) {
            let Some(entry) = tree.entry(index) else {
                continue;
            };
            let selected = row == tree.selected;
            let indent = "  ".repeat(entry.depth);
            let marker = if entry.reference != 0 {
                if entry.expanded {
                    "▾ "
                } else {
                    "▸ "
                }
            } else {
                "  "
            };
            let mut spans = vec![Span::raw(indent), Span::styled(marker, theme::star())];
            if entry.value.is_empty() && entry.kind.is_empty() {
                spans.push(Span::styled(
                    entry.name.clone(),
                    if selected {
                        theme::bright_bold()
                    } else {
                        theme::accent()
                    },
                ));
            } else {
                spans.push(Span::styled(
                    entry.name.clone(),
                    if selected {
                        theme::bright_bold()
                    } else {
                        theme::text()
                    },
                ));
                spans.push(Span::styled(" = ", theme::dim()));
                spans.push(Span::styled(entry.value.clone(), theme::bright()));
            }
            if !entry.kind.is_empty() {
                spans.push(Span::styled(format!(" ({})", entry.kind), theme::dim()));
            }
            if entry.expanded && !entry.loaded && entry.children.is_empty() {
                spans.push(Span::styled(" loading…", theme::dim()));
            }
            let mut line = Line::from(spans).style(on_panel);
            if selected {
                line = line.style(theme::selectable(theme::menu_selected_bg()));
            }
            lines.push(line);
        }
        frame.render_widget(Paragraph::new(Text::from(lines)).style(on_panel), chunks[1]);
    }

    render_footer(
        frame,
        chunks[2],
        "↑↓ move · → expand · ← collapse · c copy · r refresh · Esc close",
        false,
    );
}
