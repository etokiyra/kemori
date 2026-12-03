//! Live debug-adapter matrix.
//!
//! Every test is `#[ignore]`d and skips when its runtime or adapter is absent,
//! mirroring `optional_servers.rs`. When a tool is present, the test starts the
//! real adapter through the same `LaunchPlan` the app uses, sets a breakpoint,
//! launches the program, waits for `stopped`, and asks for stack/scopes.
//!
//! ```sh
//! cargo test --test optional_debug -- --ignored --test-threads=1 --nocapture
//! ```

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use kemori::debug::{
    Breakpoint, DebugEvent, DebugSession, LaunchPlan, LaunchTransport, parse_scopes,
    parse_stack_frames, parse_variables, plan_for,
};
use kemori::language::LanguageId;
use kemori::language::tools::{Tool, ToolRegistry, locate};
use kemori::process::wait_captured;
use serde_json::Value;

fn temp_root(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("kemori-debug-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("temp root");
    root
}

fn available(tool: Tool) -> bool {
    ToolRegistry::discover().available(tool)
}

fn skip(what: &str) -> Option<LaunchPlan> {
    eprintln!("skipping {what}: prerequisite not available");
    None
}

fn plan_or_skip(language: LanguageId, path: &Path, root: &Path) -> Option<LaunchPlan> {
    match plan_for(language, path, root) {
        Ok(plan) => Some(plan),
        Err(err) => skip(&format!("{language:?} debug adapter ({err})")),
    }
}

fn run_command(program: &str, args: &[&str], cwd: &Path) -> Result<(), String> {
    let mut child = Command::new(program)
        .args(args)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|err| format!("could not run {program}: {err}"))?;
    let captured = wait_captured(&mut child, Duration::from_secs(180), 1024 * 1024)
        .map_err(|err| format!("{program} did not finish: {err}"))?;
    if captured
        .status
        .map(|status| status.success())
        .unwrap_or(false)
    {
        Ok(())
    } else {
        Err(format!(
            "{program} failed: {}",
            String::from_utf8_lossy(&captured.stderr).trim()
        ))
    }
}

fn start_session(plan: &LaunchPlan, root: &Path) -> Result<DebugSession, String> {
    match plan.transport {
        LaunchTransport::Stdio => {
            DebugSession::start_with_env(&plan.adapter, &plan.adapter_args, root, &plan.env)
        }
        LaunchTransport::Tcp => match plan.tcp_address.as_deref() {
            Some(address) => DebugSession::start_tcp_at_with_env(
                &plan.adapter,
                &plan.adapter_args,
                root,
                Some(address),
                &plan.env,
            ),
            None => {
                DebugSession::start_tcp_with_env(&plan.adapter, &plan.adapter_args, root, &plan.env)
            }
        },
        LaunchTransport::TcpConnect => {
            Err("attach-only plans are outside this launch matrix".to_string())
        }
    }
}

