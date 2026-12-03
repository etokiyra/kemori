
#[test]
fn multi_root_workspace_unifies_tree_search_problems_and_session() {
    let dir = temp_project("multi-root-workspace");
    let name = dir.file_name().unwrap().to_string_lossy().to_string();
    let extra = dir.with_file_name(format!("{name}-extra"));
    let _ = fs::remove_dir_all(&extra);
    fs::create_dir_all(extra.join("src")).unwrap();
    let extra_file = extra.join("src/extra.rs");
    fs::write(&extra_file, "fn extra() {\n    // needle\n").unwrap();

    let primary = dir.join("src/main.rs");
    let mut app = app_with_file(&primary);
    app.add_workspace_root(extra.clone());

    assert_eq!(app.workspace.roots().len(), 2);
    assert!(
        app.workspace
            .tree
            .entries()
            .iter()
            .any(|entry| entry.path == extra),
        "the extra folder should be a tree row"
    );
    app.workspace
        .tree
        .set_expanded(&[extra.clone(), extra.join("src")]);
    assert!(
        app.workspace
            .tree
            .entries()
            .iter()
            .any(|entry| entry.path == extra_file),
        "files in the extra folder should be visible"
    );

    app.open_quick_open();
    let Overlay::Picker(picker) = &app.overlay else {
        panic!("quick open did not open");
    };
    let offered = (0..picker.filtered.len()).any(|index| {
        picker.item(index).is_some_and(|item| {
            matches!(&item.action, PickerAction::OpenPath(path) if path == &extra_file)
        })
    });
    assert!(offered, "quick open should include files from every root");
    app.overlay = Overlay::None;

    let matches = crate::search::search_roots(
        &app.workspace.roots(),
        "needle",
        &crate::search::SearchOptions::default(),
        None,
        100,
    )
    .unwrap();
    assert!(
        matches.iter().any(|entry| entry.path == extra_file),
        "project search should include every root"
    );

    app.execute_command(ids::PANEL_PROBLEMS);
    let deadline = Instant::now() + Duration::from_secs(15);
    while app.pending_project_diagnostics.is_some() && Instant::now() < deadline {
        app.pump_background(Duration::from_millis(20));
    }
    assert!(
        app.panel
            .workspace_problems
            .iter()
            .any(|problem| problem.path == extra_file),
        "the problems scan should include every root"
    );

    let session = app.capture_session();
    assert!(session.roots.contains(&extra));
    let mut restored = App::new(Some(&primary)).unwrap();
    restored.restore_session(session);
    assert_eq!(restored.workspace.roots().len(), 2);
    assert!(
        restored
            .workspace
            .tree
            .entries()
            .iter()
            .any(|entry| entry.path == extra),
        "restoring a session should restore its roots"
    );
    restored.remove_workspace_root(&extra);
    assert_eq!(restored.workspace.roots().len(), 1);

    fs::remove_dir_all(&dir).ok();
    fs::remove_dir_all(&extra).ok();
}
