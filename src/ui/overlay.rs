//! Overlays: command palette, quick open, prompts and the search bar.
//!
//! Mellow's `ui.menu` language: a panel background, a blue accent border, stars
//! in the title, and a `ui.menu.selected` highlight row.

use std::collections::HashMap;

use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span, Text};
use ratatui::widgets::{Block, BorderType, Clear, Paragraph};

use crate::app::LaunchConfigState;
use crate::app::overlay::{
    CompletionState, DiffLineKind, DiffState, DirEntryKind, DirPicker, Help, HoverState,
    NewProject, NewProjectStep, Picker, Prompt, ReplacePreview, Search, SearchField,
};
use crate::app::{SETTINGS_ROWS, SettingsRow, SettingsState, Toast, ToastKind, VariableTree};
use crate::commands::CommandRegistry;
use crate::project::create;
use crate::settings::Settings;
use crate::ui::{art, centered, scroll, surface, theme};

include!("overlay_picker.rs");
include!("overlay_popups.rs");
include!("overlay_help.rs");
include!("overlay_diff.rs");
include!("overlay_commit.rs");
include!("overlay_replace.rs");
include!("overlay_search.rs");
include!("overlay_project.rs");
include!("overlay_variables.rs");
include!("overlay_launch.rs");

/// A warm, contextual empty state for a picker with nothing to show.
///
/// A missing search result should never feel like a dead end, so the familiar
/// keeps the user company and the hint suggests what to do next. Short panels
/// get the single-line familiar instead of the full composition.
fn picker_empty(picker: &Picker, height: usize) -> Vec<Line<'static>> {
    let (pose, title, hint): (&[&str], &str, &str) = match picker.title.as_str() {
        "Changed Files" => (
            art::CAT_ASLEEP,
            "the working tree is clean",
            "edit a file and it will appear here",
        ),
        "Diagnostics" => (
            art::CAT_HAPPY,
            "no problems found",
            "a tidy little codebase",
        ),
        "Search Results" => (
            art::CAT_CURIOUS,
            "nothing matched",
            "try a different word or pattern",
        ),
        "Workspace Symbols" => (
            art::CAT_CURIOUS,
            "no symbols found",
            "this project may still be waking up",
        ),
        "Symbols" => (
            art::CAT_CURIOUS,
            "no symbols in this file",
            "nothing to outline yet",
        ),
        "References" => (
            art::CAT_CURIOUS,
            "no references found",
            "the symbol may be unused here",
        ),
        "Code Actions" => (
            art::CAT_SLEEPY,
            "no quick fixes here",
            "the code under the cursor looks settled",
        ),
        "Language Setup" => (
            art::CAT_HAPPY,
            "every language tool is ready",
            "nothing left to install",
        ),
        _ => (
            art::CAT_CURIOUS,
            "no matches",
            "keep typing to narrow it down",
        ),
    };
    if height >= 6 {
        art::empty_state(pose, title, hint)
    } else if height >= 1 {
        vec![art::familiar_line(title)]
    } else {
        Vec::new()
    }
}

/// Render the Settings screen: a filter, section headings and editable rows.
pub fn render_settings(frame: &mut Frame, area: Rect, state: &SettingsState, settings: &Settings) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    let surface = surface::page(frame, area, "Settings");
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
            Constraint::Length(1),
        ])
        .split(inner);

    let mut query = vec![Span::styled(" ❯ ", theme::star())];
    if state.query.is_empty() {
        query.push(Span::styled("filter settings…", theme::muted()));
    } else {
        query.push(Span::styled(state.query.clone(), theme::bright()));
    }
    frame.render_widget(Paragraph::new(Line::from(query)).style(on_panel), chunks[0]);
    let cursor_x = chunks[0].x + 3 + state.query.chars().count() as u16;
    if cursor_x < chunks[0].x + chunks[0].width {
        frame.set_cursor_position((cursor_x, chunks[0].y));
    }
    render_divider(frame, chunks[1]);
    render_settings_rows(frame, chunks[2], state, settings);
    let description = setting_description(state.selected_row());
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(" ", theme::dim()),
            Span::styled(description, theme::muted()),
        ]))
        .style(on_panel),
        chunks[3],
    );
    surface::footer(
        frame,
        chunks[4],
        &[
            ("↑↓", "move"),
            ("Enter", "change"),
            ("←→", "adjust"),
            ("Esc", "close"),
        ],
    );
}

