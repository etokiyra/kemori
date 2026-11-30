//! Task detection: the project's own commands, found with no configuration.
//!
//! Kemori detects the project kind from its markers and offers the commands that
//! kind implies — `cargo test` for a Rust project, the scripts in
//! `package.json`, a plain `make` where a Makefile drives the build. A task is
//! plain data (a program and its arguments); nothing in the editor or the UI
//! needs to know about a specific ecosystem, so adding a project kind's tasks
//! is one more branch in [`detect`].

use std::path::Path;

use serde_json::Value;

use crate::language::LanguageId;

/// A task the project provides: a command run in the project root.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Task {
    /// The name shown in the task picker, e.g. `npm run check`.
    pub label: String,
    /// The program to run, resolved on `PATH` at spawn time.
    pub program: String,
    /// The arguments following the program.
    pub args: Vec<String>,
}

impl Task {
    fn builtin(label: &str, program: &str, args: &[&str]) -> Task {
        Task {
            label: label.to_string(),
            program: program.to_string(),
            args: args.iter().map(|arg| (*arg).to_string()).collect(),
        }
    }

    /// The full command line, as it appears in the picker and in documentation.
    pub fn command_line(&self) -> String {
        let mut line = self.program.clone();
        for arg in &self.args {
            line.push(' ');
            line.push_str(arg);
        }
        line
    }
}

/// Detect the tasks of the project rooted at `root`.
///
/// Detection reads only the project's marker files, so it is cheap enough to
/// call when the task picker opens. A project kind with no marker found offers
/// nothing rather than a guessed command.
pub fn detect(root: &Path) -> Vec<Task> {
    let mut tasks = Vec::new();
    if root.join("Cargo.toml").is_file() {
        tasks.push(Task::builtin("Build", "cargo", &["build"]));
        tasks.push(Task::builtin("Test", "cargo", &["test"]));
    }
    if root.join("go.mod").is_file() {
        tasks.push(Task::builtin("Build", "go", &["build", "./..."]));
        tasks.push(Task::builtin("Test", "go", &["test", "./..."]));
    }
    if let Some(makefile) = makefile(root) {
        let mut made = makefile_tasks(&makefile);
        if made.is_empty() {
            made.push(Task::builtin("Build (make)", "make", &[]));
        }
        tasks.extend(made);
    }
    if root.join("CMakeLists.txt").is_file() {
        tasks.push(Task::builtin(
            "Configure (CMake)",
            "cmake",
            &["-S", ".", "-B", "build"],
        ));
        tasks.push(Task::builtin(
            "Build (CMake)",
            "cmake",
            &["--build", "build"],
        ));
        tasks.push(Task::builtin(
            "Test (CTest)",
            "ctest",
            &["--test-dir", "build", "--output-on-failure"],
        ));
    }
    if root.join("build.zig").is_file() {
        tasks.push(Task::builtin("Build (zig)", "zig", &["build"]));
        tasks.push(Task::builtin("Test (zig)", "zig", &["build", "test"]));
    }
    if root.join("build.sbt").is_file() {
        tasks.push(Task::builtin("Compile (sbt)", "sbt", &["compile"]));
        tasks.push(Task::builtin("Test (sbt)", "sbt", &["test"]));
    }
    if root.join("stack.yaml").is_file() {
        tasks.push(Task::builtin("Build (stack)", "stack", &["build"]));
        tasks.push(Task::builtin("Test (stack)", "stack", &["test"]));
    } else if root.join("cabal.project").is_file() || has_cabal_file(root) {
        tasks.push(Task::builtin("Build (cabal)", "cabal", &["build"]));
        tasks.push(Task::builtin("Test (cabal)", "cabal", &["test"]));
    }
    if root.join("Project.toml").is_file() || root.join("JuliaProject.toml").is_file() {
        tasks.push(Task::builtin(
            "Instantiate (Pkg)",
            "julia",
            &[
                "--startup-file=no",
                "--project=.",
                "-e",
                "using Pkg; Pkg.instantiate()",
            ],
        ));
        tasks.push(Task::builtin(
            "Test (Pkg)",
            "julia",
            &[
                "--startup-file=no",
                "--project=.",
                "-e",
                "using Pkg; Pkg.test()",
            ],
        ));
    }
    if root.join("project.clj").is_file() {
        tasks.push(Task::builtin("Test (lein)", "lein", &["test"]));
    } else if deps_has_test_alias(root) {
        tasks.push(Task::builtin("Test (clojure)", "clojure", &["-M:test"]));
    }
    if root.join("rebar.config").is_file() {
        tasks.push(Task::builtin("Compile (rebar3)", "rebar3", &["compile"]));
        tasks.push(Task::builtin("Test (eunit)", "rebar3", &["eunit"]));
        tasks.push(Task::builtin("Test (common test)", "rebar3", &["ct"]));
    }
    if has_terraform(root) {
        tasks.push(Task::builtin("Init (terraform)", "terraform", &["init"]));
        tasks.push(Task::builtin(
            "Validate (terraform)",
            "terraform",
            &["validate"],
        ));
        tasks.push(Task::builtin("Plan (terraform)", "terraform", &["plan"]));
    }
    if root.join("pyproject.toml").is_file() {
        tasks.push(Task::builtin("Test (pytest)", "python3", &["-m", "pytest"]));
    }
    if root.join("mix.exs").is_file() {
        tasks.push(Task::builtin("Test (mix)", "mix", &["test"]));
    }
    if root.join("pom.xml").is_file() {
        tasks.push(Task::builtin("Test (maven)", "mvn", &["test"]));
    }
    if root.join("build.gradle").is_file() || root.join("build.gradle.kts").is_file() {
        tasks.push(Task::builtin("Test (gradle)", "gradle", &["test"]));
    }
    if root.join("pubspec.yaml").is_file() {
        tasks.push(Task::builtin("Test (flutter)", "flutter", &["test"]));
    }
    if has_csproj(root) {
        tasks.push(Task::builtin("Build (dotnet)", "dotnet", &["build"]));
        tasks.push(Task::builtin("Test (dotnet)", "dotnet", &["test"]));
    }
    tasks.extend(detect_scripts(&root.join("package.json")));
    tasks
}

