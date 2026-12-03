//! The launch and configuration half of the debugger's DAP handshake.

use super::*;

impl App {
    /// Send `launch` or `attach` once the adapter has answered `initialize`.
    ///
    /// The protocol allows this before the `initialized` event; adapters such as
    /// java-debug only send that event while the launch request is in flight, so
    /// waiting for it first would deadlock.
    pub(super) fn debug_launch(&mut self) {
        if self.debug.launched || self.debug.plan.is_none() {
            return;
        }
        let Some(plan) = self.debug.plan.clone() else {
            return;
        };
        let root = self.workspace.root().to_path_buf();
        let java_launch = self.debug.java_launch.clone();
        let child_launch = self.debug.child_launch.take();
        let launch_config = self.launch_config.clone();
        let Some(session) = self.debug.session.as_mut() else {
            return;
        };
        self.debug.launched = true;
        let launched = if let Some(configuration) = child_launch {
            session.launch_configuration(&configuration)
        } else if let Some(target) = &plan.attach {
            session.attach(crate::debug::attach_arguments(&plan.adapter_id, target))
        } else if plan.adapter_id == "php" {
            session.launch_php(&plan.program, &root)
        } else {
            match &java_launch {
                Some(java) if plan.adapter_id == "java" => session.launch_java(
                    &java.main_class,
                    &java.project_name,
                    &java.class_paths,
                    &java.cwd,
                ),
                _ => session.launch_configured(
                    &plan.program,
                    &launch_config.working_directory(&root),
                    plan.launch_mode,
                    &launch_config.arguments(),
                    &launch_config.environment(),
                ),
            }
        };
        if let Err(err) = launched {
            self.debug_fail(&err);
            return;
        }
        if plan.attach.is_some() {
            self.debug_console(format!(
                "Attaching to {} with {}",
                plan.tcp_address
                    .clone()
                    .unwrap_or_else(|| display_path(&plan.program)),
                plan.label
            ));
        } else {
            self.debug_console(format!(
                "Launching {} with {}",
                display_path(&plan.program),
                plan.label
            ));
        }
    }

    /// Send breakpoints and `configurationDone` once the adapter is ready for
    /// configuration requests.
    pub(super) fn debug_configure(&mut self) {
        if self.debug.configured || self.debug.plan.is_none() {
            return;
        }
        self.debug.configured = true;
        let breakpoints: Vec<(PathBuf, Vec<crate::debug::Breakpoint>)> = self
            .editor
            .documents
            .iter()
            .filter_map(|doc| {
                let path = doc.buffer.path.clone()?;
                (!doc.breakpoints.is_empty()).then(|| {
                    let points = doc
                        .breakpoints
                        .iter()
                        .map(|line| crate::debug::Breakpoint {
                            line: *line,
                            condition: doc.breakpoint_conditions.get(line).cloned(),
                            log_message: doc.breakpoint_logs.get(line).cloned(),
                        })
                        .collect();
                    (path, points)
                })
            })
            .collect();
        let Some(session) = self.debug.session.as_mut() else {
            return;
        };
        for (path, lines) in breakpoints {
            let _ = session.set_breakpoints(&path, &lines);
        }
        let _ = session.configuration_done();
    }
}
