
#[test]
fn jump_history_restores_file_cursor_and_selection() {
    let dir = temp_project("jump-history");
    let first = dir.join("src/main.rs");
    let second = dir.join("src/lib.rs");
    fs::write(&second, "pub fn lib() {\n    let x = 1;\n}\n").unwrap();
    let mut app = app_with_file(&first);
    {
        let doc = app.editor.active_document_mut().unwrap();
        doc.move_to(Position::new(1, 3));
        doc.selection = Some(Selection::new(Position::new(0, 0)));
    }

    app.reveal(second.clone(), Position::new(1, 2));
    assert_eq!(
        app.editor.active_document().and_then(|doc| doc.buffer.path.as_deref()),
        Some(second.as_path())
    );
    assert_eq!(
        app.editor.active_document().unwrap().clamped_cursor(),
        Position::new(1, 2)
    );

    app.handle_key(KeyEvent::new(KeyCode::Left, KeyModifiers::ALT));
    let doc = app.editor.active_document().unwrap();
    assert_eq!(doc.buffer.path.as_deref(), Some(first.as_path()));
    assert_eq!(doc.clamped_cursor(), Position::new(1, 3));
    assert_eq!(doc.selection, Some(Selection::new(Position::new(0, 0))));

    app.handle_key(KeyEvent::new(KeyCode::Right, KeyModifiers::ALT));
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

#[test]
fn breadcrumbs_show_the_path_and_enclosing_symbol() {
    let dir = temp_project("breadcrumbs");
    let file = dir.join("src/main.rs");
    let mut app = app_with_file(&file);
    let crumbs = app.active_breadcrumbs();
    assert!(crumbs.iter().any(|crumb| crumb == "main.rs"), "{crumbs:?}");
    assert!(crumbs.iter().any(|crumb| crumb == "main"), "{crumbs:?}");
    assert_eq!(crumbs.last().map(String::as_str), Some("main"));

    // Moving into the function keeps the function crumb.
    app.editor
        .active_document_mut()
        .unwrap()
        .move_to(Position::new(1, 4));
    let crumbs = app.active_breadcrumbs();
    assert_eq!(crumbs.last().map(String::as_str), Some("main"));

    fs::remove_dir_all(&dir).ok();
}

#[test]
fn outline_follows_the_cursor_and_toggles() {
    let dir = temp_project("outline-panel");
    let file = dir.join("src/main.rs");
    fs::write(
        &file,
        "fn first() {}\n\nfn second() {\n    let value = 1;\n}\n",
    )
    .unwrap();
    let mut app = app_with_file(&file);
    let outline = app.active_outline();
    assert!(outline.iter().any(|entry| entry.name == "first"));
    assert!(outline.iter().any(|entry| entry.name == "second"));
    assert!(
        outline
            .iter()
            .find(|entry| entry.current)
            .is_some_and(|entry| entry.name == "first")
    );

    app.editor
        .active_document_mut()
        .unwrap()
        .move_to(Position::new(2, 4));
    let outline = app.active_outline();
    assert!(
        outline
            .iter()
            .find(|entry| entry.current)
            .is_some_and(|entry| entry.name == "second"),
        "the outline should follow the cursor into the next symbol"
    );

    assert!(app.outline_visible);
    app.execute_command(ids::TOGGLE_OUTLINE);
    assert!(!app.outline_visible);
    app.execute_command(ids::TOGGLE_OUTLINE);
    assert!(app.outline_visible);

    fs::remove_dir_all(&dir).ok();
}
