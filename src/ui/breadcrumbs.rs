//! A quiet path-and-symbol strip above the editor.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use crate::ui::theme;

/// Render workspace path components, the enclosing symbol and an unsaved mark.
pub fn render(frame: &mut Frame, area: Rect, crumbs: &[String], dirty: bool) {
    if area.height == 0 || area.width == 0 {
        return;
    }
    let mut spans = vec![Span::styled(" ", theme::text())];
    let last = crumbs.len().saturating_sub(1);
    for (index, crumb) in crumbs.iter().enumerate() {
        if index > 0 {
            spans.push(Span::styled(" › ", theme::dim()));
        }
        let style = if index == last {
            theme::bright_bold()
        } else {
            theme::muted()
        };
        spans.push(Span::styled(crumb.clone(), style));
    }
    if dirty {
        spans.push(Span::styled(" ●", theme::star()));
    }
    frame.render_widget(Paragraph::new(Line::from(spans)), area);
}
