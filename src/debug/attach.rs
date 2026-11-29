//! Attach targets and the plans that reach an already-running process.
//!
//! Attaching is adapter-specific: some adapters take a local process id, some a
//! debug socket, and two languages expose their DAP server inside another
//! process. This module keeps that mapping in one place so the app only has to
//! ask for a plan and send `attach`.

use std::path::Path;

use serde_json::{Value, json};

use crate::language::LanguageId;

use super::{LaunchPlan, LaunchTransport, dart_plan, go_plan, js_plan, php_plan, python_plan};

/// What to attach to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AttachTarget {
    /// A local process id, when the user gave one.
    pub pid: Option<u32>,
    /// Host and port for a remote/debug socket target.
    pub host: String,
    pub port: u16,
}

impl AttachTarget {
    /// Whether the target names a TCP debug socket instead of a process id.
    pub fn is_socket(&self) -> bool {
        self.port != 0
    }

    /// `host:port`, the address a DAP client connects to.
    pub fn address(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }

    /// Whether the target is on this machine, so an adapter may read local
    /// source files directly.
    pub fn is_local(&self) -> bool {
        matches!(self.host.as_str(), "127.0.0.1" | "localhost" | "::1")
    }
}

/// Parse an attach target: a process id or `host:port`.
pub fn parse_attach_target(input: &str) -> Result<AttachTarget, String> {
    let input = input.trim();
    if input.is_empty() {
        return Err("Enter a process id or host:port".to_string());
    }
    if let Ok(pid) = input.parse::<u32>() {
        return Ok(AttachTarget {
            pid: Some(pid),
            host: "127.0.0.1".to_string(),
            port: 0,
        });
    }
    let (host, port) = input
        .rsplit_once(':')
        .ok_or_else(|| "Enter a process id or host:port".to_string())?;
    let host = if host.is_empty() { "127.0.0.1" } else { host };
    let port = port
        .parse::<u16>()
        .map_err(|_| "Invalid attach port".to_string())?;
    Ok(AttachTarget {
        pid: None,
        host: host.to_string(),
        port,
    })
}

/// Build an attach plan for `language`, reusing the provisioned adapter.
pub fn attach_plan_for(
    language: LanguageId,
    target: &AttachTarget,
    path: &Path,
    root: &Path,
) -> Result<LaunchPlan, String> {
    let mut plan = match language {
        LanguageId::Python => python_plan(path, crate::language::tools::debugpy_adapter_path()),
        LanguageId::Go => go_plan(path, root)?,
        LanguageId::JavaScript | LanguageId::TypeScript => js_plan(path)?,
        LanguageId::CSharp => csharp_attach_plan(path)?,
        LanguageId::Php => php_plan(path)?,
        LanguageId::Dart => dart_plan(path)?,
        LanguageId::Ruby => return ruby_attach_plan(target, path),
        LanguageId::Java => {
            return Err(
                "Java attach goes through the running Java language server — start it from a Java file"
                    .to_string(),
            );
        }
        _ => {
            return Err(format!(
                "No debug adapter to attach for {}",
                language.name()
            ));
        }
    };
    plan.attach = Some(target.clone());
    plan.program = path.to_path_buf();
    Ok(plan)
}

/// Ruby's DAP server lives inside the debuggee, so attach connects to the port
/// opened by `rdbg --open` instead of launching an adapter.
fn ruby_attach_plan(target: &AttachTarget, path: &Path) -> Result<LaunchPlan, String> {
    if !target.is_socket() {
        return Err(
            "Ruby attach needs rdbg's debug port — start the program with `rdbg --open --port <port>` and attach to host:port"
                .to_string(),
        );
    }
    Ok(LaunchPlan {
        adapter: "rdbg".to_string(),
        adapter_args: Vec::new(),
        adapter_id: "rdbg".to_string(),
        program: path.to_path_buf(),
        label: "rdbg".to_string(),
        transport: LaunchTransport::TcpConnect,
        tcp_address: Some(target.address()),
        launch_mode: None,
        env: Vec::new(),
        attach: Some(target.clone()),
    })
}

fn csharp_attach_plan(path: &Path) -> Result<LaunchPlan, String> {
    let adapter = crate::language::tools::locate("netcoredbg").ok_or_else(|| {
        "netcoredbg is not installed — install it from Language Setup".to_string()
    })?;
    Ok(super::csharp_plan_with(adapter, path.to_path_buf()))
}

