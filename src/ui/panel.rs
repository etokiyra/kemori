//! The bottom panel: Problems, Output and Debug Console.
//!
//! A bordered strip below the editor, in the same quiet vocabulary as the rest
//! of Kemori. It uses the terminal's own background (no opaque surface), and
//! the border carries the tab strip and the contextual keys so the content
//! itself stays uncluttered.

use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span, Text};
use ratatui::widgets::{Block, BorderType, Paragraph};

use crate::app::panel::{PanelTab, ProblemEntry};
use crate::app::{App, Focus};
use crate::language::diagnostics::Severity;
use crate::ui::{scroll, surface, theme};

/// Draw the panel into `area`.
pub fn render(frame: &mut Frame, area: Rect, app: &mut App) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    let (title, hits) = tab_strip(app, area);
    let used = hits
        .last()
        .map_or(0, |(rect, _)| rect.x.saturating_add(rect.width) - area.x);
    app.hits.panel_tab_hits = hits;
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(theme::border(app.focus == Focus::Panel))
        .title(title)
        .title_bottom(keys_line(app, area.width));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if area.width > used.saturating_add(5) {
        let close = Rect {
            x: area.x + area.width - 3,
            y: area.y,
            width: 2,
            height: 1,
        };
        frame.render_widget(Paragraph::new(Span::styled("✕ ", theme::muted())), close);
        app.hits.panel_close_hit = Some(close);
    } else {
        app.hits.panel_close_hit = None;
    }
    if inner.height == 0 || inner.width == 0 {
        return;
    }

    match app.panel.tab {
        PanelTab::Problems => render_problems(frame, inner, app),
        PanelTab::Output => render_output(frame, inner, app),
        PanelTab::Terminal => render_terminal(frame, inner, app),
        PanelTab::Debug => render_debug(frame, inner, app),
        PanelTab::DebugConsole => render_debug_console(frame, inner, app),
    }
}

/// The tab strip in the top border: active tab filled, the rest quiet.
fn tab_strip(app: &App, area: Rect) -> (Line<'static>, Vec<(Rect, PanelTab)>) {
    let problem_count = app.panel_problems().len();
    let mut spans = vec![Span::raw(" ")];
    let mut hits = Vec::new();
    let mut x = area.x + 2;
    for (index, tab) in PanelTab::ALL.iter().enumerate() {
        if index > 0 {
            spans.push(Span::styled(" ", theme::dim()));
            x = x.saturating_add(1);
        }
        let label = match tab {
            PanelTab::Problems => format!("{} ({problem_count})", tab.label()),
            PanelTab::Terminal if !app.terminals.is_empty() => {
                format!("{} ({})", tab.label(), app.terminals.len())
            }
            _ => tab.label().to_string(),
        };
        let width = label.chars().count() as u16 + 2;
        if *tab == app.panel.tab {
            spans.push(Span::styled(
                format!(" {label} "),
                theme::pill(theme::menu_selected_bg(), theme::text_bright()),
            ));
        } else {
            spans.push(Span::styled(format!(" {label} "), theme::muted()));
        }
        hits.push((
            Rect {
                x,
                y: area.y,
                width,
                height: 1,
            },
            *tab,
        ));
        x = x.saturating_add(width);
    }
    spans.push(Span::raw(" "));
    (Line::from(spans), hits)
}

/// Contextual keys in the bottom border, dropped from the right when narrow.
fn keys_line(app: &App, width: u16) -> Line<'static> {
    let hints: &[(&str, &str)] = if app.panel.tab == PanelTab::Terminal {
        &[
            ("Esc", "editor"),
            ("Ctrl+Shift+T", "new"),
            ("Alt+1-9", "session"),
            ("Shift+PgUp", "scroll"),
        ]
    } else {
        match app.panel.tab {
            PanelTab::Problems => &[
                ("Esc", "editor"),
                ("Tab", "switch"),
                ("Enter", "open"),
                ("r", "refresh"),
                ("Alt+↑↓", "resize"),
            ],
            PanelTab::Output => &[
                ("Esc", "editor"),
                ("Tab", "switch"),
                ("Enter", "open"),
                ("r", "rerun"),
                ("x", "cancel"),
                ("Alt+↑↓", "resize"),
            ],
            PanelTab::Debug => &[
                ("Esc", "editor"),
                ("Tab", "switch"),
                ("↑↓", "frame"),
                ("Enter", "open"),
                ("Alt+↑↓", "resize"),
            ],
            _ => &[
                ("Esc", "editor"),
                ("Tab", "switch"),
                ("c", "clear"),
                ("Alt+↑↓", "resize"),
            ],
        }
    };
    Line::from(surface::hint_spans(hints, width.saturating_sub(2) as usize))
}