fn render_settings_rows(frame: &mut Frame, list: Rect, state: &SettingsState, settings: &Settings) {
    let on_panel = Style::default().bg(theme::panel_bg());
    let visible = state.visible_rows();
    let label_width = SETTINGS_ROWS
        .iter()
        .filter(|row| row.is_actionable())
        .map(|row| row.label().chars().count())
        .max()
        .unwrap_or(0);
    let selected_row = visible
        .iter()
        .position(|index| *index == state.selected)
        .unwrap_or(0);
    let rows = list.height as usize;
    let start = if selected_row >= rows {
        selected_row + 1 - rows
    } else {
        0
    };
    let width = scroll::content_width(list, visible.len(), rows);
    let mut lines = Vec::new();
    for index in visible.iter().skip(start).take(rows) {
        let row = SETTINGS_ROWS[*index];
        if let SettingsRow::Header(title) = row {
            lines.push(
                Line::from(Span::styled(format!(" {title}"), theme::accent_bold())).style(on_panel),
            );
            continue;
        }
        let highlighted = *index == state.selected;
        let marker = if highlighted {
            Span::styled(" ❯ ", theme::star())
        } else {
            Span::raw("   ")
        };
        let label_style = if highlighted {
            theme::bright_bold()
        } else {
            theme::text()
        };
        let value_style = if highlighted {
            theme::accent_bold()
        } else {
            theme::muted()
        };
        let mut spans = vec![
            marker,
            Span::styled(format!("{:<label_width$}", row.label()), label_style),
        ];
        let value = setting_value(row, settings);
        if !value.is_empty() {
            spans.push(Span::styled("  ", theme::dim()));
            spans.push(Span::styled(value, value_style));
        }
        let mut line = Line::from(spans).style(on_panel);
        if highlighted {
            line = line.style(theme::selectable(theme::menu_selected_bg()));
        }
        lines.push(line);
    }
    frame.render_widget(
        Paragraph::new(Text::from(lines)).style(on_panel),
        Rect { width, ..list },
    );
    scroll::vertical(frame, list, start, visible.len(), rows);
}

/// A one-line explanation of the selected setting.
fn setting_description(row: SettingsRow) -> &'static str {
    match row {
        SettingsRow::Theme => "Choose the palette Kemori draws every surface with.",
        SettingsRow::LineNumbers => "Show a line-number gutter beside the code.",
        SettingsRow::Animations => "Animate the welcome scene and busy indicator.",
        SettingsRow::SoftWrap => "Wrap long lines at the editor edge instead of scrolling.",
        SettingsRow::IndentWidth => "Preferred indent width; Auto follows the file's style.",
        SettingsRow::UseSpaces => "Insert spaces instead of tab characters when indenting.",
        SettingsRow::InlineDiagnostics => "Show diagnostic messages at the end of the line.",
        SettingsRow::AutoCompletion => "Offer completions automatically while typing.",
        SettingsRow::Autosave => "Save changed buffers shortly after you stop typing.",
        SettingsRow::FormatOnSave => "Ask the language server to format before writing.",
        SettingsRow::Reset => "Restore every preference to its default value.",
        SettingsRow::Back => "Return to the editor.",
        SettingsRow::Header(_) => "Settings are grouped by the part of Kemori they change.",
    }
}

