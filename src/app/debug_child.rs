//! Polling and child-session relay for the DAP client.

use super::debug::DebugStatus;
use super::*;
use crate::debug::{DebugEvent, DebugSession};
use serde_json::Value;

impl App {
    /// Drain adapter messages. Returns whether anything changed.
    pub(super) fn poll_debug(&mut self) -> bool {
        let mut changed = false;
        let parent_events = self
            .debug
            .parent_session
            .as_mut()
            .map(DebugSession::poll)
            .unwrap_or_default();
        for event in parent_events {
            changed |= self.handle_parent_debug_event(event);
        }

        let Some(session) = self.debug.session.as_mut() else {
            return changed;
        };
        let events = session.poll();
        let timed_out = session.handshake_timed_out();
        let stderr = session.last_stderr().to_string();
        if events.is_empty() {
            if timed_out {
                self.debug_fail("the adapter did not answer initialize");
                return true;
            }
            return changed;
        }
        for event in events {
            self.handle_debug_event(event);
        }
        if !stderr.is_empty() && self.debug.status == DebugStatus::Failed {
            self.debug_console(format!("adapter stderr: {stderr}"));
        }
        true
    }

    /// Handle traffic from the root session after a child was promoted.
    fn handle_parent_debug_event(&mut self, event: DebugEvent) -> bool {
        match event {
            DebugEvent::StartDebugging { request_seq, .. } => {
                if let Some(parent) = self.debug.parent_session.as_mut() {
                    let _ = parent.respond_request(
                        "startDebugging",
                        &request_seq,
                        false,
                        Value::Null,
                        Some("nested child sessions are not supported"),
                    );
                }
                true
            }
            DebugEvent::Failed(message) => {
                self.debug_console(format!("root debugger: {message}"));
                true
            }
            DebugEvent::Terminated => {
                self.debug.parent_session = None;
                true
            }
            _ => false,
        }
    }

    /// Promote an adapter-requested child DAP session (js-debug).
    pub(super) fn start_child_debug(&mut self, request_seq: Value, configuration: Value) {
        let Some(plan) = self.debug.plan.clone() else {
            self.debug_console("Child debug session requested without a launch plan");
            return;
        };
        let Some(address) = plan.tcp_address.clone() else {
            if let Some(parent) = self.debug.session.as_mut() {
                let _ = parent.respond_request(
                    "startDebugging",
                    &request_seq,
                    false,
                    Value::Null,
                    Some("the adapter has no DAP address for a child session"),
                );
            }
            return;
        };
        let adapter_id = configuration
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or(plan.adapter_id.as_str())
            .to_string();
        let child = DebugSession::connect(&address).and_then(|mut session| {
            session.initialize(&adapter_id)?;
            Ok(session)
        });
        match child {
            Ok(child) => {
                if let Some(parent) = self.debug.session.as_mut() {
                    let _ = parent.respond_request(
                        "startDebugging",
                        &request_seq,
                        true,
                        serde_json::json!({}),
                        None,
                    );
                }
                let parent = self.debug.session.take();
                self.debug.parent_session = parent;
                self.debug.session = Some(child);
                self.debug.child_launch = Some(configuration);
                self.debug.launched = false;
                self.debug.configured = false;
                self.debug.status = DebugStatus::Starting;
                self.debug_console(format!("Starting child debug session ({adapter_id})"));
                self.set_status("Starting the JavaScript debugger…");
            }
            Err(error) => {
                if let Some(parent) = self.debug.session.as_mut() {
                    let _ = parent.respond_request(
                        "startDebugging",
                        &request_seq,
                        false,
                        Value::Null,
                        Some(&error),
                    );
                }
                self.debug_console(format!("Child debug session failed: {error}"));
            }
        }
    }
}
