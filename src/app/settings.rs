//! The Settings screen and the live application of global preferences.

use super::*;
use crate::settings::{INDENT_CHOICES, Settings, ThemeId};

impl App {
    /// Apply the current preferences to the live theme and editor state.
    ///
    /// Called at startup and after every change, so a preference takes effect
    /// immediately rather than on the next launch.
    pub(super) fn apply_settings(&mut self) {
        crate::ui::theme::set_theme(self.settings.theme);
        self.show_line_numbers = self.settings.line_numbers;
        self.wrap = self.settings.soft_wrap;
        self.motion = self.settings.motion;
        self.inline_diagnostics = self.settings.inline_diagnostics;
        let width = self.settings.indent_width.map(usize::from);
        self.editor
            .set_indent_preference(width, self.settings.use_spaces);
    }

    /// Open the Settings screen.
    pub(super) fn open_settings(&mut self) {
        self.overlay = Overlay::Settings(SettingsState::default());
    }

    /// Write the preferences if the user changed any this session.
    ///
    /// Settings are saved on quit (like the session and recent stores), so Kemori
    /// never creates a settings file for a user who changed nothing.
    pub(super) fn persist_settings(&self) {
        if self.settings_dirty {
            self.settings.save();
        }
    }

    /// Handle a key while the Settings screen is open.
    pub(super) fn handle_settings_key(&mut self, key: KeyEvent) {
        let control = key.modifiers.contains(KeyModifiers::CONTROL);
        let alt = key.modifiers.contains(KeyModifiers::ALT);
        match key.code {
            KeyCode::Esc => {
                if let Overlay::Settings(state) = &mut self.overlay
                    && !state.query.is_empty()
                {
                    state.clear_query();
                    return;
                }
                self.overlay = Overlay::None;
                return;
            }
            KeyCode::Up | KeyCode::BackTab => {
                if let Overlay::Settings(state) = &mut self.overlay {
                    state.move_up();
                }
                return;
            }
            KeyCode::Down | KeyCode::Tab => {
                if let Overlay::Settings(state) = &mut self.overlay {
                    state.move_down();
                }
                return;
            }
            KeyCode::Backspace => {
                if let Overlay::Settings(state) = &mut self.overlay {
                    state.backspace();
                }
                return;
            }
            // Space toggles the selected row when no filter is active; once a
            // filter is being typed it is just another character.
            KeyCode::Char(' ')
                if !control
                    && !alt
                    && matches!(&self.overlay, Overlay::Settings(state) if state.query.is_empty()) =>
                {}
            KeyCode::Char(character) if !control && !alt => {
                if let Overlay::Settings(state) = &mut self.overlay {
                    state.push_char(character);
                }
                return;
            }
            _ => {}
        }
        let row = match &self.overlay {
            Overlay::Settings(state) => state.selected_row(),
            _ => return,
        };
        match key.code {
            KeyCode::Enter | KeyCode::Right | KeyCode::Char(' ') => self.change_setting(row, 1),
            KeyCode::Left => self.change_setting(row, -1),
            _ => {}
        }
    }

    /// Change the value on `row` by `delta`, apply it, and persist it.
    fn change_setting(&mut self, row: SettingsRow, delta: i32) {
        match row {
            SettingsRow::Header(_) => {}
            SettingsRow::Theme => {
                self.settings.theme = cycle(&ThemeId::ALL, self.settings.theme, delta);
            }
            SettingsRow::LineNumbers => self.settings.line_numbers = !self.settings.line_numbers,
            SettingsRow::Animations => self.settings.motion = !self.settings.motion,
            SettingsRow::SoftWrap => self.settings.soft_wrap = !self.settings.soft_wrap,
            SettingsRow::IndentWidth => {
                self.settings.indent_width =
                    cycle(&INDENT_CHOICES, self.settings.indent_width, delta);
            }
            SettingsRow::UseSpaces => self.settings.use_spaces = !self.settings.use_spaces,
            SettingsRow::InlineDiagnostics => {
                self.settings.inline_diagnostics = !self.settings.inline_diagnostics
            }
            SettingsRow::AutoCompletion => {
                self.settings.auto_completion = !self.settings.auto_completion
            }
            SettingsRow::Autosave => self.settings.autosave = !self.settings.autosave,
            SettingsRow::FormatOnSave => {
                self.settings.format_on_save = !self.settings.format_on_save
            }
            SettingsRow::Reset => {
                self.settings = Settings::default();
                self.set_status("Settings reset to defaults");
            }
            SettingsRow::Back => {
                self.overlay = Overlay::None;
                return;
            }
        }
        self.apply_settings();
        self.settings_dirty = true;
    }
}

/// A row on the Settings screen: a section heading or an editable preference.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsRow {
    Header(&'static str),
    Theme,
    LineNumbers,
    Animations,
    SoftWrap,
    IndentWidth,
    UseSpaces,
    InlineDiagnostics,
    AutoCompletion,
    Autosave,
    FormatOnSave,
    Reset,
    Back,
}

