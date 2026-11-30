//! Discovery of the external tools Kemori can drive.
//!
//! Kemori hides tool management: it probes for the language servers and
//! formatters it knows about, installs missing ones through their official
//! package managers, and reports what it finds.
//!
//! A probe checks that the program exists *and* that it runs, because a
//! `rustup` shim can exist for a component that is not installed. Lookups
//! search `PATH` and then a handful of well-known user bin directories, so a
//! tool installed by rustup or pip is found even when Kemori was launched from a
//! GUI or a non-login shell whose `PATH` omits them.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime};

use crate::language::id::LanguageId;
use crate::process::wait_captured;

include!("spec.rs");
include!("hints.rs");
/// A tool Kemori knows how to use.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tool {
    RustAnalyzer,
    Gopls,
    Dlv,
    JsDebug,
    Netcoredbg,
    JavaDebug,
    Rdbg,
    PhpDebug,
    Pylsp,
    Debugpy,
    BashLs,
    TypeScriptLs,
    Clangd,
    Jdtls,
    OmniSharp,
    KotlinLs,
    Phpactor,
    LuaLs,
    Nil,
    Sqls,
    RubyLs,
    AsmLsp,
    PerlLs,
    Pls,
    DartAnalyzer,
    DartDebug,
    ElixirLs,
    SwiftLs,
    HtmlLs,
    CssLs,
    DockerfileLs,
    CMakeLs,
    Lemminx,
    Protols,
    SolidityLs,
    ZigLs,
    TerraformLs,
    RLanguageServer,
    Metals,
    HaskellLs,
    JuliaLs,
    ClojureLsp,
    Elp,
    VueLs,
    SvelteLs,
    LldbDap,
    Rustfmt,
    Gofmt,
    Prettier,
    ClangFormat,
    Shfmt,
    PerlTidy,
    Nixfmt,
    Ruff,
    Sqlfluff,
    Stylua,
    Rubocop,
    PhpCsFixer,
    GoogleJavaFormat,
    Ktlint,
    Csharpier,
    CMakeFormat,
    Xmllint,
    Zig,
    Terraform,
    Scalafmt,
    Fourmolu,
    Jlfmt,
    Cljfmt,
    Efmt,
}

/// What a tool is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolPurpose {
    LanguageServer,
    Formatter,
    DebugAdapter,
}

include!("tool_impl.rs");
include!("tool_impl_more.rs");

// Provisioning plans and the install engine are split across included files so
// each source file stays within the project limit without changing behaviour.
include!("plan.rs");
include!("install.rs");
include!("download.rs");
include!("runtimes.rs");
include!("remote.rs");
include!("toolchains.rs");
include!("archive.rs");
include!("hash.rs");
include!("status.rs");
include!("status_types.rs");
include!("registry.rs");
include!("discovery.rs");
include!("paths.rs");
include!("env.rs");
include!("attempts_more.rs");
include!("attempts_native.rs");

#[cfg(test)]
mod tests {
    include!("tests_1.rs");
    include!("tests_2.rs");
    include!("tests_3.rs");
    include!("tests_4.rs");
    include!("tests_5.rs");
}
