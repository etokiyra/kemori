//! Rendering for every Kemori surface.

pub mod art;
mod breadcrumbs;
mod document_bar;
pub mod editor;
pub mod file_tree;
pub mod header;
mod navigator;
mod outline;
pub mod overlay;
pub mod panel;
pub mod project_search;
pub mod scroll;
pub mod status_bar;
pub mod surface;
pub mod tabs;
pub mod theme;
pub mod welcome;

use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::text::{Line, Span, Text};
use ratatui::widgets::Paragraph;

use crate::app::overlay::{Overlay, Search};
use crate::app::{App, Focus, Pane};
use crate::editor::Document;
use crate::language::LanguageService;

/// Draw the whole application.
pub fn render(frame: &mut Frame, app: &mut App) {
    let area = frame.area();
    let search_height = if app.search.open {
        if app.search.replace_mode { 2 } else { 1 }
    } else {
        0
    };
    let document_height = u16::from(!app.editor.is_empty());
    let panel_height = panel_height(app, area, search_height, document_height);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),               // top bar
            Constraint::Length(document_height), // document bar
            Constraint::Min(1),                  // body
            Constraint::Length(search_height),   // find bar
            Constraint::Length(panel_height),    // bottom panel
            Constraint::Length(1),               // status bar
        ])
        .split(area);

    app.hits.status_y = chunks[5].y;
    app.hits.panel_border = (panel_height > 0).then(|| Rect {
        x: chunks[4].x,
        y: chunks[4].y,
        width: chunks[4].width,
        height: 1,
    });
    if panel_height == 0 {
        app.hits.panel_tab_hits.clear();
        app.hits.panel_close_hit = None;
    }

    header::render(frame, chunks[0], app);
    if document_height > 0 {
        document_bar::render(frame, chunks[1], app);
    }
    render_body(frame, chunks[2], app);
    if app.search.open {
        overlay::render_search(frame, chunks[3], &app.search);
    }
    if panel_height >= 3 {
        panel::render(frame, chunks[4], app);
    }
    status_bar::render(frame, chunks[5], app);

    // Pages and popovers live between the top bar and the statusline, so the
    // frame stays legible even when a large surface is open.
    let overlay_area = Rect {
        x: area.x,
        y: chunks[2].y,
        width: area.width,
        height: chunks[5].y.saturating_sub(chunks[2].y),
    };
    // Quick popovers live over the editor, not the navigator, so the project
    // tree stays readable while a palette or prompt is open.
    let popover_area = if app.tree_visible {
        let width = navigator_width(app, area);
        Rect {
            x: area.x + width,
            y: chunks[2].y,
            width: area.width.saturating_sub(width),
            height: chunks[2].height,
        }
    } else {
        Rect {
            x: area.x,
            y: chunks[2].y,
            width: area.width,
            height: chunks[2].height,
        }
    };
    let toast_bottom = if panel_height > 0 {
        chunks[4].y
    } else {
        chunks[5].y
    };
    overlay::render_toasts(frame, area, toast_bottom, &app.toasts);

    match &app.overlay {
        Overlay::None => {}
        Overlay::Picker(picker) => overlay::render_picker(frame, popover_area, picker),
        Overlay::Prompt(prompt) => overlay::render_prompt(frame, popover_area, prompt),
        Overlay::Help(help) => {
            overlay::render_help(frame, overlay_area, help, &app.commands, app.anim_phase)
        }
        Overlay::Settings(state) => {
            overlay::render_settings(frame, overlay_area, state, &app.settings)
        }
        Overlay::DirPicker(picker) => overlay::render_dir_picker(frame, popover_area, picker),
        Overlay::NewProject(flow) => overlay::render_new_project(frame, popover_area, flow),
        Overlay::Diff(diff) => overlay::render_diff(frame, overlay_area, diff),
        Overlay::Commit(commit) => overlay::render_commit(frame, overlay_area, commit),
        Overlay::Blame(blame) => overlay::render_blame(frame, overlay_area, blame),
        Overlay::ReplacePreview(preview) => {
            overlay::render_replace_preview(frame, overlay_area, preview)
        }
        Overlay::ProjectSearch(state) => project_search::render(frame, overlay_area, state),
        Overlay::Variables => {
            overlay::render_variables(frame, overlay_area, &app.debug.variable_tree)
        }
        Overlay::LaunchConfig(state) => overlay::render_launch_config(frame, popover_area, state),
    }

    if app.overlay.is_none() {
        if let Some(hover) = &app.hover {
            overlay::render_hover(frame, popover_area, hover, app.cursor_screen);
        } else if let Some(completion) = &app.completion {
            overlay::render_completion(frame, popover_area, completion, app.cursor_screen);
        } else if let Some(signature) = &app.signature {
            overlay::render_signature(
                frame,
                popover_area,
                &signature.help,
                app.cursor_screen.or(signature.anchor),
            );
        }
    }
}