fn render_problems(frame: &mut Frame, area: Rect, app: &App) {
    let problems = app.panel_problems();
    if problems.is_empty() {
        render_message(
            frame,
            area,
            "No problems in the open files.",
            "F8 jumps to the next problem; the language server adds more as it connects.",
        );
        return;
    }

    // Rows alternate file headers and problem lines. Selection counts only
    // problems, so moving through the list never lands on a header.
    enum Row {
        File(String),
        Problem(usize),
    }
    let mut rows = Vec::new();
    let mut last_path: Option<&std::path::Path> = None;
    for (index, problem) in problems.iter().enumerate() {
        if last_path != Some(problem.path.as_path()) {
            rows.push(Row::File(problem.file.clone()));
            last_path = Some(problem.path.as_path());
        }
        rows.push(Row::Problem(index));
    }

    let selected_row = rows
        .iter()
        .position(|row| matches!(row, Row::Problem(index) if *index == app.panel.problem_selected))
        .unwrap_or(0);
    let visible = area.height as usize;
    let scroll = scroll_for(selected_row, rows.len(), visible);

    let width = scroll::content_width(area, rows.len(), visible);
    let lines: Vec<Line> = rows
        .iter()
        .skip(scroll)
        .take(visible)
        .map(|row| match row {
            Row::File(file) => Line::from(vec![
                Span::styled(format!("{} ", crate::ui::art::POINTER), theme::accent()),
                Span::styled(file.clone(), theme::accent_bold()),
            ]),
            Row::Problem(index) => {
                let problem = &problems[*index];
                let style = if *index == app.panel.problem_selected {
                    theme::selectable(theme::menu_selected_bg())
                        .fg(severity_color(problem.severity))
                } else {
                    Style::default().fg(severity_color(problem.severity))
                };
                Line::from(Span::styled(format!(" {} ", problem_line(problem)), style))
            }
        })
        .collect();
    frame.render_widget(Paragraph::new(Text::from(lines)), Rect { width, ..area });
    scroll::vertical(frame, area, scroll, rows.len(), visible);
}

fn problem_line(problem: &ProblemEntry) -> String {
    format!(
        "{} {:>3}:{:<3} {}",
        problem.severity.gutter(),
        problem.position.row + 1,
        problem.position.col + 1,
        problem.message
    )
}

fn render_output(frame: &mut Frame, area: Rect, app: &App) {
    let Some(run) = app.panel.output.as_ref() else {
        render_message(
            frame,
            area,
            "No task output yet.",
            "Run a project task with Ctrl+Shift+R; its output stays here.",
        );
        return;
    };
    if area.height == 0 {
        return;
    }
    let outcome_style = if run.outcome == "running" {
        theme::accent()
    } else if run.success {
        theme::success()
    } else {
        theme::error()
    };
    let header = Line::from(vec![
        Span::styled(format!(" {} ", run.title), theme::accent_bold()),
        Span::styled("·", theme::dim()),
        Span::styled(format!(" {} ", run.command), theme::muted()),
        Span::styled("·", theme::dim()),
        Span::styled(format!(" {} ", run.outcome), outcome_style),
    ]);

    let visible = area.height.saturating_sub(1) as usize;
    let scroll = scroll_for(run.selected, run.lines.len(), visible);
    let lines: Vec<Line> = run
        .lines
        .iter()
        .enumerate()
        .skip(scroll)
        .take(visible)
        .map(|(index, line)| {
            let style = if index == run.selected {
                theme::selectable(theme::menu_selected_bg())
            } else {
                theme::text()
            };
            Line::from(Span::styled(format!(" {line}"), style))
        })
        .collect();
    let header_area = Rect { height: 1, ..area };
    frame.render_widget(Paragraph::new(header), header_area);
    let content_area = Rect {
        y: area.y + 1,
        height: area.height.saturating_sub(1),
        ..area
    };
    let width = scroll::content_width(content_area, run.lines.len(), visible);
    frame.render_widget(
        Paragraph::new(Text::from(lines)),
        Rect {
            width,
            ..content_area
        },
    );
    scroll::vertical(frame, content_area, scroll, run.lines.len(), visible);
}

