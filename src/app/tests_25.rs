
#[test]
fn launch_config_editor_persists_overrides() {
    let dir = temp_project("launch-config");
    let file = dir.join("src/main.rs");
    let mut app = app_with_file(&file);
    app.execute_command(ids::DEBUG_CONFIG);
    assert!(matches!(app.overlay, Overlay::LaunchConfig(_)));

    for ch in "bin/app".chars() {
        app.handle_key(KeyEvent::new(KeyCode::Char(ch), KeyModifiers::NONE));
    }
    app.handle_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE));
    for ch in "--flag value".chars() {
        app.handle_key(KeyEvent::new(KeyCode::Char(ch), KeyModifiers::NONE));
    }
    app.handle_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE));
    for ch in "sub".chars() {
        app.handle_key(KeyEvent::new(KeyCode::Char(ch), KeyModifiers::NONE));
    }
    app.handle_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE));
    for ch in "A=1".chars() {
        app.handle_key(KeyEvent::new(KeyCode::Char(ch), KeyModifiers::NONE));
    }
    app.handle_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
    assert!(app.overlay.is_none());
    assert_eq!(app.launch_config.program, "bin/app");
    assert_eq!(app.launch_config.arguments, "--flag value");
    assert_eq!(app.launch_config.cwd, "sub");
    assert_eq!(app.launch_config.environment, "A=1");

    let session = app.capture_session();
    assert_eq!(session.launch_program, "bin/app");
    let mut fresh = App::new(Some(&dir)).unwrap();
    fresh.restore_session(session);
    assert_eq!(fresh.launch_config.program, "bin/app");
    assert_eq!(fresh.launch_config.arguments, "--flag value");

    fs::remove_dir_all(&dir).ok();
}

#[test]
fn docked_debug_panel_selects_and_opens_stack_frames() {
    let dir = temp_project("debug-dock");
    let first = dir.join("src/main.rs");
    let second = dir.join("src/lib.rs");
    fs::write(&second, "pub fn lib() {\n    let x = 1;\n}\n").unwrap();
    let mut app = app_with_file(&first);
    app.debug.status = crate::app::debug::DebugStatus::Stopped;
    app.debug.frames = vec![
        crate::debug::StackFrame {
            id: 1,
            name: "main".to_string(),
            path: Some(first.clone()),
            line: 1,
            column: 1,
        },
        crate::debug::StackFrame {
            id: 2,
            name: "lib".to_string(),
            path: Some(second.clone()),
            line: 2,
            column: 3,
        },
    ];
    app.panel.open = true;
    app.panel.tab = crate::app::panel::PanelTab::Debug;
    app.panel.debug_frame_selected = 0;
    app.focus = Focus::Panel;

    app.handle_panel_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE));
    assert_eq!(app.panel.debug_frame_selected, 1);
    app.handle_panel_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
    assert_eq!(
        app.editor.active_document().and_then(|doc| doc.buffer.path.as_deref()),
        Some(second.as_path())
    );
    assert_eq!(
        app.editor.active_document().unwrap().clamped_cursor(),
        Position::new(1, 2)
    );

    fs::remove_dir_all(&dir).ok();
}
