#[test]
fn mouse_clicks_switch_tabs() {
    use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};

    let dir = temp_project("mouse-tabs");
    let first = dir.join("src/main.rs");
    let second = dir.join("src/lib.rs");
    fs::write(&second, "pub fn second() {}\n").unwrap();
    let mut app = app_with_file(&first);
    app.open_path(second);

    let backend = ratatui::backend::TestBackend::new(120, 30);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| crate::ui::render(frame, &mut app))
        .unwrap();

    let (rect, index) = app.hits.tab_hits.first().copied().expect("tab hit");
    let click = MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: rect.x + 1,
        row: rect.y,
        modifiers: KeyModifiers::NONE,
    };
    assert!(app.handle_mouse(click));
    assert_eq!(app.editor.active_index(), index);
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn mouse_clicks_switch_panel_tabs() {
    use crate::app::panel::PanelTab;
    use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};

    let dir = temp_project("mouse-panel-tabs");
    let file = dir.join("src/main.rs");
    let mut app = app_with_file(&file);
    app.execute_command(ids::PANEL_PROBLEMS);

    let backend = ratatui::backend::TestBackend::new(120, 30);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| crate::ui::render(frame, &mut app))
        .unwrap();

    let (rect, tab) = app
        .hits
        .panel_tab_hits
        .iter()
        .find(|(_, tab)| *tab == PanelTab::Terminal)
        .copied()
        .expect("terminal tab hit");
    let click = MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: rect.x + 1,
        row: rect.y,
        modifiers: KeyModifiers::NONE,
    };
    assert!(app.handle_mouse(click));
    assert_eq!(app.panel.tab, tab);
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn mouse_click_in_the_gutter_toggles_a_breakpoint() {
    use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};

    let dir = temp_project("mouse-gutter");
    let file = dir.join("src/main.rs");
    let mut app = app_with_file(&file);

    let backend = ratatui::backend::TestBackend::new(100, 24);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| crate::ui::render(frame, &mut app))
        .unwrap();

    let gutter = app.hits.gutter_hit.expect("gutter hit");
    let click = MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: gutter.x,
        row: gutter.y + 1,
        modifiers: KeyModifiers::NONE,
    };
    assert!(app.handle_mouse(click));
    assert!(
        app.editor.active_document().unwrap().has_breakpoint(0),
        "the first line should have a breakpoint"
    );
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn the_mouse_wheel_scrolls_without_moving_the_cursor() {
    use crossterm::event::{MouseEvent, MouseEventKind};

    let dir = temp_project("mouse-wheel");
    let file = dir.join("src/long.rs");
    let body: String = (1..=200)
        .map(|line| format!("fn line_{line}() -> usize {{ {line} }}\n"))
        .collect();
    fs::write(&file, body).unwrap();
    let mut app = app_with_file(&file);

    let backend = ratatui::backend::TestBackend::new(100, 24);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| crate::ui::render(frame, &mut app))
        .unwrap();

    let before = app.editor.active_document().unwrap().cursor.row;
    let scroll = MouseEvent {
        kind: MouseEventKind::ScrollDown,
        column: 50,
        row: 10,
        modifiers: KeyModifiers::NONE,
    };
    assert!(app.handle_mouse(scroll));
    let doc = app.editor.active_document().unwrap();
    assert!(doc.scroll_top > 0, "the viewport should scroll");
    assert_eq!(doc.cursor.row, before, "the cursor should not move");
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn mouse_click_on_the_panel_close_button_hides_it() {
    use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};

    let dir = temp_project("mouse-panel-close");
    let file = dir.join("src/main.rs");
    let mut app = app_with_file(&file);
    app.execute_command(ids::PANEL_PROBLEMS);

    let backend = ratatui::backend::TestBackend::new(120, 30);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| crate::ui::render(frame, &mut app))
        .unwrap();

    let close = app.hits.panel_close_hit.expect("close hit");
    let click = MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: close.x,
        row: close.y,
        modifiers: KeyModifiers::NONE,
    };
    assert!(app.handle_mouse(click));
    assert!(!app.panel.open);
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn mouse_click_on_the_status_position_opens_go_to_line() {
    use crate::app::mouse::StatusAction;
    use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};

    let dir = temp_project("mouse-status");
    let file = dir.join("src/main.rs");
    let mut app = app_with_file(&file);

    let backend = ratatui::backend::TestBackend::new(120, 30);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| crate::ui::render(frame, &mut app))
        .unwrap();

    let (rect, _) = app
        .hits
        .status_hits
        .iter()
        .find(|(_, action)| *action == StatusAction::Position)
        .copied()
        .expect("position hit");
    let click = MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: rect.x + 1,
        row: rect.y,
        modifiers: KeyModifiers::NONE,
    };
    assert!(app.handle_mouse(click));
    assert!(
        matches!(app.overlay, Overlay::Prompt(_)),
        "the status position should open go-to-line"
    );
    fs::remove_dir_all(&dir).ok();
}
