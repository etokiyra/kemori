
#[test]
fn javascript_child_debug_session_reaches_a_stop() {
    if crate::language::tools::locate("js-debug-dap").is_none()
        || crate::language::tools::locate("node").is_none()
    {
        eprintln!("skipping JavaScript app debug: js-debug or Node.js is not installed");
        return;
    }
    let dir = temp_project("js-debug-relay");
    let file = dir.join("src/main.js");
    fs::write(
        &file,
        "function main() {\n  const value = 42;\n  console.log(value);\n}\nmain();\n",
    )
    .unwrap();
    let mut app = app_with_file(&file);
    app.editor
        .active_document_mut()
        .unwrap()
        .breakpoints
        .insert(2);
    let plan = match crate::debug::js_plan(&file) {
        Ok(plan) => plan,
        Err(err) => {
            eprintln!("skipping JavaScript app debug: {err}");
            return;
        }
    };
    app.start_debug_plan(plan, file);
    let deadline = Instant::now() + Duration::from_secs(30);
    while Instant::now() < deadline
        && app.debug.status != crate::app::debug::DebugStatus::Stopped
    {
        app.poll_debug();
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(
        app.debug.status,
        crate::app::debug::DebugStatus::Stopped,
        "the child JavaScript session never stopped: {:?}",
        app.panel.debug
    );
    assert!(
        app.debug.parent_session.is_some(),
        "the root DAP connection should stay alive beside the child"
    );
    while Instant::now() < deadline && app.debug.frames.is_empty() {
        app.poll_debug();
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(
        !app.debug.frames.is_empty(),
        "the child session should provide stack frames"
    );
    app.debug_stop();
    fs::remove_dir_all(&dir).ok();
}
