//! `kemori-tools`: expose Kemori's language provisioning to editor frontends.
//!
//! The terminal IDE already knows how to detect a project's languages, plan the
//! tools they need, install them user-locally and launch them with the right
//! environment. This binary turns that engine into a small JSON interface so a
//! Neovim config can use the same plans instead of reimplementing them.
//!
//! Commands:
//!
//! ```text
//! kemori-tools detect  [--root PATH]
//! kemori-tools status  [--root PATH] [--all]
//! kemori-tools servers [--root PATH]
//! kemori-tools ensure  [--root PATH] [--all] [--languages a,b]
//! kemori-tools install TOOL
//! ```
//!
//! Detection, status, servers and install all print JSON. `ensure` streams one
//! JSON object per line so a frontend can show install progress.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use kemori::language::LanguageId;
use kemori::language::LanguageService;
use kemori::language::setup::{SetupState, plan_project};
use kemori::language::tools::{Tool, ToolPurpose, ToolRegistry, install, launch_env};

fn main() -> ExitCode {
    let mut argv: Vec<String> = std::env::args().skip(1).collect();
    if argv.is_empty() || argv[0] == "-h" || argv[0] == "--help" {
        print_help();
        return ExitCode::SUCCESS;
    }
    if argv[0] == "-V" || argv[0] == "--version" {
        println!("kemori-tools {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }

    let command = argv.remove(0);
    let mut root = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let mut all = false;
    let mut languages = Vec::new();
    let mut positional = Vec::new();
    let mut i = 0;
    while i < argv.len() {
        match argv[i].as_str() {
            "--root" => {
                i += 1;
                if let Some(value) = argv.get(i) {
                    root = PathBuf::from(value);
                }
            }
            "--all" => all = true,
            "--languages" => {
                i += 1;
                if let Some(value) = argv.get(i) {
                    languages.extend(
                        value
                            .split(',')
                            .map(str::trim)
                            .filter(|part| !part.is_empty())
                            .map(str::to_string),
                    );
                }
            }
            "--json" => {}
            other => positional.push(other.to_string()),
        }
        i += 1;
    }
    let root = std::fs::canonicalize(&root).unwrap_or(root);

    match command.as_str() {
        "detect" => detect(&root),
        "status" => status(&root, all),
        "servers" => servers(&root),
        "ensure" => ensure(&root, all, &languages),
        "install" => install_tool(positional.first().map(String::as_str)),
        other => {
            eprintln!("kemori-tools: unknown command `{other}`");
            print_help();
            ExitCode::FAILURE
        }
    }
}

fn print_help() {
    println!(
        "kemori-tools {}\n\n\
         Usage:\n\
         \x20 kemori-tools detect  [--root PATH]\n\
         \x20 kemori-tools status  [--root PATH] [--all]\n\
         \x20 kemori-tools servers [--root PATH]\n\
         \x20 kemori-tools ensure  [--root PATH] [--all] [--languages a,b]\n\
         \x20 kemori-tools install TOOL\n\n\
         All commands print JSON. `ensure` prints one JSON object per line.",
        env!("CARGO_PKG_VERSION")
    );
}

fn emit(value: &Value) {
    println!("{value}");
    let _ = std::io::stdout().flush();
}

fn language_list(root: &Path) -> Vec<LanguageId> {
    LanguageService::builtin().detect_project_languages(root, 20_000)
}

fn languages_from_args(all: bool, requested: &[String]) -> Vec<LanguageId> {
    if all {
        return LanguageId::ALL.to_vec();
    }
    if requested.is_empty() {
        return Vec::new();
    }
    let mut languages = Vec::new();
    for slug in requested {
        if let Some(language) = LanguageId::ALL.iter().copied().find(|id| id.slug() == slug) {
            languages.push(language);
        }
    }
    languages
}

/// The `nvim-lspconfig` server name for a Kemori tool.
///
/// This is intentionally here rather than in the engine: `Tool` describes what
/// Kemori installs, not how a particular editor names it.
fn lspconfig_name(tool: Tool) -> Option<&'static str> {
    Some(match tool {
        Tool::RustAnalyzer => "rust_analyzer",
        Tool::Gopls => "gopls",
        Tool::Pylsp => "pylsp",
        Tool::BashLs => "bashls",
        Tool::TypeScriptLs => "ts_ls",
        Tool::Clangd => "clangd",
        Tool::Jdtls => "jdtls",
        Tool::OmniSharp => "omnisharp",
        Tool::KotlinLs => "kotlin_language_server",
        Tool::Phpactor => "phpactor",
        Tool::LuaLs => "lua_ls",
        Tool::Nil => "nil_ls",
        Tool::Sqls => "sqls",
        Tool::RubyLs => "solargraph",
        Tool::AsmLsp => "asm_lsp",
        Tool::PerlLs => "perlls",
        Tool::Pls => "perlpls",
        Tool::DartAnalyzer => "dartls",
        Tool::ElixirLs => "elixirls",
        Tool::SwiftLs => "sourcekit",
        Tool::HtmlLs => "html",
        Tool::CssLs => "cssls",
        Tool::DockerfileLs => "dockerls",
        Tool::CMakeLs => "cmake",
        Tool::Lemminx => "lemminx",
        Tool::Protols => "protols",
        Tool::SolidityLs => "solidity_ls",
        Tool::ZigLs => "zls",
        Tool::TerraformLs => "terraformls",
        Tool::RLanguageServer => "r_language_server",
        Tool::Metals => "metals",
        Tool::HaskellLs => "hls",
        Tool::JuliaLs => "julials",
        Tool::ClojureLsp => "clojure_lsp",
        Tool::Elp => "elp",
        Tool::VueLs => "vue_ls",
        Tool::SvelteLs => "svelte",
        _ => return None,
    })
}

fn env_object(tool: Tool) -> Value {
    let mut map = Map::new();
    for (key, value) in launch_env(tool) {
        map.insert(key, Value::String(value));
    }
    Value::Object(map)
}

fn command_for(tool: Tool, registry: &ToolRegistry) -> Option<Vec<String>> {
    let path = registry.program_path(tool)?;
    let mut cmd = vec![path.to_string_lossy().into_owned()];
    cmd.extend(tool.server_args().iter().map(|arg| (*arg).to_string()));
    Some(cmd)
}

fn detect(root: &Path) -> ExitCode {
    let languages = language_list(root);
    let entries: Vec<Value> = languages
        .iter()
        .map(|language| {
            json!({
                "id": language.slug(),
                "name": language.name(),
            })
        })
        .collect();
    emit(&json!({
        "backend": "kemori",
        "root": root.to_string_lossy(),
        "languages": entries,
    }));
    ExitCode::SUCCESS
}

fn status(root: &Path, all: bool) -> ExitCode {
    let registry = ToolRegistry::discover_cached();
    let languages = if all {
        LanguageId::ALL.to_vec()
    } else {
        language_list(root)
    };
    let plan = plan_project(&languages, &registry);

    let entries: Vec<Value> = plan
        .languages
        .iter()
        .map(|entry| {
            let available = Tool::available_server(entry.language, &registry);
            let chosen = available.or_else(|| match &entry.state {
                SetupState::NeedsInstall(tool) => Some(*tool),
                _ => Tool::for_language(entry.language, ToolPurpose::LanguageServer),
            });
            let (state, installable) = match &entry.state {
                SetupState::Ready => ("ready", false),
                SetupState::NeedsInstall(_) => ("needs_install", true),
                SetupState::Prerequisite(_) => ("prerequisite", false),
                SetupState::Unavailable(_) => ("unavailable", false),
            };
            let tool = chosen;
            let server = tool.and_then(lspconfig_name);
            json!({
                "id": entry.language.slug(),
                "name": entry.language.name(),
                "state": state,
                "detail": entry.detail,
                "tool": tool.map(Tool::program),
                "tool_label": tool.map(Tool::label),
                "server": server,
                "installed": available.is_some(),
                "installable": installable,
                "bytes": tool.and_then(Tool::estimated_download_bytes),
                "program": tool
                    .and_then(|tool| registry.program_path(tool))
                    .map(|path| path.to_string_lossy().into_owned()),
                "args": tool.map(|tool| tool.server_args()),
                "env": tool.map(env_object).unwrap_or_else(|| Value::Object(Map::new())),
            })
        })
        .collect();

    emit(&json!({
        "backend": "kemori",
        "root": root.to_string_lossy(),
        "languages": entries,
    }));
    ExitCode::SUCCESS
}

fn servers(root: &Path) -> ExitCode {
    let registry = ToolRegistry::discover_cached();
    let languages = language_list(root);
    let mut entries = Vec::new();

    for language in languages {
        let Some(tool) = Tool::available_server(language, &registry) else {
            continue;
        };
        let Some(server) = lspconfig_name(tool) else {
            continue;
        };
        let Some(cmd) = command_for(tool, &registry) else {
            continue;
        };
        entries.push(json!({
            "id": language.slug(),
            "name": language.name(),
            "tool": tool.program(),
            "server": server,
            "cmd": cmd,
            "env": env_object(tool),
        }));
    }

    emit(&json!({
        "backend": "kemori",
        "root": root.to_string_lossy(),
        "servers": entries,
    }));
    ExitCode::SUCCESS
}

fn ensure(root: &Path, all: bool, requested: &[String]) -> ExitCode {
    let mut languages = languages_from_args(all, requested);
    if languages.is_empty() {
        languages = language_list(root);
    }
    if languages.is_empty() {
        emit(&json!({
            "event": "summary",
            "installed": 0,
            "failed": 0,
            "detail": "no languages detected",
        }));
        return ExitCode::SUCCESS;
    }

    let registry = ToolRegistry::discover_cached();
    let plan = plan_project(&languages, &registry);

    for entry in &plan.languages {
        if let SetupState::Prerequisite(reason) | SetupState::Unavailable(reason) = &entry.state {
            emit(&json!({
                "event": "skipped",
                "language": entry.language.slug(),
                "name": entry.language.name(),
                "detail": reason,
            }));
        }
    }

    let mut queue: Vec<Tool> = Vec::new();
    for entry in &plan.languages {
        if let SetupState::NeedsInstall(tool) = &entry.state
            && !queue.contains(tool)
        {
            queue.push(*tool);
        }
    }

    let planned: Vec<Value> = queue
        .iter()
        .map(|tool| {
            json!({
                "tool": tool.program(),
                "label": tool.label(),
                "bytes": tool.estimated_download_bytes(),
            })
        })
        .collect();
    emit(&json!({
        "event": "plan",
        "languages": plan.languages.iter().map(|entry| entry.language.slug()).collect::<Vec<_>>(),
        "tools": planned,
    }));

    if queue.is_empty() {
        emit(&json!({
            "event": "summary",
            "installed": 0,
            "failed": 0,
            "detail": "everything is already available",
        }));
        return ExitCode::SUCCESS;
    }

    let mut installed = Vec::new();
    let mut failed = Vec::new();
    for tool in queue {
        emit(&json!({
            "event": "start",
            "tool": tool.program(),
            "label": tool.label(),
            "bytes": tool.estimated_download_bytes(),
        }));
        match install(tool) {
            Ok(message) => {
                installed.push(tool.program());
                emit(&json!({
                    "event": "done",
                    "tool": tool.program(),
                    "message": message,
                }));
            }
            Err(error) => {
                failed.push(tool.program());
                emit(&json!({
                    "event": "error",
                    "tool": tool.program(),
                    "error": error,
                }));
            }
        }
    }

    emit(&json!({
        "event": "summary",
        "installed": installed,
        "failed": failed,
    }));
    if failed.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn install_tool(name: Option<&str>) -> ExitCode {
    let Some(name) = name else {
        eprintln!("kemori-tools: install needs a tool name");
        return ExitCode::FAILURE;
    };
    let Some(tool) = Tool::ALL
        .iter()
        .copied()
        .find(|tool| tool.program() == name || tool.label().eq_ignore_ascii_case(name))
    else {
        eprintln!("kemori-tools: unknown tool `{name}`");
        let mut names: BTreeMap<&str, &str> = BTreeMap::new();
        for tool in Tool::ALL {
            names.insert(tool.program(), tool.label());
        }
        for (program, label) in names {
            eprintln!("  {program:<24} {label}");
        }
        return ExitCode::FAILURE;
    };

    emit(&json!({
        "event": "start",
        "tool": tool.program(),
        "label": tool.label(),
        "bytes": tool.estimated_download_bytes(),
    }));
    match install(tool) {
        Ok(message) => {
            emit(&json!({
                "event": "done",
                "tool": tool.program(),
                "message": message,
            }));
            ExitCode::SUCCESS
        }
        Err(error) => {
            emit(&json!({
                "event": "error",
                "tool": tool.program(),
                "error": error,
            }));
            ExitCode::FAILURE
        }
    }
}