/// Build the DAP `attach` arguments for an adapter and target.
pub fn attach_arguments(adapter_id: &str, target: &AttachTarget) -> Value {
    if let Some(pid) = target.pid {
        return match adapter_id {
            "go" => json!({ "mode": "local", "processId": pid }),
            _ => json!({ "processId": pid }),
        };
    }
    match adapter_id {
        "python" => json!({ "connect": { "host": target.host, "port": target.port } }),
        "pwa-node" | "node" => {
            json!({ "address": target.host, "port": target.port })
        }
        "go" => json!({ "mode": "remote", "host": target.host, "port": target.port }),
        "php" => json!({ "hostname": target.host, "port": target.port }),
        "dart" => json!({
            "vmServiceUri": format!("http://{}:{}/", target.host, target.port)
        }),
        "java" => json!({
            "hostName": target.host,
            "port": target.port,
            "timeout": 30_000,
        }),
        // rdbg maps the debuggee's files to the editor's. Without `localfs`
        // breakpoints set on local sources are ignored; a remote debuggee needs
        // an explicit mapping Kemori does not collect yet.
        "rdbg" => json!({ "localfs": target.is_local() }),
        _ => json!({ "host": target.host, "port": target.port }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn parses_attach_targets() {
        let pid = parse_attach_target("1234").unwrap();
        assert_eq!(pid.pid, Some(1234));
        assert!(!pid.is_socket());
        let socket = parse_attach_target("127.0.0.1:5678").unwrap();
        assert_eq!(socket.host, "127.0.0.1");
        assert_eq!(socket.port, 5678);
        assert_eq!(socket.address(), "127.0.0.1:5678");
        assert!(socket.is_socket());
        assert!(socket.is_local());
        let port = parse_attach_target(":5678").unwrap();
        assert_eq!(port.host, "127.0.0.1");
        assert_eq!(port.port, 5678);
        assert!(parse_attach_target("").is_err());
    }

    #[test]
    fn builds_attach_arguments_per_adapter() {
        let socket = AttachTarget {
            pid: None,
            host: "127.0.0.1".to_string(),
            port: 5678,
        };
        assert_eq!(
            attach_arguments("python", &socket)["connect"]["port"],
            serde_json::json!(5678)
        );
        assert_eq!(
            attach_arguments("go", &socket)["mode"],
            serde_json::json!("remote")
        );
        assert_eq!(
            attach_arguments("java", &socket)["hostName"],
            serde_json::json!("127.0.0.1")
        );
        assert_eq!(
            attach_arguments("java", &socket)["port"],
            serde_json::json!(5678)
        );
        assert_eq!(
            attach_arguments("rdbg", &socket)["localfs"],
            serde_json::json!(true)
        );
        let remote = AttachTarget {
            pid: None,
            host: "10.0.0.5".to_string(),
            port: 5678,
        };
        assert_eq!(
            attach_arguments("rdbg", &remote)["localfs"],
            serde_json::json!(false)
        );
        let pid = AttachTarget {
            pid: Some(99),
            host: String::new(),
            port: 0,
        };
        assert_eq!(
            attach_arguments("coreclr", &pid)["processId"],
            serde_json::json!(99)
        );
    }

    #[test]
    fn builds_an_attach_plan_for_python() {
        let target = AttachTarget {
            pid: None,
            host: "127.0.0.1".to_string(),
            port: 5678,
        };
        let plan = attach_plan_for(
            LanguageId::Python,
            &target,
            Path::new("/tmp/main.py"),
            Path::new("/tmp"),
        )
        .expect("python attach plan");
        assert_eq!(plan.attach, Some(target));
        assert_eq!(plan.adapter_id, "python");
    }

    #[test]
    fn builds_a_connect_only_plan_for_ruby() {
        let target = parse_attach_target("localhost:12345").unwrap();
        let plan = attach_plan_for(
            LanguageId::Ruby,
            &target,
            Path::new("/tmp/project/app.rb"),
            Path::new("/tmp/project"),
        )
        .expect("ruby attach plan");
        assert_eq!(plan.adapter_id, "rdbg");
        assert_eq!(plan.transport, LaunchTransport::TcpConnect);
        assert_eq!(plan.tcp_address.as_deref(), Some("localhost:12345"));
        assert_eq!(plan.program, PathBuf::from("/tmp/project/app.rb"));
        assert_eq!(plan.attach, Some(target));
    }

    #[test]
    fn ruby_and_java_attach_explain_what_they_need() {
        let pid = parse_attach_target("4242").unwrap();
        let ruby = attach_plan_for(
            LanguageId::Ruby,
            &pid,
            Path::new("/tmp/app.rb"),
            Path::new("/tmp"),
        )
        .unwrap_err();
        assert!(ruby.contains("rdbg --open --port"));

        let socket = parse_attach_target("127.0.0.1:5005").unwrap();
        let java = attach_plan_for(
            LanguageId::Java,
            &socket,
            Path::new("/tmp/App.java"),
            Path::new("/tmp"),
        )
        .unwrap_err();
        assert!(java.contains("Java language server"));
    }
}