/// The Makefile Kemori recognises at the project root, if any.
fn makefile(root: &Path) -> Option<std::path::PathBuf> {
    ["Makefile", "makefile", "GNUmakefile"]
        .into_iter()
        .map(|name| root.join(name))
        .find(|path| path.is_file())
}

/// One task per real target, so `make test` is one selection away.
///
/// Targets come from the same parser that feeds the outline, capped so a large
/// Makefile cannot flood the picker. A Makefile with no explicit targets falls
/// back to plain `make`.
fn makefile_tasks(path: &Path) -> Vec<Task> {
    const MAX_TARGETS: usize = 12;
    let Ok(text) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    crate::language::makefile::targets(&text)
        .into_iter()
        .take(MAX_TARGETS)
        .map(|(name, _, _)| Task {
            label: format!("make {name}"),
            program: "make".to_string(),
            args: vec![name],
        })
        .collect()
}

/// Whether `deps.edn` declares a conventional `:test` alias.
fn deps_has_test_alias(root: &Path) -> bool {
    std::fs::read_to_string(root.join("deps.edn"))
        .map(|text| text.contains(":test"))
        .unwrap_or(false)
}

/// Whether the project root contains a `.cabal` package file.
fn has_cabal_file(root: &Path) -> bool {
    std::fs::read_dir(root)
        .ok()
        .map(|entries| {
            entries.flatten().any(|entry| {
                entry
                    .path()
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("cabal"))
            })
        })
        .unwrap_or(false)
}

/// Whether the project root contains a `.tf` file.
fn has_terraform(root: &Path) -> bool {
    std::fs::read_dir(root)
        .ok()
        .map(|entries| {
            entries.flatten().any(|entry| {
                entry
                    .path()
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("tf"))
            })
        })
        .unwrap_or(false)
}

