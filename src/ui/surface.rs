//! Shared surfaces for pages and popovers.
//!
//! Kemori has two overlay shapes. A **page** fills the body area, keeps the
//! top bar and statusline visible, and owns the keyboard until it closes. A
//! **popover** is a small anchored card for a quick choice. Both use the same
//! border, panel surface, title and footer vocabulary so the app reads as one
//! system rather than a pile of unrelated dialogs.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Clear, Paragraph};

use crate::ui::{centered, theme};

/// A drawn surface and the rectangle available for its content.
pub struct Surface {
    pub rect: Rect,
    pub inner: Rect,
}

/// A page filling the body area completely, so no sliver of the editor or
/// navigator shows around it.
pub fn page(frame: &mut Frame, area: Rect, title: &str) -> Surface {
    draw(frame, area, title)
}

/// A popover centred in `area`, clamped so it never touches the edges.
pub fn popover(frame: &mut Frame, area: Rect, width: u16, height: u16, title: &str) -> Surface {
    let width = width.min(area.width.saturating_sub(2)).max(1);
    let height = height.min(area.height.saturating_sub(2)).max(1);
    draw(frame, centered(area, width, height), title)
}

/// A popover anchored near a screen position, flipped above when it would
/// overflow the bottom. Used for hover, completion and signature help.
pub fn anchored(
    frame: &mut Frame,
    area: Rect,
    anchor: Option<(u16, u16)>,
    width: u16,
    height: u16,
    title: &str,
) -> Surface {
    let width = width.min(area.width.saturating_sub(2)).max(1);
    let height = height.min(area.height.saturating_sub(2)).max(1);
    let (anchor_x, anchor_y) = anchor.unwrap_or((area.x, area.y));
    let x = anchor_x
        .min(area.x + area.width.saturating_sub(width))
        .max(area.x);
    let below = anchor_y.saturating_add(1);
    let y = if below + height <= area.y + area.height {
        below
    } else {
        anchor_y.saturating_sub(height).max(area.y)
    };
    draw(
        frame,
        Rect {
            x,
            y,
            width,
            height,
        },
        title,
    )
}

fn draw(frame: &mut Frame, rect: Rect, title: &str) -> Surface {
    frame.render_widget(Clear, rect);
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(theme::accent())
        .style(Style::default().bg(theme::panel_bg()))
        .title(title_line(title));
    let inner = block.inner(rect);
    frame.render_widget(block, rect);
    Surface { rect, inner }
}

/// A page or popover title: no decorative stars, just a quiet accent label.
pub fn title_line(title: &str) -> Line<'static> {
    Line::from(Span::styled(format!(" {title} "), theme::accent_bold()))
}

/// A responsive footer of `(key, action)` hints.
///
/// The last hint is the escape hatch and is always kept; earlier hints are
/// added while they fit. A narrow terminal therefore reads
/// `↑↓ move · Esc close` instead of a clipped wall of keys.
pub fn footer(frame: &mut Frame, rect: Rect, hints: &[(&str, &str)]) {
    if rect.height == 0 || rect.width == 0 {
        return;
    }
    frame.render_widget(
        Paragraph::new(hints_line(hints, rect.width as usize))
            .style(Style::default().bg(theme::panel_bg())),
        rect,
    );
}

/// Build a footer line for a given width.
pub fn hints_line(hints: &[(&str, &str)], width: usize) -> Line<'static> {
    let mut spans = hint_spans(hints, width);
    let used: usize = spans.iter().map(|span| span.content.chars().count()).sum();
    if used < width {
        spans.push(Span::styled(
            " ".repeat(width - used),
            Style::default().bg(theme::panel_bg()),
        ));
    }
    Line::from(spans)
}

/// Build just the hint spans, without padding. Useful for a border title.
pub fn hint_spans(hints: &[(&str, &str)], width: usize) -> Vec<Span<'static>> {
    if hints.is_empty() || width < 6 {
        return Vec::new();
    }

    let piece = |key: &str, action: &str| 1 + key.chars().count() + 1 + action.chars().count() + 1;
    let mut chosen: Vec<usize> = Vec::new();
    let mut used = 1;
    let last = hints.len() - 1;
    let last_len = piece(hints[last].0, hints[last].1);
    if last_len + used <= width {
        used += last_len;
        chosen.push(last);
    }
    for (index, hint) in hints.iter().enumerate().take(last) {
        let len = piece(hint.0, hint.1) + 3;
        if used + len > width {
            break;
        }
        used += len;
        chosen.push(index);
    }
    chosen.sort_unstable();

    let mut spans: Vec<Span> = vec![Span::styled(" ", Style::default().bg(theme::panel_bg()))];
    for (position, index) in chosen.iter().enumerate() {
        if position > 0 {
            spans.push(Span::styled(" · ", theme::dim().bg(theme::panel_bg())));
        }
        spans.push(Span::styled(
            hints[*index].0.to_string(),
            theme::accent().bg(theme::panel_bg()),
        ));
        spans.push(Span::styled(
            format!(" {}", hints[*index].1),
            theme::muted().bg(theme::panel_bg()),
        ));
    }
    spans.push(Span::styled(" ", Style::default().bg(theme::panel_bg())));
    spans
}