fn wait_response(
    session: &mut DebugSession,
    command: &str,
    seq: i64,
    deadline: Instant,
) -> Result<serde_json::Value, String> {
    loop {
        for event in session.poll() {
            match event {
                DebugEvent::Response {
                    seq: got,
                    command: got_command,
                    success,
                    body,
                    message,
                } if got == seq && got_command == command => {
                    return if success {
                        Ok(body)
                    } else {
                        Err(format!(
                            "{command} failed: {}",
                            message.unwrap_or_else(|| "adapter error".to_string())
                        ))
                    };
                }
                DebugEvent::Failed(message) => return Err(message),
                _ => {}
            }
        }
        if Instant::now() >= deadline {
            return Err(format!("adapter never answered {command}"));
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn drive_launch(
    plan: LaunchPlan,
    root: &Path,
    source: &Path,
    breakpoint: usize,
) -> Result<(), String> {
    let label = plan.label.clone();
    let mut session = start_session(&plan, root)?;
    session.initialize(&plan.adapter_id)?;

    let deadline = Instant::now() + Duration::from_secs(60);
    let mut launched = false;
    let mut configured = false;
    loop {
        for event in session.poll() {
            match event {
                DebugEvent::Ready if !launched => {
                    if plan.adapter_id == "php" {
                        session.launch_php(&plan.program, root)?;
                    } else {
                        session.launch(&plan.program, root, plan.launch_mode)?;
                    }
                    launched = true;
                }
                DebugEvent::Initialized if !configured => {
                    session.set_breakpoints(
                        source,
                        &[Breakpoint {
                            line: breakpoint,
                            condition: None,
                            log_message: None,
                        }],
                    )?;
                    session.configuration_done()?;
                    configured = true;
                }
                DebugEvent::Failed(message) => return Err(message),
                DebugEvent::Exited(code) => {
                    return Err(format!("{label} exited before configuration: {code:?}"));
                }
                DebugEvent::Terminated => {
                    return Err(format!("{label} terminated before configuration"));
                }
                _ => {}
            }
        }
        if launched && configured {
            break;
        }
        if Instant::now() >= deadline {
            return Err(format!(
                "{label} did not initialize (launched={launched}, configured={configured}, stderr: {})",
                session.last_stderr()
            ));
        }
        std::thread::sleep(Duration::from_millis(20));
    }

    let mut root: Option<DebugSession> = None;
    let mut child_launch: Option<Value> = None;
    let mut child_ready = false;
    let mut child_initialized = false;
    let mut child_configured = true;

    let deadline = Instant::now() + Duration::from_secs(60);
    let thread = 'stopped: loop {
        for event in session.poll() {
            match event {
                DebugEvent::Stopped { thread_id, .. } => break 'stopped thread_id.unwrap_or(1),
                DebugEvent::Failed(message) => return Err(message),
                DebugEvent::Exited(code) => {
                    return Err(format!("{label} exited without stopping: {code:?}"));
                }
                DebugEvent::Terminated => {
                    return Err(format!("{label} terminated without stopping"));
                }
                DebugEvent::StartDebugging {
                    request_seq,
                    configuration,
                } => {
                    let Some(address) = plan.tcp_address.as_deref() else {
                        return Err(format!(
                            "{label} requested a child session without a TCP address"
                        ));
                    };
                    let adapter_id = configuration
                        .get("type")
                        .and_then(Value::as_str)
                        .unwrap_or(plan.adapter_id.as_str());
                    let mut child = DebugSession::connect(address)?;
                    child.initialize(adapter_id)?;
                    session.respond_request(
                        "startDebugging",
                        &request_seq,
                        true,
                        serde_json::json!({}),
                        None,
                    )?;
                    root = Some(std::mem::replace(&mut session, child));
                    child_launch = Some(configuration);
                    child_ready = false;
                    child_initialized = false;
                    child_configured = false;
                }
                DebugEvent::Ready if !child_ready && child_launch.is_some() => {
                    let configuration = child_launch.take().unwrap();
                    session.launch_configuration(&configuration)?;
                    child_ready = true;
                }
                DebugEvent::Initialized if !child_configured => {
                    child_initialized = true;
                }
                _ => {}
            }
        }
        if child_ready && child_initialized && !child_configured {
            session.set_breakpoints(
                source,
                &[Breakpoint {
                    line: breakpoint,
                    condition: None,
                    log_message: None,
                }],
            )?;
            session.configuration_done()?;
            child_configured = true;
        }
        if Instant::now() >= deadline {
            return Err(format!(
                "{label} never stopped at a breakpoint (stderr: {})",
                session.last_stderr()
            ));
        }
        std::thread::sleep(Duration::from_millis(20));
    };

    let deadline = Instant::now() + Duration::from_secs(30);
    let seq = session.stack_trace(thread)?;
    let body = wait_response(&mut session, "stackTrace", seq, deadline)?;
    let frames = parse_stack_frames(&body);
    if frames.is_empty() {
        return Err(format!("{label} returned no stack frames"));
    }

    let seq = session.scopes(frames[0].id)?;
    let body = wait_response(&mut session, "scopes", seq, deadline)?;
    let scopes = parse_scopes(&body);
    if let Some(scope) = scopes.first() {
        let seq = session.variables(scope.variables_reference())?;
        let body = wait_response(&mut session, "variables", seq, deadline)?;
        let _ = parse_variables(&body);
    }

    session.disconnect();
    if let Some(parent) = root.as_mut() {
        parent.disconnect();
    }
    eprintln!(
        "{label} debug ok ({} frame(s), {} scope(s))",
        frames.len(),
        scopes.len()
    );
    Ok(())
}

#[test]
#[ignore = "requires cc plus gdb or lldb-dap"]
fn native_c_debug_matrix() {
    if Command::new("cc").arg("--version").output().is_err() {
        eprintln!("skipping native debug: no C compiler");
        return;
    }
    let root = temp_root("native");
    let source = root.join("probe.c");
    std::fs::write(
        &source,
        "#include <stdio.h>\nint main(void) {\n    int value = 42;\n    printf(\"%d\\n\", value);\n    return 0;\n}\n",
    )
    .unwrap();
    if let Err(err) = run_command("cc", &["-g", "-O0", "-o", "probe", "probe.c"], &root) {
        eprintln!("skipping native debug: {err}");
        return;
    }
    let Some(plan) = plan_or_skip(LanguageId::C, &source, &root) else {
        return;
    };
    if drive_launch(plan, &root, &source, 3).is_err() {
        panic!("native debug matrix failed");
    }
}

#[test]
#[ignore = "requires debugpy"]
fn python_debug_matrix() {
    if !available(Tool::Debugpy) {
        eprintln!("skipping Python debug: debugpy is not installed");
        return;
    }
    let root = temp_root("python");
    let source = root.join("probe.py");
    std::fs::write(
        &source,
        "def main():\n    value = 42\n    print(value)\n\nmain()\n",
    )
    .unwrap();
    let Some(plan) = plan_or_skip(LanguageId::Python, &source, &root) else {
        return;
    };
    if let Err(err) = drive_launch(plan, &root, &source, 1) {
        panic!("Python debug matrix failed: {err}");
    }
}

#[test]
#[ignore = "requires dlv and Go"]
fn go_debug_matrix() {
    if !available(Tool::Dlv) || locate("go").is_none() {
        eprintln!("skipping Go debug: dlv or Go is not installed");
        return;
    }
    let root = temp_root("go");
    let source = root.join("main.go");
    std::fs::write(root.join("go.mod"), "module probe\n\ngo 1.23\n").unwrap();
    std::fs::write(
        &source,
        "package main\n\nimport \"fmt\"\n\nfunc main() {\n\tvalue := 42\n\tfmt.Println(value)\n}\n",
    )
    .unwrap();
    let Some(plan) = plan_or_skip(LanguageId::Go, &source, &root) else {
        return;
    };
    if let Err(err) = drive_launch(plan, &root, &source, 5) {
        panic!("Go debug matrix failed: {err}");
    }
}

#[test]
#[ignore = "requires js-debug and Node.js"]
fn javascript_debug_matrix() {
    if !available(Tool::JsDebug) || locate("node").is_none() {
        eprintln!("skipping JavaScript debug: js-debug or Node.js is not installed");
        return;
    }
    let root = temp_root("javascript");
    let source = root.join("probe.js");
    std::fs::write(
        &source,
        "function main() {\n  const value = 42;\n  console.log(value);\n}\nmain();\n",
    )
    .unwrap();
    let Some(plan) = plan_or_skip(LanguageId::JavaScript, &source, &root) else {
        return;
    };
    if let Err(err) = drive_launch(plan, &root, &source, 2) {
        panic!("JavaScript debug matrix failed: {err}");
    }
}

#[test]
#[ignore = "requires netcoredbg, the .NET SDK and a Debug build"]
fn csharp_debug_matrix() {
    if !available(Tool::Netcoredbg) || locate("dotnet").is_none() {
        eprintln!("skipping C# debug: netcoredbg or dotnet is not installed");
        return;
    }
    let root = temp_root("csharp");
    let source = root.join("Program.cs");
    std::fs::write(
        root.join("Probe.csproj"),
        "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><OutputType>Exe</OutputType><TargetFramework>net8.0</TargetFramework></PropertyGroup></Project>\n",
    )
    .unwrap();
    std::fs::write(
        &source,
        "using System;\nclass Program {\n  static void Main() {\n    int value = 42;\n    Console.WriteLine(value);\n  }\n}\n",
    )
    .unwrap();
    if let Err(err) = run_command("dotnet", &["build", "-c", "Debug"], &root) {
        eprintln!("skipping C# debug: {err}");
        return;
    }
    let Some(plan) = plan_or_skip(LanguageId::CSharp, &source, &root) else {
        return;
    };
    if let Err(err) = drive_launch(plan, &root, &source, 3) {
        panic!("C# debug matrix failed: {err}");
    }
}

#[test]
#[ignore = "requires the Dart SDK"]
fn dart_debug_matrix() {
    if locate("dart").is_none() {
        eprintln!("skipping Dart debug: Dart SDK is not installed");
        return;
    }
    let root = temp_root("dart");
    let source = root.join("probe.dart");
    std::fs::write(
        &source,
        "void main() {\n  final value = 42;\n  print(value);\n}\n",
    )
    .unwrap();
    let Some(plan) = plan_or_skip(LanguageId::Dart, &source, &root) else {
        return;
    };
    if let Err(err) = drive_launch(plan, &root, &source, 1) {
        panic!("Dart debug matrix failed: {err}");
    }
}

#[test]
#[ignore = "requires rdbg and Ruby"]
fn ruby_debug_matrix() {
    if !available(Tool::Rdbg) || locate("ruby").is_none() {
        eprintln!("skipping Ruby debug: rdbg or Ruby is not installed");
        return;
    }
    let root = temp_root("ruby");
    let source = root.join("probe.rb");
    std::fs::write(
        &source,
        "def main\n  value = 42\n  puts value\nend\n\nmain\n",
    )
    .unwrap();
    let Some(plan) = plan_or_skip(LanguageId::Ruby, &source, &root) else {
        return;
    };
    if let Err(err) = drive_launch(plan, &root, &source, 1) {
        panic!("Ruby debug matrix failed: {err}");
    }
}

#[test]
#[ignore = "requires the PHP debug bridge, PHP and Xdebug"]
fn php_debug_matrix() {
    if !available(Tool::PhpDebug) || locate("php").is_none() {
        eprintln!("skipping PHP debug: php-debug or PHP is not installed");
        return;
    }
    let root = temp_root("php");
    let source = root.join("probe.php");
    std::fs::write(&source, "<?php\n$value = 42;\necho $value, \"\\n\";\n").unwrap();
    let Some(plan) = plan_or_skip(LanguageId::Php, &source, &root) else {
        return;
    };
    if let Err(err) = drive_launch(plan, &root, &source, 1) {
        panic!("PHP debug matrix failed: {err}");
    }
}

#[test]
#[ignore = "requires lldb-dap plus a Swift toolchain"]
fn swift_debug_matrix() {
    if !available(Tool::LldbDap) || locate("swiftc").is_none() {
        eprintln!("skipping Swift debug: lldb-dap or swiftc is not installed");
        return;
    }
    let root = temp_root("swift");
    let source = root.join("main.swift");
    std::fs::write(&source, "let value = 42\nprint(value)\n").unwrap();
    if let Err(err) = run_command("swiftc", &["-g", "-o", "probe", "main.swift"], &root) {
        eprintln!("skipping Swift debug: {err}");
        return;
    }
    let Some(plan) = plan_or_skip(LanguageId::Swift, &source, &root) else {
        return;
    };
    if let Err(err) = drive_launch(plan, &root, &source, 0) {
        panic!("Swift debug matrix failed: {err}");
    }
}