/// Whether the project contains a .NET project file.
fn has_csproj(root: &Path) -> bool {
    std::fs::read_dir(root)
        .ok()
        .map(|entries| {
            entries.flatten().any(|entry| {
                entry
                    .path()
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .map(|ext| ext.eq_ignore_ascii_case("csproj"))
                    .unwrap_or(false)
            })
        })
        .unwrap_or(false)
}

/// The tasks implied by `package.json`: every declared script, capped so one
/// enormous object cannot flood the picker.
///
/// Lifecycle scripts (`pre*`, `post*`) are skipped: they run automatically with
/// their main script, so listing them would duplicate rows.
fn detect_scripts(path: &Path) -> Vec<Task> {
    const MAX_SCRIPTS: usize = 12;
    let Ok(text) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    let Ok(value) = serde_json::from_str::<Value>(&text) else {
        // A malformed package.json is the project author's bug; Kemori offers the
        // other tasks it found and says nothing here.
        return Vec::new();
    };
    let Some(scripts) = value.get("scripts").and_then(Value::as_object) else {
        return Vec::new();
    };
    let mut names: Vec<&String> = scripts
        .keys()
        .filter(|name| !name.starts_with("pre") && !name.starts_with("post"))
        .take(MAX_SCRIPTS)
        .collect();
    names.sort();
    names
        .into_iter()
        .map(|name| Task {
            label: format!("npm run {name}"),
            program: "npm".to_string(),
            args: vec!["run".to_string(), name.clone()],
        })
        .collect()
}