/// The panel's rendered height. It never takes more than a third of the
/// terminal, and it yields entirely when there is not enough room for the
/// editor.
fn panel_height(app: &App, area: Rect, search_height: u16, document_height: u16) -> u16 {
    if !app.panel.open {
        return 0;
    }
    let reserved = 3 + search_height + document_height;
    let available = area.height.saturating_sub(reserved);
    if available < 3 {
        return 0;
    }
    let maximum = (area.height / 3).max(5).min(available);
    app.panel.height.clamp(3, maximum)
}

fn render_body(frame: &mut Frame, area: Rect, app: &mut App) {
    if app.tree_visible {
        let width = navigator_width(app, area);
        let chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Length(width), Constraint::Min(1)])
            .split(area);
        app.hits.nav_border = Some(Rect {
            x: chunks[0].x + chunks[0].width.saturating_sub(1),
            y: chunks[0].y,
            width: 1,
            height: chunks[0].height,
        });
        navigator::render(frame, chunks[0], app);
        render_editor_area(frame, chunks[1], app);
    } else {
        app.hits.nav_border = None;
        app.hits.tree_hit = None;
        render_editor_area(frame, area, app);
    }
}

/// Keep the navigator useful without letting it crowd the code.
fn navigator_width(app: &App, area: Rect) -> u16 {
    let preferred = app.nav_width.clamp(20, 40);
    let third = (area.width / 3).clamp(20, 40);
    let room_for_editor = area.width.saturating_sub(24).max(12);
    preferred.min(third).min(room_for_editor)
}

fn render_editor_area(frame: &mut Frame, area: Rect, app: &mut App) {
    if app.editor.is_empty() {
        welcome::render(frame, area, app);
        app.viewport_height = area.height.saturating_sub(2) as usize;
        app.cursor_screen = None;
        return;
    }

    app.viewport_height = area.height as usize;
    app.cursor_screen = None;
    app.editor_body_rect = Some(area);

    let editor_focused = app.focus == Focus::Editor;
    if app.split && app.pane_right_index().is_some() && area.width >= 34 {
        render_split(frame, area, app, editor_focused);
    } else {
        let index = app.editor.active_index();
        app.cursor_screen = render_pane(
            frame,
            area,
            &app.language,
            &mut app.editor.documents,
            &app.search,
            index,
            editor_focused,
            app.inline_diagnostics,
            app.wrap,
            app.show_line_numbers,
        );
    }
    let body = app.editor_body_rect.unwrap_or(area);
    set_gutter_hit(app, body);
}

/// Record the gutter rectangle so a click can toggle a breakpoint.
fn set_gutter_hit(app: &mut App, area: Rect) {
    let number_width = if app.show_line_numbers {
        app.editor
            .active_document()
            .map_or(0, |doc| doc.buffer.len_lines().max(1).to_string().len())
    } else {
        0
    };
    let gutter = (number_width + 3) as u16;
    app.hits.gutter_hit = Some(Rect {
        x: area.x,
        y: area.y,
        width: gutter.min(area.width),
        height: area.height,
    });
}

