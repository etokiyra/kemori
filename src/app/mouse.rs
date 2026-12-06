//! Mouse handling for the editor body and the surrounding chrome.
//!
//! The wheel scrolls the viewport without moving the cursor; a click places it
//! and a drag selects. Clicks also land on tabs, tree rows, panel tabs, the
//! gutter and the resize borders, so the visible controls behave like controls.

use ratatui::layout::Rect;

use super::*;
use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};

/// What a drag on a border is resizing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DragKind {
    Navigator,
    Panel,
}

/// The visible file-tree rows, for mapping a click to an entry.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TreeHit {
    pub rect: Rect,
    pub start: usize,
}

/// A clickable segment of the statusline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StatusAction {
    Language,
    Problems,
    Position,
}

/// Rectangles recorded by the renderer for the next mouse event.
#[derive(Default)]
pub(crate) struct UiHits {
    pub tab_hits: Vec<(Rect, usize)>,
    pub panel_tab_hits: Vec<(Rect, crate::app::panel::PanelTab)>,
    pub tree_hit: Option<TreeHit>,
    pub gutter_hit: Option<Rect>,
    pub nav_border: Option<Rect>,
    pub panel_border: Option<Rect>,
    pub panel_close_hit: Option<Rect>,
    pub status_y: u16,
    pub drag: Option<DragKind>,
    pub status_hits: Vec<(Rect, StatusAction)>,
}

impl App {
    /// Apply one mouse event. Returns whether the frame needs a redraw.
    pub(super) fn handle_mouse(&mut self, mouse: MouseEvent) -> bool {
        match mouse.kind {
            MouseEventKind::ScrollUp => {
                if self.overlay.is_none() {
                    self.with_doc(|doc| doc.scroll_view(-3));
                }
                true
            }
            MouseEventKind::ScrollDown => {
                if self.overlay.is_none() {
                    self.with_doc(|doc| doc.scroll_view(3));
                }
                true
            }
            MouseEventKind::Down(MouseButton::Left) => self.mouse_down(mouse),
            MouseEventKind::Drag(MouseButton::Left) => self.mouse_drag(mouse),
            MouseEventKind::Up(MouseButton::Left) => {
                self.mouse_drag_anchor = None;
                self.hits.drag = None;
                false
            }
            _ => false,
        }
    }

    fn mouse_down(&mut self, mouse: MouseEvent) -> bool {
        let point = (mouse.column, mouse.row);

        if self
            .hits
            .panel_close_hit
            .is_some_and(|rect| contains(rect, point))
        {
            self.panel.open = false;
            self.focus = Focus::Editor;
            return true;
        }
        if let Some((_, action)) = self
            .hits
            .status_hits
            .iter()
            .find(|(rect, _)| contains(*rect, point))
            .copied()
        {
            match action {
                StatusAction::Language => self.execute_command(ids::SET_LANGUAGE),
                StatusAction::Problems => self.show_panel(panel::PanelTab::Problems),
                StatusAction::Position => self.execute_command(ids::GOTO_LINE),
            }
            return true;
        }
        if let Some((_, tab)) = self
            .hits
            .panel_tab_hits
            .iter()
            .find(|(rect, _)| contains(*rect, point))
            .copied()
        {
            self.panel.tab = tab;
            self.panel.open = true;
            self.focus = Focus::Panel;
            return true;
        }
        if self
            .hits
            .nav_border
            .is_some_and(|rect| contains(rect, point))
        {
            self.hits.drag = Some(DragKind::Navigator);
            return true;
        }
        if self
            .hits
            .panel_border
            .is_some_and(|rect| contains(rect, point))
        {
            self.hits.drag = Some(DragKind::Panel);
            return true;
        }
        if let Some((_, index)) = self
            .hits
            .tab_hits
            .iter()
            .find(|(rect, _)| contains(*rect, point))
            .copied()
        {
            self.editor.set_active(index);
            self.focus = Focus::Editor;
            return true;
        }
        if let Some(hit) = self.hits.tree_hit
            && contains(hit.rect, point)
        {
            let row = (mouse.row - hit.rect.y) as usize + hit.start;
            self.workspace.tree.select_index(row);
            self.focus = Focus::FileTree;
            if let Some(path) = self.workspace.tree.activate_selected() {
                self.open_path(path);
            }
            return true;
        }
        if self
            .hits
            .gutter_hit
            .is_some_and(|rect| contains(rect, point))
        {
            if let Some(pos) = self.mouse_position(mouse) {
                self.with_doc(|doc| doc.move_to(pos));
                self.execute_command(ids::TOGGLE_BREAKPOINT);
            }
            self.focus = Focus::Editor;
            return true;
        }
        let Some(pos) = self.mouse_position(mouse) else {
            return false;
        };
        self.mouse_drag_anchor = Some(pos);
        self.with_doc(|doc| {
            doc.selection = None;
            doc.move_to(pos);
        });
        self.focus = Focus::Editor;
        true
    }

    fn mouse_drag(&mut self, mouse: MouseEvent) -> bool {
        match self.hits.drag {
            Some(DragKind::Navigator) => {
                self.nav_width = mouse.column.clamp(20, 40);
                return true;
            }
            Some(DragKind::Panel) => {
                let height = self.hits.status_y.saturating_sub(mouse.row).max(3);
                self.panel.height = height.clamp(3, 40);
                return true;
            }
            None => {}
        }

        let (Some(anchor), Some(pos)) = (self.mouse_drag_anchor, self.mouse_position(mouse)) else {
            return false;
        };
        self.with_doc(|doc| {
            doc.selection = Some(Selection::new(anchor));
            doc.cursor = pos;
        });
        true
    }

    /// Map a screen cell inside the editor body to a document position.
    fn mouse_position(&self, mouse: MouseEvent) -> Option<Position> {
        let rect = self.editor_body_rect?;
        if mouse.column < rect.x
            || mouse.column >= rect.x + rect.width
            || mouse.row <= rect.y
            || mouse.row >= rect.y + rect.height
        {
            return None;
        }
        let doc = self.editor.active_document()?;
        let total_lines = doc.buffer.len_lines();
        let number_width = if self.show_line_numbers {
            total_lines.max(1).to_string().len()
        } else {
            0
        };
        let gutter = number_width + 3;
        let row = (mouse.row as usize)
            .saturating_sub(rect.y as usize + 1)
            .saturating_add(doc.scroll_top)
            .min(total_lines.saturating_sub(1));
        let col = (mouse.column as usize)
            .saturating_sub(rect.x as usize + gutter)
            .saturating_add(doc.scroll_left);
        Some(Position::new(row, col))
    }
}

fn contains(rect: Rect, point: (u16, u16)) -> bool {
    point.0 >= rect.x
        && point.0 < rect.x + rect.width
        && point.1 >= rect.y
        && point.1 < rect.y + rect.height
}
