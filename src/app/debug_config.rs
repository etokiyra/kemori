//! In-app editor for per-project debug launch overrides.

use super::*;

/// Editable debug launch overrides.
pub struct LaunchConfigState {
    pub config: crate::debug::LaunchConfig,
    pub selected: usize,
}

impl LaunchConfigState {
    pub const FIELDS: [&'static str; 4] =
        ["Program", "Arguments", "Working directory", "Environment"];

    pub fn new(config: crate::debug::LaunchConfig) -> Self {
        LaunchConfigState {
            config,
            selected: 0,
        }
    }

    pub fn value(&self) -> &str {
        match self.selected {
            0 => &self.config.program,
            1 => &self.config.arguments,
            2 => &self.config.cwd,
            _ => &self.config.environment,
        }
    }

    pub fn value_mut(&mut self) -> &mut String {
        match self.selected {
            0 => &mut self.config.program,
            1 => &mut self.config.arguments,
            2 => &mut self.config.cwd,
            _ => &mut self.config.environment,
        }
    }

    pub fn move_up(&mut self) {
        self.selected = self.selected.saturating_sub(1);
    }

    pub fn move_down(&mut self) {
        self.selected = (self.selected + 1).min(Self::FIELDS.len() - 1);
    }
}

impl App {
    /// Open the launch configuration form for the current project.
    pub(super) fn open_launch_config(&mut self) {
        self.overlay = Overlay::LaunchConfig(LaunchConfigState::new(self.launch_config.clone()));
    }

    pub(super) fn handle_launch_config_key(&mut self, key: KeyEvent) {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let Overlay::LaunchConfig(state) = &mut self.overlay else {
            return;
        };
        match key.code {
            KeyCode::Esc => self.overlay = Overlay::None,
            KeyCode::Up | KeyCode::BackTab => state.move_up(),
            KeyCode::Down | KeyCode::Tab => state.move_down(),
            KeyCode::Enter => {
                self.launch_config = state.config.clone();
                self.overlay = Overlay::None;
                self.set_status("Launch configuration saved");
            }
            KeyCode::Backspace => {
                state.value_mut().pop();
            }
            KeyCode::Char('u') if ctrl => state.value_mut().clear(),
            KeyCode::Char(character) if !ctrl => state.value_mut().push(character),
            _ => {}
        }
    }
}