/// Draw the two panes, each with a small filename header, and the focused-pane
/// rule between them.
fn render_split(frame: &mut Frame, area: Rect, app: &mut App, editor_focused: bool) {
    app.viewport_height = area.height.saturating_sub(1) as usize;
    let columns = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Ratio(1, 2),
            Constraint::Length(1),
            Constraint::Ratio(1, 2),
        ])
        .split(area);

    let rule: Vec<Line> = (0..columns[1].height)
        .map(|_| Line::from(Span::styled("│", theme::border(false))))
        .collect();
    frame.render_widget(Paragraph::new(Text::from(rule)), columns[1]);

    let idle = Search::default();
    let left_focused = editor_focused && app.focus_pane == Pane::Primary;
    let right_focused = editor_focused && app.focus_pane == Pane::Secondary;
    let left_search = if left_focused { &app.search } else { &idle };
    let right_search = if right_focused { &app.search } else { &idle };
    let left_index = app.pane_left_index();
    let right_index = app.pane_right_index().unwrap_or(left_index);

    let left_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Min(1)])
        .split(columns[0]);
    let right_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Min(1)])
        .split(columns[2]);

    render_pane_header(frame, left_chunks[0], app, left_index, left_focused, "1");
    render_pane_header(frame, right_chunks[0], app, right_index, right_focused, "2");

    let left = render_pane(
        frame,
        left_chunks[1],
        &app.language,
        &mut app.editor.documents,
        left_search,
        left_index,
        left_focused,
        app.inline_diagnostics,
        app.wrap,
        app.show_line_numbers,
    );
    if left_focused {
        app.cursor_screen = left;
        app.editor_body_rect = Some(left_chunks[1]);
    }

    let right = render_pane(
        frame,
        right_chunks[1],
        &app.language,
        &mut app.editor.documents,
        right_search,
        right_index,
        right_focused,
        app.inline_diagnostics,
        app.wrap,
        app.show_line_numbers,
    );
    if right_focused {
        app.cursor_screen = right;
        app.editor_body_rect = Some(right_chunks[1]);
    }
}

/// A pane header: a focus bar, the filename and an unsaved marker.
fn render_pane_header(
    frame: &mut Frame,
    area: Rect,
    app: &App,
    index: usize,
    focused: bool,
    pane: &str,
) {
    let Some(doc) = app.editor.documents.get(index) else {
        return;
    };
    let name = doc.buffer.path.as_deref().map_or_else(
        || "Untitled".to_string(),
        |path| {
            path.strip_prefix(app.workspace.root())
                .unwrap_or(path)
                .display()
                .to_string()
        },
    );
    let (bar, style) = if focused {
        ("▏", theme::accent_bold())
    } else {
        (" ", theme::dim())
    };
    let mut spans = vec![
        Span::styled(bar, theme::accent()),
        Span::styled(format!(" {pane} "), theme::dim()),
        Span::styled(name, style),
    ];
    if doc.is_dirty() {
        spans.push(Span::styled(" ●", theme::star()));
    }
    frame.render_widget(Paragraph::new(Line::from(spans)), area);
}

/// Render one document into a pane, returning the cursor screen position when
/// the pane is focused and the cursor is visible.
#[allow(clippy::too_many_arguments)]
fn render_pane(
    frame: &mut Frame,
    area: Rect,
    language: &LanguageService,
    documents: &mut [Document],
    search: &Search,
    index: usize,
    focused: bool,
    inline_diagnostics: bool,
    wrap: bool,
    show_line_numbers: bool,
) -> Option<(u16, u16)> {
    let language_id = documents.get(index)?.buffer.language;
    let provider = language.provider(language_id);
    let doc = documents.get_mut(index)?;
    editor::render(
        frame,
        area,
        doc,
        provider,
        search,
        focused,
        inline_diagnostics,
        wrap,
        show_line_numbers,
    )
}

/// Center a rectangle of the given size within `area`.
pub(crate) fn centered(area: Rect, width: u16, height: u16) -> Rect {
    let width = width.min(area.width);
    let height = height.min(area.height);
    let x = area.x + (area.width.saturating_sub(width)) / 2;
    let y = area.y + (area.height.saturating_sub(height)) / 2;
    Rect {
        x,
        y,
        width,
        height,
    }
}