fn render_terminal(frame: &mut Frame, area: Rect, app: &mut App) {
    if app.terminals.is_empty() {
        render_message(
            frame,
            area,
            "No terminal is open.",
            "Ctrl+Shift+T starts a shell in the project root; Ctrl+J returns to the editor.",
        );
        return;
    }
    let content_height = area.height.saturating_sub(1) as usize;
    // Keep the PTY in step with the panel's current size before drawing.
    app.terminals
        .resize_active(area.width as usize, content_height.max(1));
    let Some(session) = app.terminals.active() else {
        return;
    };
    let scroll = session.scroll();
    let title = session.title();
    let state_style = if session.is_alive() {
        theme::success()
    } else {
        theme::error()
    };
    let header = Line::from(vec![
        Span::styled(
            format!(
                " {}/{} ",
                app.terminals.active_index() + 1,
                app.terminals.len()
            ),
            theme::muted(),
        ),
        Span::styled(title, theme::accent_bold()),
        Span::styled(" · ", theme::dim()),
        Span::styled(session.cwd().display().to_string(), theme::muted()),
        Span::styled(" · ", theme::dim()),
        Span::styled(
            if session.is_alive() {
                "running"
            } else {
                "exited"
            },
            state_style,
        ),
    ]);
    let header_area = Rect { height: 1, ..area };
    frame.render_widget(Paragraph::new(header), header_area);

    let lines: Vec<Line> = session
        .screen()
        .view(scroll, content_height.max(1))
        .into_iter()
        .map(|line| Line::from(Span::styled(format!(" {line}"), theme::text())))
        .collect();
    let content_area = Rect {
        y: area.y.saturating_add(1),
        height: area.height.saturating_sub(1),
        ..area
    };
    frame.render_widget(Paragraph::new(Text::from(lines)), content_area);

    if app.focus == Focus::Panel
        && scroll == 0
        && let Some((row, col)) = session
            .screen()
            .cursor_in_view(scroll, content_height.max(1))
    {
        frame.set_cursor_position((
            content_area
                .x
                .saturating_add(1)
                .saturating_add(col.min(u16::MAX as usize) as u16),
            content_area
                .y
                .saturating_add(row.min(u16::MAX as usize) as u16),
        ));
    }
}

fn render_debug(frame: &mut Frame, area: Rect, app: &App) {
    use crate::app::debug::DebugStatus;
    let breakpoints = breakpoint_rows(app);
    if app.debug.status == DebugStatus::Inactive
        && app.debug.frames.is_empty()
        && breakpoints.is_empty()
    {
        render_message(
            frame,
            area,
            "No active debug session.",
            "Start debugging from the palette; stack frames and variables stay docked here.",
        );
        return;
    }
    if area.height > 0 {
        let status = Span::styled(
            format!(" Debug: {} ", app.debug.status.label()),
            theme::accent_bold(),
        );
        frame.render_widget(
            Paragraph::new(Line::from(status)),
            Rect { height: 1, ..area },
        );
    }
    let content = Rect {
        y: area.y.saturating_add(1),
        height: area.height.saturating_sub(1),
        ..area
    };
    let halves = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Ratio(2, 5), Constraint::Ratio(3, 5)])
        .split(content);

    let mut stack = vec![Line::from(Span::styled(" Stack", theme::muted()))];
    if app.debug.frames.is_empty() {
        stack.push(Line::from(Span::styled("  (no frames)", theme::dim())));
    } else {
        for (index, frame) in app
            .debug
            .frames
            .iter()
            .enumerate()
            .take((halves[0].height as usize).saturating_sub(1))
        {
            let selected = index == app.panel.debug_frame_selected;
            let location = frame
                .path
                .as_ref()
                .and_then(|path| path.file_name())
                .and_then(|name| name.to_str())
                .unwrap_or("");
            let text = format!("  {} {}  {location}:{}", index + 1, frame.name, frame.line);
            let style = if selected {
                theme::selectable(theme::menu_selected_bg())
            } else {
                theme::text()
            };
            stack.push(Line::from(Span::styled(text, style)));
        }
    }
    let remaining = (halves[0].height as usize).saturating_sub(stack.len());
    if remaining > 1 {
        stack.push(Line::from(""));
        stack.push(Line::from(Span::styled(" Breakpoints", theme::muted())));
        if breakpoints.is_empty() {
            stack.push(Line::from(Span::styled("  (none)", theme::dim())));
        } else {
            for (name, line, conditional) in breakpoints.iter().take(remaining - 2) {
                let glyph = if *conditional { "◆" } else { "●" };
                stack.push(Line::from(vec![
                    Span::styled(format!("  {glyph} "), theme::error()),
                    Span::styled(name.clone(), theme::text()),
                    Span::styled(format!(":{line}"), theme::dim()),
                ]));
            }
        }
    }
    frame.render_widget(Paragraph::new(Text::from(stack)), halves[0]);

    let mut variables = vec![Line::from(Span::styled(" Variables", theme::muted()))];
    let tree = &app.debug.variable_tree;
    if tree.is_empty() {
        variables.push(Line::from(Span::styled("  (no variables)", theme::dim())));
    } else {
        let visible = tree.visible();
        for (row, index) in visible
            .iter()
            .enumerate()
            .take((halves[1].height as usize).saturating_sub(1))
        {
            let Some(entry) = tree.entry(*index) else {
                continue;
            };
            let indent = "  ".repeat(entry.depth + 1);
            let value = if entry.value.is_empty() {
                String::new()
            } else {
                format!(" = {}", entry.value)
            };
            let text = format!("{indent}{}{}", entry.name, value);
            let style = if row == tree.selected {
                theme::selectable(theme::menu_selected_bg())
            } else {
                theme::text()
            };
            variables.push(Line::from(Span::styled(text, style)));
        }
    }
    frame.render_widget(Paragraph::new(Text::from(variables)), halves[1]);
}

