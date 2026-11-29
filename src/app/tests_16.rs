// Debug attach and DAP handshake sequencing.

#[test]
fn java_attach_by_pid_explains_that_jdwp_needs_a_port() {
    let dir = temp_project("java-attach-pid");
    let file = dir.join("src/App.java");
    fs::write(
        &file,
        "class App { public static void main(String[] args) {} }\n",
    )
    .unwrap();
    let mut app = app_with_file(&file);

    app.start_attach("4242");

    assert!(app.debug.session.is_none());
    assert!(
        app.status_message().unwrap_or("").contains("JDWP port"),
        "expected a JDWP prerequisite, got {:?}",
        app.status_message()
    );
    fs::remove_dir_all(&dir).ok();
}

#[cfg(unix)]
#[test]
fn launches_a_late_initialized_adapter_before_configuration() {
    use crate::app::debug::DebugStatus;
    use std::os::unix::fs::PermissionsExt;

    let script_text = r#"#!/bin/sh
seq=100
while IFS= read -r header; do
  [ -z "$header" ] && continue
  len=$(printf '%s' "$header" | tr -dc '0-9')
  IFS= read -r blank
  body=$(dd bs=1 count="$len" 2>/dev/null)
  req=$(printf '%s' "$body" | sed -n 's/.*"seq":\([0-9]*\).*/\1/p')
  cmd=$(printf '%s' "$body" | sed -n 's/.*"command":"\([^"]*\)".*/\1/p')
  case "$cmd" in
    initialize)
      resp="{\"seq\":$seq,\"type\":\"response\",\"request_seq\":$req,\"success\":true,\"command\":\"initialize\",\"body\":{}}"
      seq=$((seq+1))
      printf 'Content-Length: %s\r\n\r\n%s' "${#resp}" "$resp"
      ;;
    launch|attach)
      resp="{\"seq\":$seq,\"type\":\"response\",\"request_seq\":$req,\"success\":true,\"command\":\"$cmd\",\"body\":{}}"
      seq=$((seq+1))
      printf 'Content-Length: %s\r\n\r\n%s' "${#resp}" "$resp"
      ev="{\"seq\":$seq,\"type\":\"event\",\"event\":\"initialized\"}"
      seq=$((seq+1))
      printf 'Content-Length: %s\r\n\r\n%s' "${#ev}" "$ev"
      ;;
    configurationDone)
      resp="{\"seq\":$seq,\"type\":\"response\",\"request_seq\":$req,\"success\":true,\"command\":\"configurationDone\",\"body\":{}}"
      seq=$((seq+1))
      printf 'Content-Length: %s\r\n\r\n%s' "${#resp}" "$resp"
      ev="{\"seq\":$seq,\"type\":\"event\",\"event\":\"stopped\",\"body\":{\"reason\":\"breakpoint\",\"threadId\":1}}"
      seq=$((seq+1))
      printf 'Content-Length: %s\r\n\r\n%s' "${#ev}" "$ev"
      ;;
  esac
done
"#;

    let dir = temp_project("late-initialized");
    let file = dir.join("src/main.rs");
    let script = dir.join("late-adapter");
    fs::write(&script, script_text).unwrap();
    let mut permissions = fs::metadata(&script).unwrap().permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&script, permissions).unwrap();

    let mut app = app_with_file(&file);
    let plan = crate::debug::LaunchPlan {
        adapter: script.to_string_lossy().into_owned(),
        adapter_args: Vec::new(),
        adapter_id: "java".to_string(),
        program: file.clone(),
        label: "late-init mock".to_string(),
        transport: crate::debug::LaunchTransport::Stdio,
        tcp_address: None,
        launch_mode: None,
        env: Vec::new(),
        attach: None,
    };
    app.start_debug_plan(plan, file.clone());

    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline && app.debug.status != DebugStatus::Stopped {
        app.poll_debug();
        std::thread::sleep(Duration::from_millis(10));
    }

    assert_eq!(
        app.debug.status,
        DebugStatus::Stopped,
        "an adapter that sends initialized only during launch should still be configured"
    );
    assert!(app.debug.launched && app.debug.configured);
    fs::remove_dir_all(&dir).ok();
}
