//! The document bar: tabs when several files are open, a breadcrumb when one
//! is. Keeping this adaptive means the active path appears exactly once.

use ratatui::Frame;
use ratatui::layout::Rect;

use crate::app::App;
use crate::ui::{breadcrumbs, tabs};

/// Draw the document bar for the active editor.
pub fn render(frame: &mut Frame, area: Rect, app: &mut App) {
    if app.editor.is_empty() || area.height == 0 {
        return;
    }

    if app.editor.len() > 1 || app.split {
        app.hits.tab_hits = tabs::render(frame, area, &app.editor);
    } else {
        app.hits.tab_hits.clear();
        let dirty = app
            .editor
            .active_document()
            .is_some_and(|document| document.is_dirty());
        let crumbs = app.active_breadcrumbs();
        breadcrumbs::render(frame, area, &crumbs, dirty);
    }
}