/// Every breakpoint in the open documents, ready for the Debug tab.
fn breakpoint_rows(app: &App) -> Vec<(String, usize, bool)> {
    let mut rows = Vec::new();
    for doc in &app.editor.documents {
        if doc.breakpoints.is_empty() {
            continue;
        }
        let name = doc
            .buffer
            .path
            .as_deref()
            .and_then(|path| path.file_name())
            .and_then(|name| name.to_str())
            .unwrap_or("Untitled")
            .to_string();
        for &row in &doc.breakpoints {
            rows.push((name.clone(), row + 1, doc.breakpoint_is_conditional(row)));
        }
    }
    rows
}

fn render_debug_console(frame: &mut Frame, area: Rect, app: &App) {
    let active = app.debug.status != crate::app::debug::DebugStatus::Inactive;
    let header_height = u16::from(active && area.height > 1);
    if app.panel.debug.is_empty() && !active {
        render_message(
            frame,
            area,
            "The debug console is empty.",
            "Start debugging from the palette; adapter output, stack frames and variables appear here.",
        );
        return;
    }
    let content_area = Rect {
        y: area.y.saturating_add(header_height),
        height: area.height.saturating_sub(header_height),
        ..area
    };
    if active {
        let mut spans = vec![Span::styled(
            format!(" Debug: {} ", app.debug.status.label()),
            theme::accent_bold(),
        )];
        if area.width >= 80 {
            spans.push(Span::styled("·", theme::dim()));
            spans.push(Span::styled(" F5 continue ", theme::muted()));
            spans.push(Span::styled("·", theme::dim()));
            spans.push(Span::styled(" F10 over ", theme::muted()));
            spans.push(Span::styled("·", theme::dim()));
            spans.push(Span::styled(" F11 into ", theme::muted()));
            spans.push(Span::styled("·", theme::dim()));
            spans.push(Span::styled(" Shift+F11 out ", theme::muted()));
            spans.push(Span::styled("·", theme::dim()));
            spans.push(Span::styled(" Shift+F5 stop ", theme::muted()));
        }
        let header = Line::from(spans);
        frame.render_widget(Paragraph::new(header), Rect { height: 1, ..area });
    }
    if content_area.height == 0 || app.panel.debug.is_empty() {
        return;
    }
    let visible = content_area.height as usize;
    let selected = app.panel.debug_selected.min(app.panel.debug.len() - 1);
    let scroll = scroll_for(selected, app.panel.debug.len(), visible);
    let lines: Vec<Line> = app
        .panel
        .debug
        .iter()
        .enumerate()
        .skip(scroll)
        .take(visible)
        .map(|(index, message)| {
            let style = if index == selected {
                theme::selectable(theme::menu_selected_bg())
            } else {
                theme::text()
            };
            Line::from(Span::styled(format!(" {message}"), style))
        })
        .collect();
    frame.render_widget(Paragraph::new(Text::from(lines)), content_area);
}

/// A two-line empty state: what is missing, then how to fill it.
fn render_message(frame: &mut Frame, area: Rect, title: &str, hint: &str) {
    let lines = vec![
        Line::from(Span::styled(format!(" {title}"), theme::muted())),
        Line::from(Span::styled(format!(" {hint}"), theme::dim())),
    ];
    frame.render_widget(Paragraph::new(Text::from(lines)), area);
}

/// Keep `selected` inside a window of `visible` rows, clamped to the content.
fn scroll_for(selected: usize, total: usize, visible: usize) -> usize {
    if visible == 0 {
        return 0;
    }
    let max_scroll = total.saturating_sub(visible);
    let mut scroll = selected.min(max_scroll);
    if selected >= scroll + visible {
        scroll = (selected + 1 - visible).min(max_scroll);
    }
    scroll
}

fn severity_color(severity: Severity) -> ratatui::style::Color {
    match severity {
        Severity::Error => theme::error_color(),
        Severity::Warning => theme::warn_color(),
        Severity::Info => theme::info_color(),
        Severity::Hint => theme::hint_color(),
    }
}