/// The value column for a settings row.
fn setting_value(row: SettingsRow, settings: &Settings) -> String {
    match row {
        SettingsRow::Theme => settings.theme.name().to_string(),
        SettingsRow::LineNumbers => checkbox(settings.line_numbers),
        SettingsRow::Animations => checkbox(settings.motion),
        SettingsRow::SoftWrap => checkbox(settings.soft_wrap),
        SettingsRow::IndentWidth => match settings.indent_width {
            None => "Auto".to_string(),
            Some(width) => width.to_string(),
        },
        SettingsRow::UseSpaces => checkbox(settings.use_spaces),
        SettingsRow::InlineDiagnostics => checkbox(settings.inline_diagnostics),
        SettingsRow::AutoCompletion => checkbox(settings.auto_completion),
        SettingsRow::Autosave => checkbox(settings.autosave),
        SettingsRow::FormatOnSave => checkbox(settings.format_on_save),
        SettingsRow::Header(_) | SettingsRow::Reset | SettingsRow::Back => String::new(),
    }
}

fn checkbox(value: bool) -> String {
    if value {
        "[x]".to_string()
    } else {
        "[ ]".to_string()
    }
}

/// Render the signature-help popup, anchored just below the cursor.
pub fn render_signature(
    frame: &mut Frame,
    area: Rect,
    help: &crate::language::lsp::convert::SignatureHelp,
    anchor: Option<(u16, u16)>,
) {
    let Some(signature) = help.signatures.get(help.active) else {
        return;
    };
    if area.width == 0 || area.height == 0 {
        return;
    }
    let on_panel = Style::default().bg(theme::panel_bg());

    // The label with the active parameter emphasised.
    let active_parameter = if signature.parameters.is_empty() {
        0
    } else {
        help.parameter.min(signature.parameters.len() - 1)
    };
    let (before, parameter, after) =
        split_parameter(&signature.label, &signature.parameters, active_parameter);
    let mut spans = vec![Span::styled("✦ ", theme::star())];
    match parameter {
        Some(parameter) => {
            spans.push(Span::styled(before.to_string(), theme::text()));
            spans.push(Span::styled(parameter.to_string(), theme::accent_bold()));
            spans.push(Span::styled(after.to_string(), theme::text()));
        }
        None => spans.push(Span::styled(signature.label.clone(), theme::text())),
    }

    let documentation = signature
        .documentation
        .as_deref()
        .and_then(|text| text.lines().find(|line| !line.trim().is_empty()));
    let parameter_documentation = signature
        .parameter_documentation
        .get(active_parameter)
        .map(String::as_str)
        .and_then(|text| text.lines().find(|line| !line.trim().is_empty()));
    let label_width = signature.label.chars().count();
    let doc_width = documentation.map_or(0, |line| line.trim().chars().count());
    let param_width = parameter_documentation.map_or(0, |line| line.trim().chars().count());
    let width =
        ((label_width.max(doc_width).max(param_width) + 4).clamp(24, 84) as u16).min(area.width);
    let inner_width = width.saturating_sub(2) as usize;

    let mut rows: Vec<Line> = vec![Line::from(spans)];
    if let Some(documentation) = documentation {
        rows.push(Line::from(Span::styled(
            truncate(documentation.trim(), inner_width),
            theme::muted(),
        )));
    }
    if let Some(documentation) = parameter_documentation {
        rows.push(Line::from(Span::styled(
            truncate(&format!("param: {}", documentation.trim()), inner_width),
            theme::dim(),
        )));
    }
    if help.signatures.len() > 1 {
        rows.push(Line::from(Span::styled(
            format!(
                "{}/{} signatures · PgUp/PgDn switch",
                help.active + 1,
                help.signatures.len()
            ),
            theme::dim(),
        )));
    }
    let height = (rows.len() as u16 + 2).min(area.height);

    let surface = surface::anchored(frame, area, anchor, width, height, "signature");
    let inner = surface.inner;
    if inner.height == 0 {
        return;
    }

    // The paragraph clips horizontally at the panel edge, keeping the styled
    // signature spans intact.
    frame.render_widget(Paragraph::new(Text::from(rows)).style(on_panel), inner);
}

/// Split a signature label around its active parameter, if it can be found.
fn split_parameter<'a>(
    signature: &'a str,
    parameters: &'a [String],
    active: usize,
) -> (&'a str, Option<&'a str>, &'a str) {
    let Some(parameter) = parameters.get(active) else {
        return (signature, None, "");
    };
    if parameter.is_empty() {
        return (signature, None, "");
    }
    match signature.find(parameter.as_str()) {
        Some(index) => (
            &signature[..index],
            Some(&signature[index..index + parameter.len()]),
            &signature[index + parameter.len()..],
        ),
        None => (signature, None, ""),
    }
}

