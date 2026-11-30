impl Tool {
    /// A rough download size for a managed install, when Kemori runs one.
    ///
    /// Used to warn about a large download before it starts. It is an estimate,
    /// not a promise: the archive a distribution serves can change.
    pub fn estimated_download_bytes(self) -> Option<u64> {
        match self {
            Tool::SwiftLs if swift_toolchain().is_some() => Some(1_150_000_000),
            Tool::DartAnalyzer if dart_sdk_asset().is_some() => Some(240_000_000),
            Tool::DartDebug if dart_sdk_asset().is_some() => Some(240_000_000),
            Tool::ElixirLs if bob_platform().is_some() => Some(90_000_000),
            Tool::KotlinLs => Some(260_000_000),
            Tool::Jdtls => Some(260_000_000),
            Tool::OmniSharp => Some(280_000_000),
            Tool::LuaLs => Some(15_000_000),
            Tool::Debugpy => Some(6_000_000),
            Tool::JsDebug if locate("node").is_none() => Some(75_000_000),
            Tool::JsDebug => Some(1_500_000),
            Tool::Netcoredbg => Some(3_500_000),
            Tool::JavaDebug => Some(3_000_000),
            Tool::PhpCsFixer => Some(4_000_000),
            Tool::GoogleJavaFormat if google_java_format_asset().is_some() => Some(34_000_000),
            Tool::Ktlint => Some(72_000_000),
            Tool::Lemminx if lemminx_asset().is_some() => Some(20_000_000),
            Tool::ZigLs if zls_asset().is_some() => Some(5_000_000),
            Tool::TerraformLs if go_platform().is_some() && locate("go").is_none() => {
                Some(70_000_000)
            }
            Tool::Scalafmt if scalafmt_asset().is_some() => Some(16_000_000),
            Tool::Fourmolu if fourmolu_asset().is_some() => Some(15_000_000),
            Tool::ClojureLsp if clojure_lsp_asset().is_some() => Some(40_000_000),
            Tool::Cljfmt if cljfmt_asset().is_some() => Some(12_000_000),
            Tool::Elp if elp_asset().is_some() => Some(43_000_000),
            Tool::Efmt if efmt_asset().is_some() => Some(6_000_000),
            Tool::Csharpier if locate("dotnet").is_none() => Some(280_000_000),
            Tool::Csharpier => Some(20_000_000),
            Tool::Rdbg => Some(2_000_000),
            Tool::PhpDebug if locate("node").is_none() => Some(75_000_000),
            Tool::PhpDebug => Some(2_000_000),
            // clangd's self-contained bundle, including its clang resource
            // headers, is about 120 MB per platform.
            Tool::Clangd if clangd_asset().is_some() && !libc_is_musl() => Some(120_000_000),
            // Go's official archive is about 70 MB.
            Tool::Gopls | Tool::Sqls | Tool::Gofmt if go_platform().is_some() => Some(70_000_000),
            Tool::Dlv if go_platform().is_some() => Some(70_000_000),
            _ => None,
        }
    }

    /// A precise, actionable reason a tool is not usable, for Language Setup.
    ///
    /// Unlike [`Tool::install_hint`] this distinguishes "Kemori can install this",
    /// "this platform is unsupported", and "a prerequisite is missing", so the
    /// UI never tells the user to install something Kemori would do itself.
    pub fn setup_reason(self) -> String {
        if can_install(self) {
            let mut reason = self.install_hint().to_string();
            if let Some(bytes) = self.estimated_download_bytes() {
                reason.push_str(&format!(" (about {})", human_bytes(bytes)));
            }
            return reason;
        }
        match self {
            Tool::SwiftLs if swift_toolchain().is_none() => "no Swift toolchain is published for \
                 this platform (musl or a non-Linux host); install the Swift toolchain manually \
                 and Kemori will use it"
                .to_string(),
            Tool::SwiftLs if locate("gpg").is_none() => {
                "install `gnupg` so Kemori can verify the Swift toolchain signature".to_string()
            }
            Tool::SwiftLs => {
                // `can_install` was false for another reason: a library the
                // toolchain needs is missing.
                let missing = swift_missing_libs();
                let hint = if distro_is_arch() {
                    " (on Arch: `libxml2-legacy`)"
                } else {
                    ""
                };
                format!(
                    "the Swift toolchain needs {}{hint} from your distribution; install it and \
                     Kemori can install Swift",
                    missing.join(", ")
                )
            }
            Tool::GoogleJavaFormat if google_java_format_asset().is_none() => "no native \
                 google-java-format build is published for this platform; install it from its \
                 releases or your package manager"
                .to_string(),
            Tool::Lemminx if lemminx_asset().is_none() => {
                "no native LemMinX build is published \
                 for this platform; install it from the vscode-xml releases or your package manager"
                    .to_string()
            }
            Tool::ZigLs if zls_asset().is_none() => {
                "no native zls build is published for this platform; install zls from its releases \
                 or your package manager"
                    .to_string()
            }
            Tool::Scalafmt if scalafmt_asset().is_none() => {
                "no native scalafmt build is published for this platform; install scalafmt from \
                 its releases or your package manager"
                    .to_string()
            }
            Tool::Fourmolu if fourmolu_asset().is_none() => {
                "no native fourmolu build is published for this platform; install fourmolu from \
                 its releases or your package manager"
                    .to_string()
            }
            Tool::ClojureLsp if clojure_lsp_asset().is_none() => {
                "no native clojure-lsp build is published for this platform; install clojure-lsp \
                 from its releases or your package manager"
                    .to_string()
            }
            Tool::Cljfmt if cljfmt_asset().is_none() => {
                "no native cljfmt build is published for this platform; install cljfmt from its \
                 releases or your package manager"
                    .to_string()
            }
            Tool::Elp if elp_asset().is_none() => {
                "no native ELP build is published for this platform; install ELP from its releases"
                    .to_string()
            }
            Tool::Efmt if efmt_asset().is_none() => {
                "no native efmt build is published for this platform; install efmt from its \
                 releases or `cargo install efmt`"
                    .to_string()
            }
            Tool::ElixirLs => "no Erlang/Elixir build is published for this platform; install \
                 Erlang and Elixir and Kemori will use ElixirLS"
                .to_string(),
            Tool::PerlLs | Tool::Pls if locate("perl").is_none() => {
                "install Perl and Kemori can set up its language server automatically".to_string()
            }
            _ => {
                let missing = self.missing_prerequisites();
                if missing.is_empty() {
                    self.install_hint().to_string()
                } else {
                    format!("needs {} — {}", missing.join(" or "), self.install_hint())
                }
            }
        }
    }

    /// The tool for a language and purpose, if Kemori knows one.
    pub fn for_language(language: LanguageId, purpose: ToolPurpose) -> Option<Tool> {
        Tool::ALL
            .iter()
            .copied()
            .find(|tool| tool.serves(language) && tool.purpose() == purpose)
    }

    /// The first language server for `language` that is installed and usable.
    ///
    /// A language may have more than one candidate server — Perl has PLS and
    /// `Perl::LanguageServer` — so Kemori picks the first *available* one in
    /// preference order rather than committing to a single tool.
    pub fn available_server(language: LanguageId, tools: &ToolRegistry) -> Option<Tool> {
        Tool::ALL.iter().copied().find(|tool| {
            tool.serves(language)
                && tool.purpose() == ToolPurpose::LanguageServer
                && tools.available(*tool)
        })
    }

    /// The first installed debug adapter for `language`.
    pub fn available_debug_adapter(language: LanguageId, tools: &ToolRegistry) -> Option<Tool> {
        Tool::ALL.iter().copied().find(|tool| {
            tool.serves(language)
                && tool.purpose() == ToolPurpose::DebugAdapter
                && tools.available(*tool)
        })
    }

    /// The first language server for `language` that Kemori could install.
    pub fn installable_server(language: LanguageId, tools: &ToolRegistry) -> Option<Tool> {
        Tool::ALL.iter().copied().find(|tool| {
            tool.serves(language)
                && tool.purpose() == ToolPurpose::LanguageServer
                && !tools.available(*tool)
                && can_install(*tool)
        })
    }

    /// The preferred install command, when one exists.
    ///
    /// This is the human-facing headline command, used to describe the tool;
    /// the actual install uses [`Tool::install_attempts`], which picks a
    /// self-contained, user-local strategy.
    pub fn install_command(self) -> Option<(&'static str, &'static [&'static str])> {
        match self {
            Tool::RustAnalyzer => Some(("rustup", &["component", "add", "rust-analyzer"])),
            Tool::Rustfmt => Some(("rustup", &["component", "add", "rustfmt"])),
            Tool::Pylsp => Some(("pipx", &["install", PYTHON_LSP_SPEC])),
            Tool::Debugpy => Some(("pipx", &["install", DEBUGPY_SPEC])),
            Tool::BashLs => Some(("npm", &["install", "-g", BASH_LS_SPEC])),
            Tool::TypeScriptLs => Some((
                "npm",
                &["install", "-g", TYPESCRIPT_LS_SPEC, TYPESCRIPT_SPEC],
            )),
            // `clangd`, `phpactor`, `lua-language-server`, Kotlin, Dart, Elixir,
            // Swift and Go tooling are installed by Kemori's own managed plans.
            Tool::Clangd => None,
            Tool::Phpactor => None,
            Tool::LuaLs => None,
            Tool::KotlinLs => None,
            // Go tooling is installed by Kemori's managed plan, which provisions
            // Go itself when it is missing.
            Tool::Gopls | Tool::Sqls => None,
            Tool::Dlv => None,
            Tool::JsDebug => None,
            Tool::Netcoredbg => None,
            Tool::JavaDebug => None,
            Tool::Rdbg => None,
            Tool::PhpDebug => None,
            // `solargraph` installs into a Kemori-private gem home.
            Tool::RubyLs => None,
            // `asm-lsp` uses a prebuilt release, falling back to `cargo`.
            Tool::AsmLsp => None,
            // Perl, Dart, Elixir and Swift servers are installed by Kemori's own
            // plans rather than a single package-manager command.
            Tool::PerlLs
            | Tool::Pls
            | Tool::DartAnalyzer
            | Tool::DartDebug
            | Tool::ElixirLs
            | Tool::SwiftLs => None,
            // `jdtls` and `OmniSharp` are installed by Kemori's own managed
            // download plan rather than a single package-manager command.
            Tool::Jdtls | Tool::OmniSharp => None,
            Tool::HtmlLs | Tool::CssLs => {
                Some(("npm", &["install", "-g", VSCODE_LANGSERVERS_SPEC]))
            }
            Tool::DockerfileLs => Some(("npm", &["install", "-g", DOCKERFILE_LS_SPEC])),
            Tool::CMakeLs => Some((
                "cargo",
                &["install", "neocmakelsp", "--version", NEOCMAKELSP_VERSION],
            )),
            Tool::Protols => Some((
                "cargo",
                &["install", "protols", "--version", PROTOLS_VERSION],
            )),
            Tool::SolidityLs => Some(("npm", &["install", "-g", SOLIDITY_LS_SPEC])),
            Tool::VueLs => Some(("npm", &["install", "-g", VUE_LS_SPEC])),
            Tool::SvelteLs => Some(("npm", &["install", "-g", SVELTE_LS_SPEC])),
            Tool::CMakeFormat => Some(("pipx", &["install", CMAKELANG_SPEC])),
            Tool::Gofmt => None,
            Tool::Prettier => Some((
                "npm",
                &[
                    "install",
                    "-g",
                    PRETTIER_SPEC,
                    PRETTIER_SOLIDITY_SPEC,
                    PRETTIER_SVELTE_SPEC,
                ],
            )),
            Tool::Ruff => Some(("pipx", &["install", RUFF_SPEC])),
            Tool::Sqlfluff => Some(("pipx", &["install", SQLFLUFF_SPEC])),
            Tool::Stylua => Some(("cargo", &["install", "stylua", "--version", STYLUA_VERSION])),
            Tool::Rubocop => Some((
                "gem",
                &[
                    "install",
                    "--no-document",
                    "--version",
                    RUBOCOP_VERSION,
                    "rubocop",
                ],
            )),
            // PHP-CS-Fixer, google-java-format, ktlint and csharpier are
            // verified single-file or managed-runtime installs rather than a
            // single package-manager command.
            Tool::PhpCsFixer | Tool::GoogleJavaFormat | Tool::Ktlint | Tool::Csharpier => None,
            Tool::Shfmt => None,
            // `clang-format`, `perltidy` and `nixfmt` ship with their language
            // toolchains or distributions.
            Tool::ClangFormat | Tool::PerlTidy | Tool::Nixfmt => None,
            // `nil` is installed by Kemori's managed Nix profile plan.
            Tool::Nil => None,
            Tool::LldbDap => None,
            // LemMinX is a managed download; xmllint ships with libxml2.
            Tool::Lemminx | Tool::Xmllint => None,
            Tool::ZigLs | Tool::Zig => None,
            Tool::TerraformLs | Tool::Terraform => None,
            // The R language server is an R package, not a standalone binary;
            // Kemori does not provision an R runtime or write to its libraries.
            Tool::RLanguageServer => None,
            // Metals is a launcher backed by a JVM, Coursier and Bloop. Kemori
            // discovers an existing install rather than provisioning that stack.
            Tool::Metals => None,
            Tool::Scalafmt => None,
            // HLS is distributed through ghcup/Cabal/Stack and needs a matching
            // GHC; Kemori discovers an existing install rather than pinning one.
            Tool::HaskellLs => None,
            Tool::Fourmolu => None,
            // LanguageServer.jl and jlfmt are Julia packages/apps; Kemori
            // discovers an existing Julia runtime instead of provisioning one.
            Tool::JuliaLs => None,
            Tool::Jlfmt => None,
            Tool::ClojureLsp => None,
            Tool::Cljfmt => None,
            Tool::Elp => None,
            Tool::Efmt => None,
        }
    }

    /// Programs this tool needs before it can be installed, so Kemori can explain
    /// when a whole toolchain is missing.
    pub fn prerequisites(self) -> &'static [&'static str] {
        match self {
            Tool::RustAnalyzer | Tool::Rustfmt => &["rustup"],
            // `gopls`/`sqls`/`shfmt` are installed by Kemori's own plan, which
            // provisions the official Go toolchain when none is present.
            Tool::Gopls | Tool::Gofmt | Tool::Sqls | Tool::Shfmt => &[],
            Tool::Dlv => &[],
            Tool::JsDebug => &[],
            Tool::Netcoredbg => &[],
            Tool::JavaDebug => &["jdtls"],
            Tool::Rdbg => &["gem"],
            Tool::PhpDebug => &[],
            Tool::Pylsp => &["python3"],
            Tool::Debugpy => &["python3"],
            Tool::LldbDap => &[],
            // Kemori can provision Node.js itself, so npm is not a hard
            // prerequisite. The install plan checks for `curl` and an archive
            // tool before offering the managed runtime.
            Tool::BashLs | Tool::TypeScriptLs => &[],
            Tool::HtmlLs | Tool::CssLs => &[],
            Tool::DockerfileLs => &[],
            Tool::CMakeLs => &[],
            Tool::Protols => &[],
            Tool::SolidityLs => &[],
            Tool::VueLs => &[],
            Tool::SvelteLs => &[],
            Tool::ZigLs => &[],
            Tool::Zig => &[],
            Tool::TerraformLs => &[],
            Tool::Terraform => &[],
            Tool::RLanguageServer => &["Rscript"],
            Tool::Metals => &[],
            Tool::Scalafmt => &[],
            Tool::HaskellLs => &[],
            Tool::Fourmolu => &[],
            Tool::JuliaLs => &[],
            Tool::Jlfmt => &["julia"],
            Tool::ClojureLsp => &[],
            Tool::Cljfmt => &[],
            Tool::Elp => &[],
            Tool::Efmt => &[],
            Tool::CMakeFormat => &["python3"],
            Tool::Lemminx => &[],
            Tool::Xmllint => &["xmllint"],
            // `jdtls` is a Python launcher script.
            Tool::Jdtls => &["python3"],
            // `clangd` uses a self-contained bundle; `phpactor` needs only a PHP
            // runtime; `asm-lsp` uses a prebuilt release.
            Tool::Clangd | Tool::OmniSharp => &[],
            Tool::Phpactor => &["php"],
            Tool::LuaLs => &[],
            // The dedicated JDK 21 is provided by Kemori's managed download plan,
            // so no system Java is required.
            Tool::KotlinLs => &[],
            // `solargraph` installs into a Kemori-private gem home but still needs
            // a system Ruby.
            Tool::RubyLs => &["gem"],
            Tool::AsmLsp => &[],
            Tool::PerlLs | Tool::Pls => &["perl"],
            // Dart, Erlang/Elixir and the Swift toolchain are provided by
            // Kemori's managed download plans.
            Tool::DartAnalyzer | Tool::DartDebug | Tool::ElixirLs | Tool::SwiftLs => &[],
            // Nix tooling comes from Nix itself; Kemori never installs a package
            // manager for it.
            Tool::Nil | Tool::Nixfmt => &["nix"],
            // Formatters.
            Tool::Prettier => &[],
            Tool::ClangFormat | Tool::PerlTidy => &[],
            // Ruff and SQLFluff install into Kemori's isolated Python
            // environment, but still need an interpreter.
            Tool::Ruff | Tool::Sqlfluff => &["python3"],
            Tool::Rubocop => &["gem"],
            Tool::PhpCsFixer => &["php"],
            // `stylua` can bootstrap Rust through the verified `rustup-init`;
            // google-java-format is a self-contained native binary.
            Tool::Stylua | Tool::GoogleJavaFormat => &[],
            // ktlint's launcher runs java; csharpier can bootstrap the .NET SDK.
            Tool::Ktlint => &["java"],
            Tool::Csharpier => &[],
        }
    }

    /// The prerequisites that are not present.
    pub fn missing_prerequisites(self) -> Vec<&'static str> {
        self.prerequisites()
            .iter()
            .copied()
            .filter(|program| locate(program).is_none())
            .collect()
    }

    /// The ordered strategies Kemori will try to install this tool.
    ///
    /// Each attempt is a short command sequence; Kemori re-probes the tool after
    /// every attempt and stops at the first that yields a working binary. Every
    /// strategy is self-contained and targets a location the user can write to
    /// — a Kemori-managed Python virtualenv or npm prefix, `--user` installs, or
    /// the official `rustup` installer — so a missing permission or a Python
    /// without `pip` never blocks provisioning.
    pub fn install_attempts(self) -> Vec<InstallAttempt> {
        match self {
            Tool::RustAnalyzer => component_attempts("rust-analyzer"),
            Tool::Rustfmt => component_attempts("rustfmt"),
            // Go tooling installs with `go install`, provisioning the official
            // Go toolchain when none is present.
            Tool::Gopls => go_attempts(&[GOPLS_SPEC]),
            Tool::Dlv => go_attempts(&[DLV_SPEC]),
            Tool::JsDebug => js_debug_attempts(),
            Tool::Netcoredbg => netcoredbg_attempts(),
            Tool::JavaDebug => java_debug_attempts(),
            Tool::Rdbg => rdbg_attempts(),
            Tool::PhpDebug => php_debug_attempts(),
            Tool::Pylsp => python_attempts(),
            Tool::Debugpy => debugpy_attempts(),
            Tool::BashLs => npm_attempts(&[BASH_LS_SPEC]),
            Tool::TypeScriptLs => npm_attempts(&[TYPESCRIPT_LS_SPEC, TYPESCRIPT_SPEC]),
            // The clangd project publishes a small, self-contained bundle, so
            // Kemori does not need a full LLVM toolchain.
            Tool::Clangd => clangd_attempts(),
            // `phpactor` is a single phar; Kemori downloads it directly and only
            // needs a PHP runtime, not Composer.
            Tool::Phpactor => phpactor_attempts(),
            // `lua-language-server` ships a self-contained, runtime-free archive
            // per platform, so Kemori manages it like the JDK and OmniSharp.
            Tool::LuaLs => lua_ls_attempts(),
            // `kotlin-language-server` needs a JDK whose version its bundled
            // compiler understands, so Kemori installs a dedicated JDK 21.
            Tool::KotlinLs => kotlin_ls_attempts(),
            Tool::Sqls => go_attempts(&[SQLS_SPEC]),
            // `solargraph` installs into a Kemori-private gem home when a system
            // Ruby is available.
            Tool::RubyLs => ruby_attempts(),
            // A prebuilt `asm-lsp` release where one exists, otherwise `cargo`
            // (bootstrapping the Rust toolchain when needed).
            Tool::AsmLsp => asm_lsp_attempts(),
            // The Dart SDK is self-contained and managed by Kemori.
            Tool::DartAnalyzer => dart_sdk_attempts(),
            Tool::DartDebug => dart_sdk_attempts(),
            // `Perl::LanguageServer` bootstraps cpanm and installs into an
            // isolated local::lib.
            Tool::PerlLs => perl_attempts(),
            // PLS has no `Coro` dependency, so it is the preferred server.
            Tool::Pls => pls_attempts(),
            // Erlang/OTP, Elixir and ElixirLS are installed as one toolchain.
            Tool::ElixirLs => elixir_ls_attempts(),
            // The Swift toolchain is GPG-verified and only offered where
            // swift.org publishes a build for the running distribution.
            Tool::SwiftLs => swift_attempts(),
            Tool::Jdtls => jdtls_attempts(),
            Tool::OmniSharp => omnisharp_attempts(),
            Tool::HtmlLs | Tool::CssLs => npm_attempts(&[VSCODE_LANGSERVERS_SPEC]),
            Tool::DockerfileLs => npm_attempts(&[DOCKERFILE_LS_SPEC]),
            Tool::CMakeLs => cargo_attempts("neocmakelsp", NEOCMAKELSP_VERSION),
            Tool::Protols => cargo_attempts("protols", PROTOLS_VERSION),
            Tool::SolidityLs => npm_attempts(&[SOLIDITY_LS_SPEC]),
            Tool::VueLs => npm_attempts(&[VUE_LS_SPEC]),
            Tool::SvelteLs => npm_attempts(&[SVELTE_LS_SPEC]),
            Tool::ZigLs => zls_attempts(),
            Tool::Zig => Vec::new(),
            Tool::TerraformLs => go_attempts(&[TERRAFORM_LS_SPEC]),
            Tool::Terraform => Vec::new(),
            // `languageserver` installs from CRAN into the user's R library.
            // Kemori deliberately does not manage that because it needs an R
            // toolchain and would mutate the user's library tree.
            Tool::RLanguageServer => Vec::new(),
            // Metals needs a JVM, Coursier, Bloop and the Metals launcher. An
            // existing install is used; provisioning that whole stack is out of
            // scope and would be far heavier than the editor.
            Tool::Metals => Vec::new(),
            Tool::Scalafmt => scalafmt_attempts(),
            // HLS needs a matching GHC and the project's build tool; an existing
            // ghcup/Cabal/Stack install is used instead of provisioning that stack.
            Tool::HaskellLs => Vec::new(),
            Tool::Fourmolu => fourmolu_attempts(),
            // Julia's server and formatter are packages inside the user's Julia
            // installation; there is no standalone artifact to provision.
            Tool::JuliaLs => Vec::new(),
            Tool::Jlfmt => Vec::new(),
            Tool::ClojureLsp => clojure_lsp_attempts(),
            Tool::Cljfmt => cljfmt_attempts(),
            Tool::Elp => elp_attempts(),
            Tool::Efmt => efmt_attempts(),
            Tool::CMakeFormat => python_package_attempts(CMAKELANG_SPEC),
            Tool::Lemminx => lemminx_attempts(),
            Tool::Xmllint => Vec::new(),
            // `gofmt` ships with Go, so Kemori provisions the toolchain.
            Tool::Gofmt => go_toolchain_attempts(),
            Tool::Prettier => {
                npm_attempts(&[PRETTIER_SPEC, PRETTIER_SOLIDITY_SPEC, PRETTIER_SVELTE_SPEC])
            }
            Tool::Ruff => python_package_attempts(RUFF_SPEC),
            Tool::Sqlfluff => python_package_attempts(SQLFLUFF_SPEC),
            Tool::Stylua => cargo_attempts("stylua", STYLUA_VERSION),
            Tool::Rubocop => gem_attempts("rubocop", RUBOCOP_VERSION),
            Tool::PhpCsFixer => php_cs_fixer_attempts(),
            Tool::GoogleJavaFormat => google_java_format_attempts(),
            Tool::Ktlint => ktlint_attempts(),
            Tool::Csharpier => csharpier_attempts(),
            Tool::Shfmt => go_attempts(&[SHFMT_SPEC]),
            // `nil` has no prebuilt assets; a pinned nixpkgs revision is the
            // only exact, integrity-checked source.
            Tool::Nil => nix_attempts("nil"),
            // `clang-format` and `perltidy` ship with their toolchains;
            // `nixfmt` comes from the same pinned nixpkgs revision as `nil`.
            Tool::Nixfmt => nix_attempts("nixfmt"),
            Tool::ClangFormat | Tool::PerlTidy => Vec::new(),
            Tool::LldbDap => Vec::new(),
        }
    }
}
