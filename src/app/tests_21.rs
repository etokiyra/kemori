
#[test]
fn primary_global_chords_dispatch_to_their_actions() {
    let dir = temp_project("key-chords");
    let file = dir.join("src/main.rs");
    let mut app = app_with_file(&file);

    app.handle_key(KeyEvent::new(
        KeyCode::Char('P'),
        KeyModifiers::CONTROL,
    ));
    assert!(
        matches!(&app.overlay, Overlay::Picker(picker) if picker.title == "Command Palette"),
        "Ctrl+Shift+P should open the command palette"
    );
    app.overlay = Overlay::None;

    app.handle_key(KeyEvent::new(KeyCode::Char('b'), KeyModifiers::CONTROL));
    assert_eq!(
        app.focus,
        Focus::FileTree,
        "Ctrl+B should focus the file tree"
    );
    app.focus = Focus::Editor;

    app.handle_key(KeyEvent::new(KeyCode::Char('j'), KeyModifiers::CONTROL));
    assert!(app.panel.open, "Ctrl+J should open the bottom panel");
    app.panel.open = false;
    app.focus = Focus::Editor;

    app.handle_key(KeyEvent::new(KeyCode::F(1), KeyModifiers::NONE));
    assert!(
        matches!(app.overlay, Overlay::Help(_)),
        "F1 should open the keymap"
    );
    app.overlay = Overlay::None;

    app.handle_key(KeyEvent::new(KeyCode::Char('k'), KeyModifiers::CONTROL));
    app.handle_key(KeyEvent::new(KeyCode::Char('z'), KeyModifiers::NONE));
    assert!(
        !app.editor.active_document().unwrap().folded.is_empty(),
        "Ctrl+K z should fold the block at the cursor"
    );

    app.with_doc(|doc| doc.insert_text(" "));
    assert!(app.editor.active_document().unwrap().is_dirty());
    app.handle_key(KeyEvent::new(KeyCode::Char('s'), KeyModifiers::CONTROL));
    assert!(
        !app.editor.active_document().unwrap().is_dirty(),
        "Ctrl+S should save"
    );

    fs::remove_dir_all(&dir).ok();
}
