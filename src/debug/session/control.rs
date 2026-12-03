//! Launch, configuration and stepping requests.

use super::*;

impl DebugSession {
    /// Launch a program. `mode` is adapter-specific (`dlv` needs `debug`).
    pub fn launch(
        &mut self,
        program: &Path,
        cwd: &Path,
        mode: Option<&str>,
    ) -> Result<i64, String> {
        self.launch_configured(program, cwd, mode, &[], &[])
    }

    /// Launch with program arguments and environment overrides.
    pub fn launch_configured(
        &mut self,
        program: &Path,
        cwd: &Path,
        mode: Option<&str>,
        args: &[String],
        env: &[(String, String)],
    ) -> Result<i64, String> {
        let mut arguments = json!({
            "type": self.adapter_id,
            "request": "launch",
            "name": "Kemori",
            "program": program.to_string_lossy(),
            "cwd": cwd.to_string_lossy(),
            "stopOnEntry": false,
            "console": "internalConsole",
            "justMyCode": true,
        });
        if let Some(mode) = mode {
            arguments["mode"] = json!(mode);
        }
        if !args.is_empty() {
            arguments["args"] = json!(args);
        }
        if !env.is_empty() {
            let map: serde_json::Map<String, Value> = env
                .iter()
                .map(|(key, value)| (key.clone(), json!(value)))
                .collect();
            arguments["env"] = Value::Object(map);
        }
        self.request("launch", arguments)
    }

    pub fn configuration_done(&mut self) -> Result<i64, String> {
        self.request("configurationDone", json!({}))
    }

    pub fn continue_(&mut self, thread_id: Option<i64>) -> Result<i64, String> {
        let mut args = json!({});
        if let Some(thread_id) = thread_id {
            args["threadId"] = json!(thread_id);
            args["singleThread"] = json!(false);
        }
        self.request("continue", args)
    }

    pub fn next(&mut self, thread_id: Option<i64>) -> Result<i64, String> {
        self.request("next", thread_args(thread_id))
    }

    pub fn step_in(&mut self, thread_id: Option<i64>) -> Result<i64, String> {
        self.request("stepIn", thread_args(thread_id))
    }

    pub fn step_out(&mut self, thread_id: Option<i64>) -> Result<i64, String> {
        self.request("stepOut", thread_args(thread_id))
    }

    pub fn pause(&mut self, thread_id: Option<i64>) -> Result<i64, String> {
        self.request("pause", thread_args(thread_id))
    }
}

impl DebugSession {
    /// Send a launch request with a complete adapter-provided configuration.
    ///
    /// Child DAP sessions (js-debug) receive their full launch object in the
    /// reverse `startDebugging` request, including `__pendingTargetId`; the
    /// normal launch builder must not replace it.
    pub fn launch_configuration(&mut self, configuration: &Value) -> Result<i64, String> {
        self.request("launch", configuration.clone())
    }

    /// Answer a reverse request from the adapter.
    pub fn respond_request(
        &mut self,
        command: &str,
        request_seq: &Value,
        success: bool,
        body: Value,
        message: Option<&str>,
    ) -> Result<(), String> {
        let seq = self.next_seq;
        self.next_seq += 1;
        let mut response = json!({
            "seq": seq,
            "type": "response",
            "request_seq": request_seq,
            "success": success,
            "command": command,
            "body": body,
        });
        if let Some(message) = message {
            response["message"] = json!(message);
        }
        write_message(&mut self.writer, &response)
            .map_err(|err| format!("could not answer the debug adapter: {err}"))
    }
}
