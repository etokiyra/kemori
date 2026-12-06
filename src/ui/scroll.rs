//! Thin, terminal-native scrollbars.
//!
//! A one-column track on the right edge of a surface. The thumb uses the heavy
//! vertical rule so it reads at a glance without painting a background or
//! competing with the content. Callers reserve the final column before drawing
//! their content.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use crate::ui::theme;

/// Draw a vertical scrollbar over the last column of `area`.
///
/// `offset` is the first visible row, `total` the number of rows in the
/// surface, and `visible` the number of rows the surface can show. Nothing is
/// drawn when the content fits.
pub fn vertical(frame: &mut Frame, area: Rect, offset: usize, total: usize, visible: usize) {
    if area.width == 0 || area.height == 0 || visible == 0 || total <= visible {
        return;
    }
    let height = area.height as usize;
    let thumb = ((visible * height) / total).max(1).min(height);
    let max_offset = total.saturating_sub(visible);
    let max_start = height.saturating_sub(thumb);
    let start = (offset.min(max_offset) * max_start)
        .checked_div(max_offset)
        .unwrap_or(0);

    let lines: Vec<Line> = (0..height)
        .map(|row| {
            let in_thumb = row >= start && row < start + thumb;
            let (glyph, style) = if in_thumb {
                ("┃", theme::muted())
            } else {
                ("│", theme::dim())
            };
            Line::from(Span::styled(glyph, style))
        })
        .collect();

    frame.render_widget(
        Paragraph::new(lines),
        Rect {
            x: area.x + area.width - 1,
            y: area.y,
            width: 1,
            height: area.height,
        },
    );
}

/// The width left for content once a scrollbar is reserved.
pub fn content_width(area: Rect, total: usize, visible: usize) -> u16 {
    if total > visible && area.width > 1 {
        area.width - 1
    } else {
        area.width
    }
}
