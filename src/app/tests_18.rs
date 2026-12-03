#[test]
fn captures_and_restores_split_focus_and_closed_tabs() {
    let dir = temp_project("session-split");
    let a = dir.join("src/main.rs");
    let b = dir.join("src/lib.rs");
    let c = dir.join("src/util.rs");
    fs::write(&b, "pub fn lib() {}\n").unwrap();
    fs::write(&c, "pub fn util() {}\n").unwrap();

    let mut app = app_with_file(&a);
    app.open_path(b.clone());
    app.open_path(c.clone());
    app.editor
        .active_document_mut()
        .unwrap()
        .move_to(Position::new(0, 2));
    app.execute_command(ids::CLOSE_TAB);
    app.toggle_split();
    app.focus_other_pane();
    assert!(app.split);
    assert_eq!(app.focus_pane, Pane::Secondary);

    let session = app.capture_session();
    let (left, right) = (session.pane_left, session.pane_right);
    assert!(session.split);
    assert!(session.focus_secondary);
    assert!(right.is_some());
    assert_eq!(session.closed_tabs, vec![(c.clone(), (0, 2))]);

    let mut fresh = App::new(Some(&dir)).unwrap();
    fresh.restore_session(session);
    assert_eq!(fresh.editor.len(), 2);
    assert!(fresh.split);
    assert_eq!(fresh.pane_left, left);
    assert_eq!(fresh.pane_right, right);
    assert_eq!(fresh.focus_pane, Pane::Secondary);
    assert_eq!(fresh.editor.active_index(), right.unwrap());

    fresh.reopen_closed_tab();
    let doc = fresh.editor.active_document().unwrap();
    assert_eq!(doc.buffer.path.as_deref(), Some(c.as_path()));
    assert_eq!(doc.clamped_cursor(), Position::new(0, 2));
    assert!(fresh.split, "reopening keeps the split layout");

    fs::remove_dir_all(&dir).ok();
}