// ---------------------------------------------------------------------------
// Directory picker and new-project flow
// ---------------------------------------------------------------------------

/// Draw a rounded panel with a title, returning its inner rect.
fn draw_panel(
    frame: &mut Frame,
    area: Rect,
    title: Line<'static>,
    width: u16,
    height: u16,
) -> Rect {
    let rect = centered(area, width, height);
    frame.render_widget(Clear, rect);
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(theme::accent())
        .style(Style::default().bg(theme::panel_bg()))
        .title(title);
    let inner = block.inner(rect);
    frame.render_widget(block, rect);
    inner
}

fn panel_title(text: &str) -> Line<'static> {
    Line::from(Span::styled(format!(" {text} "), theme::accent_bold()))
}

fn panel_subtitle(text: &str, width: u16) -> Line<'static> {
    Line::from(vec![
        Span::styled("  ", theme::dim()),
        Span::styled(
            truncate(text, width.saturating_sub(3) as usize),
            theme::bright(),
        ),
    ])
}

fn render_divider(frame: &mut Frame, rect: Rect) {
    frame.render_widget(
        Paragraph::new(Span::styled("─".repeat(rect.width as usize), theme::dim()))
            .style(Style::default().bg(theme::panel_bg())),
        rect,
    );
}

fn render_footer(frame: &mut Frame, rect: Rect, text: &str, error: bool) {
    let style = if error { theme::error() } else { theme::dim() };
    frame.render_widget(
        Paragraph::new(Span::styled(
            format!(
                "  {}",
                truncate(text, rect.width.saturating_sub(3) as usize)
            ),
            style,
        ))
        .style(Style::default().bg(theme::panel_bg())),
        rect,
    );
}

/// Render selectable `(label, detail)` rows with the selected row highlighted.
fn render_panel_rows(frame: &mut Frame, list: Rect, rows: &[(String, String)], selected: usize) {
    let on_panel = Style::default().bg(theme::panel_bg());
    if rows.is_empty() {
        frame.render_widget(
            Paragraph::new(art::empty_state(
                art::CAT_CURIOUS,
                "nothing here",
                "try another folder",
            ))
            .style(on_panel),
            list,
        );
        return;
    }
    let visible = list.height as usize;
    let start = if selected >= visible {
        selected + 1 - visible
    } else {
        0
    };
    let width = list.width as usize;
    // Align the detail column to the widest label so the list reads as a table.
    let label_width = rows
        .iter()
        .map(|(label, _)| label.chars().count())
        .max()
        .unwrap_or(0);
    let mut lines = Vec::new();
    for (index, (label, detail)) in rows.iter().enumerate().skip(start).take(visible) {
        let highlighted = index == selected;
        let marker = if highlighted {
            Span::styled(" ❯ ", theme::star())
        } else {
            Span::raw("   ")
        };
        let label_style = if highlighted {
            theme::bright_bold()
        } else {
            theme::text()
        };
        let mut spans = vec![
            marker,
            Span::styled(format!("{label:<label_width$}"), label_style),
        ];
        if !detail.is_empty() {
            spans.push(Span::styled("  ", theme::dim()));
            let used = 3 + label_width + 2;
            let budget = width.saturating_sub(used + 1);
            spans.push(Span::styled(truncate(detail, budget), theme::dim()));
        }
        let mut line = Line::from(spans).style(on_panel);
        if highlighted {
            line = line.style(theme::selectable(theme::menu_selected_bg()));
        }
        lines.push(line);
    }
    frame.render_widget(Paragraph::new(Text::from(lines)).style(on_panel), list);
}

/// A compact path, using `~` for the home directory when possible.
fn compact_path(path: &std::path::Path) -> String {
    if let Some(home) = std::env::var_os("HOME").map(std::path::PathBuf::from)
        && let Ok(relative) = path.strip_prefix(&home)
    {
        return format!("~/{}", relative.display());
    }
    path.display().to_string()
}

