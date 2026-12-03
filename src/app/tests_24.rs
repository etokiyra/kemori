
#[test]
fn crash_recovery_restores_a_dirty_buffer() {
    let dir = temp_project("crash-recovery");
    let file = dir.join("src/main.rs");
    let Some(recovery_path) = crate::recovery::recovery_path(&dir) else {
        return;
    };
    let mut app = app_with_file(&file);
    app.with_doc(|doc| doc.insert_text("// unsaved work\n"));
    app.recovery.last_recovery = Instant::now() - Duration::from_secs(5);
    assert!(app.tick_persistence());
    assert!(recovery_path.is_file(), "a recovery snapshot should be written");

    let mut fresh = App::new(Some(&file)).unwrap();
    assert!(
        fresh.recovery.available.is_some(),
        "the recovery file should be offered on startup"
    );
    assert!(
        fresh
            .welcome_items()
            .iter()
            .any(|item| item.label == "Recover unsaved changes"),
        "the welcome screen should offer recovery"
    );
    fresh.recover_unsaved();
    let doc = fresh.editor.active_document().unwrap();
    assert!(doc.is_dirty());
    assert!(doc.buffer.text().contains("// unsaved work"));
    assert_eq!(
        doc.buffer.path.as_ref().and_then(|path| path.canonicalize().ok()),
        file.canonicalize().ok()
    );

    crate::recovery::Recovery::remove(fresh.workspace.root());
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn autosave_writes_after_an_idle_period() {
    let dir = temp_project("autosave");
    let file = dir.join("src/main.rs");
    let mut app = app_with_file(&file);
    app.settings.autosave = true;
    app.with_doc(|doc| doc.insert_text("// autosaved\n"));
    app.tick_persistence();
    app.recovery.last_edit = Instant::now() - Duration::from_secs(3);
    app.tick_persistence();
    assert!(
        !app.editor.active_document().unwrap().is_dirty(),
        "autosave should clear the dirty flag"
    );
    assert!(fs::read_to_string(&file).unwrap().contains("// autosaved"));
    fs::remove_dir_all(&dir).ok();
}