/// A zero-configuration runner for a standalone script, when one exists.
///
/// This is intentionally narrower than the language matrix: it names only
/// interpreters and toolchains that run a single file without a project. A
/// compiled language whose file is not a complete program returns `None`, and
/// the palette explains that there is no runner instead of running something
/// surprising.
pub fn active_file_task(language: LanguageId, path: &Path) -> Option<Task> {
    let (program, prefix): (&str, &[&str]) = match language {
        LanguageId::Python => ("python3", &[]),
        LanguageId::Shell => ("sh", &[]),
        LanguageId::JavaScript => ("node", &[]),
        LanguageId::Ruby => ("ruby", &[]),
        LanguageId::Php => ("php", &[]),
        LanguageId::Lua => ("lua", &[]),
        LanguageId::Perl => ("perl", &[]),
        LanguageId::Go => ("go", &["run"]),
        LanguageId::Dart => ("dart", &["run"]),
        LanguageId::Elixir => ("elixir", &[]),
        _ => return None,
    };
    let name = path.file_name().and_then(|name| name.to_str())?;
    let mut task = Task::builtin(&format!("Run {name}"), program, prefix);
    task.args.push(path.display().to_string());
    Some(task)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("kemori-tasks-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_rust_project_gets_build_and_test() {
        let dir = scratch("rust");
        fs::write(dir.join("Cargo.toml"), "[package]\nname = \"x\"\n").unwrap();
        let tasks = detect(&dir);
        let lines: Vec<String> = tasks.iter().map(Task::command_line).collect();
        assert_eq!(lines, vec!["cargo build", "cargo test"]);
        for task in tasks {
            assert_eq!(task.program, "cargo");
        }
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_go_project_gets_build_and_test() {
        let dir = scratch("go");
        fs::write(dir.join("go.mod"), "module x\n\ngo 1.21\n").unwrap();
        let tasks = detect(&dir);
        let lines: Vec<String> = tasks.iter().map(Task::command_line).collect();
        assert_eq!(lines, vec!["go build ./...", "go test ./..."]);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_cmake_project_gets_configure_build_and_test() {
        let dir = scratch("cmake");
        fs::write(dir.join("CMakeLists.txt"), "project(demo)\n").unwrap();
        let lines: Vec<String> = detect(&dir).iter().map(Task::command_line).collect();
        assert_eq!(
            lines,
            vec![
                "cmake -S . -B build".to_string(),
                "cmake --build build".to_string(),
                "ctest --test-dir build --output-on-failure".to_string(),
            ]
        );
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_zig_project_gets_build_and_test() {
        let dir = scratch("zig");
        fs::write(dir.join("build.zig"), "const std = @import(\"std\");\n").unwrap();
        let lines: Vec<String> = detect(&dir).iter().map(Task::command_line).collect();
        assert_eq!(lines, vec!["zig build", "zig build test"]);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_scala_sbt_project_gets_compile_and_test() {
        let dir = scratch("scala");
        fs::write(dir.join("build.sbt"), "scalaVersion := \"3.7.4\"\n").unwrap();
        let lines: Vec<String> = detect(&dir).iter().map(Task::command_line).collect();
        assert_eq!(lines, vec!["sbt compile", "sbt test"]);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_haskell_stack_project_gets_build_and_test() {
        let dir = scratch("haskell-stack");
        fs::write(dir.join("stack.yaml"), "resolver: lts-24.0\n").unwrap();
        let lines: Vec<String> = detect(&dir).iter().map(Task::command_line).collect();
        assert_eq!(lines, vec!["stack build", "stack test"]);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_haskell_cabal_project_gets_build_and_test() {
        let dir = scratch("haskell-cabal");
        fs::write(dir.join("example.cabal"), "name: example\n").unwrap();
        let lines: Vec<String> = detect(&dir).iter().map(Task::command_line).collect();
        assert_eq!(lines, vec!["cabal build", "cabal test"]);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_julia_project_gets_instantiate_and_test() {
        let dir = scratch("julia");
        fs::write(dir.join("Project.toml"), "name = \"Example\"\n").unwrap();
        let lines: Vec<String> = detect(&dir).iter().map(Task::command_line).collect();
        assert_eq!(
            lines,
            vec![
                "julia --startup-file=no --project=. -e using Pkg; Pkg.instantiate()",
                "julia --startup-file=no --project=. -e using Pkg; Pkg.test()"
            ]
        );
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_clojure_leiningen_project_gets_a_test_task() {
        let dir = scratch("clojure-lein");
        fs::write(dir.join("project.clj"), "(defproject x \"0.1.0\")\n").unwrap();
        let lines: Vec<String> = detect(&dir).iter().map(Task::command_line).collect();
        assert_eq!(lines, vec!["lein test"]);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_clojure_deps_project_with_a_test_alias_gets_a_test_task() {
        let dir = scratch("clojure-deps");
        fs::write(
            dir.join("deps.edn"),
            "{:aliases {:test {:extra-paths [\"test\"]}}}\n",
        )
        .unwrap();
        let lines: Vec<String> = detect(&dir).iter().map(Task::command_line).collect();
        assert_eq!(lines, vec!["clojure -M:test"]);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_clojure_deps_project_without_a_test_alias_gets_no_task() {
        let dir = scratch("clojure-deps-plain");
        fs::write(
            dir.join("deps.edn"),
            "{:deps {org.clojure/clojure {:mvn/version \"1.12.0\"}}}\n",
        )
        .unwrap();
        assert!(detect(&dir).is_empty());
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn an_erlang_rebar_project_gets_compile_and_tests() {
        let dir = scratch("erlang-rebar");
        fs::write(dir.join("rebar.config"), "{erl_opts, [debug_info]}.\n").unwrap();
        let lines: Vec<String> = detect(&dir).iter().map(Task::command_line).collect();
        assert_eq!(lines, vec!["rebar3 compile", "rebar3 eunit", "rebar3 ct"]);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_terraform_project_gets_init_validate_and_plan() {
        let dir = scratch("terraform");
        fs::write(dir.join("main.tf"), "variable \"name\" {}\n").unwrap();
        let lines: Vec<String> = detect(&dir).iter().map(Task::command_line).collect();
        assert_eq!(
            lines,
            vec![
                "terraform init".to_string(),
                "terraform validate".to_string(),
                "terraform plan".to_string()
            ]
        );
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn makers_and_pure_tools_are_offered() {
        let dir = scratch("mixed");
        fs::write(
            dir.join("Makefile"),
            ".PHONY: all test\nall: build\n\ttrue\nbuild:\n\ttrue\ntest:\n\ttrue\n",
        )
        .unwrap();
        fs::write(dir.join("pyproject.toml"), "[project]\nname = \"x\"\n").unwrap();
        fs::write(dir.join("mix.exs"), "defmodule X do\nend\n").unwrap();
        let lines: Vec<String> = detect(&dir).iter().map(Task::command_line).collect();
        assert!(lines.contains(&"make all".to_string()));
        assert!(lines.contains(&"make build".to_string()));
        assert!(lines.contains(&"make test".to_string()));
        assert!(!lines.contains(&"make .PHONY".to_string()));
        assert!(lines.contains(&"python3 -m pytest".to_string()));
        assert!(lines.contains(&"mix test".to_string()));
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_makefile_without_targets_still_offers_make() {
        let dir = scratch("bare-make");
        fs::write(dir.join("Makefile"), "include common.mk\n").unwrap();
        let lines: Vec<String> = detect(&dir).iter().map(Task::command_line).collect();
        assert_eq!(lines, vec!["make".to_string()]);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_gnu_makefile_is_recognised() {
        let dir = scratch("gnu-make");
        fs::write(dir.join("GNUmakefile"), "check:\n\ttrue\n").unwrap();
        let lines: Vec<String> = detect(&dir).iter().map(Task::command_line).collect();
        assert_eq!(lines, vec!["make check".to_string()]);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn npm_scripts_become_tasks_and_lifecycle_hooks_are_skipped() {
        let dir = scratch("npm");
        fs::write(
            dir.join("package.json"),
            r#"{
                "name": "x",
                "scripts": {
                    "build": "tsc",
                    "test": "vitest",
                    "prebuild": "echo one",
                    "posttest": "echo two",
                    "zeta": "echo z"
                }
            }"#,
        )
        .unwrap();
        let lines: Vec<String> = detect(&dir).iter().map(Task::command_line).collect();
        assert_eq!(
            lines,
            vec!["npm run build", "npm run test", "npm run zeta"],
            "scripts are sorted and pre/post hooks are not listed"
        );
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn more_project_kinds_are_offered() {
        let dir = scratch("more");
        fs::write(dir.join("pom.xml"), "<project/>\n").unwrap();
        fs::write(dir.join("build.gradle.kts"), "plugins {}\n").unwrap();
        fs::write(dir.join("pubspec.yaml"), "name: x\n").unwrap();
        fs::write(dir.join("App.csproj"), "<Project/>\n").unwrap();
        let lines: Vec<String> = detect(&dir).iter().map(Task::command_line).collect();
        assert!(lines.contains(&"mvn test".to_string()));
        assert!(lines.contains(&"gradle test".to_string()));
        assert!(lines.contains(&"flutter test".to_string()));
        assert!(lines.contains(&"dotnet build".to_string()));
        assert!(lines.contains(&"dotnet test".to_string()));
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn without_markers_no_tasks_are_offered() {
        let dir = scratch("empty");
        fs::write(dir.join("notes.txt"), "hello\n").unwrap();
        assert!(detect(&dir).is_empty());
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_malformed_package_json_yields_nothing() {
        let dir = scratch("bad-json");
        fs::write(dir.join("package.json"), "{ not json").unwrap();
        assert!(detect(&dir).is_empty());
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn standalone_scripts_get_a_runner_when_one_exists() {
        let python =
            active_file_task(LanguageId::Python, Path::new("/tmp/demo.py")).expect("python runner");
        assert_eq!(python.command_line(), "python3 /tmp/demo.py");
        assert_eq!(python.label, "Run demo.py");

        let go = active_file_task(LanguageId::Go, Path::new("/tmp/main.go")).expect("go runner");
        assert_eq!(go.command_line(), "go run /tmp/main.go");

        // A compiled language without a single-file runner is not guessed.
        assert!(active_file_task(LanguageId::Rust, Path::new("/tmp/main.rs")).is_none());
        assert!(active_file_task(LanguageId::C, Path::new("/tmp/main.c")).is_none());
    }

    #[test]
    fn the_command_line_joins_the_program_and_arguments() {
        let task = Task::builtin("Test", "cargo", &["test", "--quiet"]);
        assert_eq!(task.command_line(), "cargo test --quiet");
        assert_eq!(task.label, "Test");
    }
}