/// The rows of the Settings screen, in display order.
pub const SETTINGS_ROWS: [SettingsRow; 16] = [
    SettingsRow::Header("Appearance"),
    SettingsRow::Theme,
    SettingsRow::LineNumbers,
    SettingsRow::Animations,
    SettingsRow::Header("Editor"),
    SettingsRow::SoftWrap,
    SettingsRow::IndentWidth,
    SettingsRow::UseSpaces,
    SettingsRow::InlineDiagnostics,
    SettingsRow::Autosave,
    SettingsRow::FormatOnSave,
    SettingsRow::Header("Completion"),
    SettingsRow::AutoCompletion,
    SettingsRow::Header("General"),
    SettingsRow::Reset,
    SettingsRow::Back,
];

impl SettingsRow {
    /// Whether the row can be edited or activated.
    pub fn is_actionable(self) -> bool {
        !matches!(self, SettingsRow::Header(_))
    }

    /// The label shown on the row.
    pub fn label(self) -> &'static str {
        match self {
            SettingsRow::Header(title) => title,
            SettingsRow::Theme => "Theme",
            SettingsRow::LineNumbers => "Line numbers",
            SettingsRow::Animations => "Animations",
            SettingsRow::SoftWrap => "Soft wrap",
            SettingsRow::IndentWidth => "Indent width",
            SettingsRow::UseSpaces => "Use spaces",
            SettingsRow::InlineDiagnostics => "Inline diagnostics",
            SettingsRow::AutoCompletion => "Automatic completion",
            SettingsRow::Autosave => "Autosave",
            SettingsRow::FormatOnSave => "Format on save",
            SettingsRow::Reset => "Reset to defaults",
            SettingsRow::Back => "Back",
        }
    }
}

/// Selection and filter state for the Settings screen.
pub struct SettingsState {
    pub selected: usize,
    pub query: String,
}

impl Default for SettingsState {
    fn default() -> Self {
        SettingsState {
            selected: 1,
            query: String::new(),
        }
    }
}

impl SettingsState {
    pub fn selected_row(&self) -> SettingsRow {
        let selectable = self.selectable_rows();
        let index = if selectable.contains(&self.selected) {
            self.selected
        } else {
            *selectable.first().unwrap_or(&0)
        };
        SETTINGS_ROWS[index.min(SETTINGS_ROWS.len().saturating_sub(1))]
    }

    /// Indices into `SETTINGS_ROWS` to render.
    ///
    /// With an empty filter this is every row, including section headings.
    /// With a filter it is only the matching actionable rows, so the list reads
    /// as search results rather than a set of orphaned headings.
    pub fn visible_rows(&self) -> Vec<usize> {
        if self.query.trim().is_empty() {
            return (0..SETTINGS_ROWS.len()).collect();
        }
        self.selectable_rows()
    }

    /// Actionable rows that match the current filter.
    pub fn selectable_rows(&self) -> Vec<usize> {
        let query = self.query.to_lowercase();
        SETTINGS_ROWS
            .iter()
            .enumerate()
            .filter(|(_, row)| row.is_actionable())
            .filter(|(_, row)| query.is_empty() || row.label().to_lowercase().contains(&query))
            .map(|(index, _)| index)
            .collect()
    }

    pub fn push_char(&mut self, character: char) {
        self.query.push(character);
        self.selected = self.selectable_rows().first().copied().unwrap_or(0);
    }

    pub fn backspace(&mut self) {
        self.query.pop();
        self.selected = self.selectable_rows().first().copied().unwrap_or(0);
    }

    pub fn clear_query(&mut self) {
        self.query.clear();
        self.selected = self.selectable_rows().first().copied().unwrap_or(0);
    }

    /// Move the selection to the previous selectable row.
    pub fn move_up(&mut self) {
        let selectable = self.selectable_rows();
        if let Some(position) = selectable.iter().position(|index| *index == self.selected) {
            if position > 0 {
                self.selected = selectable[position - 1];
            }
        } else if let Some(first) = selectable.first() {
            self.selected = *first;
        }
    }

    /// Move the selection to the next selectable row.
    pub fn move_down(&mut self) {
        let selectable = self.selectable_rows();
        if let Some(position) = selectable.iter().position(|index| *index == self.selected) {
            if position + 1 < selectable.len() {
                self.selected = selectable[position + 1];
            }
        } else if let Some(first) = selectable.first() {
            self.selected = *first;
        }
    }
}

/// Pick the neighbour of `current` within `choices`, wrapping around.
fn cycle<T: Copy + PartialEq>(choices: &[T], current: T, delta: i32) -> T {
    if choices.is_empty() {
        return current;
    }
    let index = choices.iter().position(|c| *c == current).unwrap_or(0) as i32;
    let len = choices.len() as i32;
    choices[(index + delta).rem_euclid(len) as usize]
}