fn directory_rows(entries: &[crate::app::overlay::DirEntry]) -> Vec<(String, String)> {
    entries
        .iter()
        .map(|entry| {
            let label = match entry.kind {
                DirEntryKind::ChooseCurrent => "✓  use this folder".to_string(),
                DirEntryKind::Parent => "..".to_string(),
                DirEntryKind::Directory => format!("{}/", entry.name),
            };
            (label, String::new())
        })
        .collect()
}

/// Render the "Open Project…" directory browser.
pub fn render_dir_picker(frame: &mut Frame, area: Rect, picker: &DirPicker) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    let browser = &picker.browser;
    let rows = directory_rows(&browser.entries);
    let width = ((area.width as u32 * 3 / 5) as u16)
        .clamp(40, 84)
        .min(area.width.max(1));
    let visible = rows.len().min(14);
    let height = (visible as u16 + 4).min(area.height);
    let inner = draw_panel(frame, area, panel_title("Open Project"), width, height);
    if inner.height < 4 {
        return;
    }

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Min(1),
            Constraint::Length(1),
        ])
        .split(inner);
    frame.render_widget(
        Paragraph::new(panel_subtitle(
            &compact_path(&browser.current),
            chunks[0].width,
        ))
        .style(Style::default().bg(theme::panel_bg())),
        chunks[0],
    );
    render_divider(frame, chunks[1]);
    render_panel_rows(frame, chunks[2], &rows, browser.selected);
    match &browser.error {
        Some(error) => render_footer(frame, chunks[3], error, true),
        None => render_footer(
            frame,
            chunks[3],
            "↑↓ move  ·  Enter open  ·  ← up  ·  Esc cancel",
            false,
        ),
    }
}

/// Render notifications stacked above the statusline or panel.
///
/// `bottom` is the first row that must stay clear (the panel's top border, or
/// the statusline). Toasts grow upward from there, so they never land on the
/// panel's keys or the status text.
pub fn render_toasts(frame: &mut Frame, area: Rect, bottom: u16, toasts: &[Toast]) {
    if toasts.is_empty() || area.height < 4 || area.width < 20 {
        return;
    }
    let width = ((area.width as usize) * 2 / 3).clamp(20, 64) as u16;
    let x = area.x + area.width.saturating_sub(width + 2);
    let on_panel = Style::default().bg(theme::panel_bg());

    for (index, toast) in toasts.iter().rev().take(3).enumerate() {
        let y = bottom.saturating_sub(1 + index as u16);
        if y <= area.y + 1 {
            break;
        }
        let rect = Rect {
            x,
            y,
            width,
            height: 1,
        };
        let (glyph, style) = match toast.kind {
            ToastKind::Success => ("✓", theme::success()),
            ToastKind::Error => ("✖", theme::error()),
            ToastKind::Info => ("·", theme::info()),
        };
        let message = truncate(&toast.message, width.saturating_sub(5) as usize);
        let pad = (width as usize).saturating_sub(4 + message.chars().count());
        let line = Line::from(vec![
            Span::styled("▏", style.bg(theme::panel_bg())),
            Span::styled(format!(" {glyph} "), style.bg(theme::panel_bg())),
            Span::styled(message, on_panel),
            Span::styled(" ".repeat(pad), on_panel),
        ]);
        frame.render_widget(Clear, rect);
        frame.render_widget(Paragraph::new(line).style(on_panel), rect);
    }
}

/// Fill the remaining width of a search row with the panel background.
fn pad_line(spans: &mut Vec<Span<'static>>, width: u16) {
    let used: usize = spans.iter().map(|span| span.content.chars().count()).sum();
    let pad = (width as usize).saturating_sub(used);
    spans.push(Span::styled(
        " ".repeat(pad),
        Style::default().bg(theme::panel_bg()),
    ));
}

/// Shorten text to `max` columns, appending an ellipsis when clipped.
fn truncate(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    if max == 0 {
        return String::new();
    }
    if max == 1 {
        return "…".to_string();
    }
    let mut out: String = text.chars().take(max - 1).collect();
    out.push('…');
    out
}
