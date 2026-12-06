// Completion and hover popups; included from `overlay.rs`.

pub fn render_completion(
    frame: &mut Frame,
    area: Rect,
    state: &CompletionState,
    anchor: Option<(u16, u16)>,
) {
    if state.items.is_empty() || area.width == 0 || area.height == 0 {
        return;
    }
    const MAX_ROWS: usize = 8;

    let label_width = state
        .items
        .iter()
        .map(|item| item.label.chars().count())
        .max()
        .unwrap_or(0);
    let selected_doc = state.selected_item().and_then(|item| {
        let text = if item.documentation.is_empty() {
            &item.detail
        } else {
            &item.documentation
        };
        text.lines().next().filter(|line| !line.trim().is_empty())
    });
    let doc_width = selected_doc.map(|line| line.chars().count()).unwrap_or(0);
    let width = ((label_width + doc_width + 7).clamp(14, 72) as u16).min(area.width);
    let rows = state.items.len().min(MAX_ROWS);
    let height = (rows as u16 + 2).min(area.height);

    let surface = surface::anchored(frame, area, anchor, width, height, "completions");
    let inner = surface.inner;
    if inner.height == 0 {
        return;
    }

    let visible = inner.height as usize;
    let start = if state.selected >= visible {
        state.selected + 1 - visible
    } else {
        0
    };
    let mut lines: Vec<Line> = Vec::new();
    for index in start..(start + visible).min(state.items.len()) {
        let item = &state.items[index];
        let selected = index == state.selected;
        let label_style = if selected {
            theme::bright_bold()
        } else {
            theme::text()
        };
        let kind_style = if selected {
            theme::accent()
        } else {
            theme::dim()
        };
        let marker = if selected {
            Span::styled(" ❯ ", theme::star())
        } else {
            Span::raw("   ")
        };
        let mut spans = vec![
            marker,
            Span::styled(format!("{} ", item.kind.glyph()), kind_style),
            Span::styled(item.label.clone(), label_style),
        ];
        if selected
            && let Some(doc) = selected_doc
        {
            let used = 3 + 2 + item.label.chars().count() + 2;
            let budget = (inner.width as usize).saturating_sub(used);
            spans.push(Span::styled(
                format!("  {}", truncate(doc, budget)),
                theme::dim(),
            ));
        }
        let mut line = Line::from(spans).style(Style::default().bg(theme::panel_bg()));
        if selected {
            line = line.style(theme::selectable(theme::menu_selected_bg()));
        }
        lines.push(line);
    }
    frame.render_widget(
        Paragraph::new(Text::from(lines)).style(Style::default().bg(theme::panel_bg())),
        inner,
    );
}

/// Render the hover popup, anchored just below the cursor.
pub fn render_hover(frame: &mut Frame, area: Rect, hover: &HoverState, anchor: Option<(u16, u16)>) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    let body_width = hover
        .body
        .iter()
        .map(|line| line.chars().count())
        .max()
        .unwrap_or(0);
    let width =
        ((hover.title.chars().count().max(body_width) + 4).clamp(18, 64) as u16).min(area.width);
    let rows = hover.body.len().max(1);
    let height = ((rows + 2) as u16).min(area.height);

    let surface = surface::anchored(frame, area, anchor, width, height, &hover.title);
    let inner = surface.inner;
    if inner.height == 0 {
        return;
    }

    let lines: Vec<Line> = hover
        .body
        .iter()
        .take(inner.height as usize)
        .map(|line| Line::from(Span::styled(line.clone(), theme::text())))
        .collect();
    frame.render_widget(
        Paragraph::new(Text::from(lines)).style(Style::default().bg(theme::panel_bg())),
        inner,
    );
}

