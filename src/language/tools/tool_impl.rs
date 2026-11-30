impl Tool {
    /// Every tool Kemori looks for, in the order it is presented.
    pub const ALL: &'static [Tool] = &[
        Tool::RustAnalyzer,
        Tool::Gopls,
        Tool::Dlv,
        Tool::JsDebug,
        Tool::Netcoredbg,
        Tool::JavaDebug,
        Tool::Rdbg,
        Tool::PhpDebug,
        Tool::Pylsp,
        Tool::Debugpy,
        Tool::BashLs,
        Tool::TypeScriptLs,
        Tool::Clangd,
        Tool::Jdtls,
        Tool::OmniSharp,
        Tool::KotlinLs,
        Tool::Phpactor,
        Tool::LuaLs,
        Tool::Nil,
        Tool::Sqls,
        Tool::RubyLs,
        Tool::AsmLsp,
        // PLS is preferred over Perl::LanguageServer: it has no `Coro`
        // dependency, so it builds on current Perls.
        Tool::Pls,
        Tool::PerlLs,
        Tool::DartAnalyzer,
        Tool::DartDebug,
        Tool::ElixirLs,
        Tool::SwiftLs,
        Tool::HtmlLs,
        Tool::CssLs,
        Tool::DockerfileLs,
        Tool::CMakeLs,
        Tool::Lemminx,
        Tool::Protols,
        Tool::SolidityLs,
        Tool::ZigLs,
        Tool::TerraformLs,
        Tool::RLanguageServer,
        Tool::Metals,
        Tool::HaskellLs,
        Tool::JuliaLs,
        Tool::ClojureLsp,
        Tool::Elp,
        Tool::VueLs,
        Tool::SvelteLs,
        Tool::LldbDap,
        Tool::Rustfmt,
        Tool::Gofmt,
        Tool::Prettier,
        Tool::ClangFormat,
        Tool::Shfmt,
        Tool::PerlTidy,
        Tool::Nixfmt,
        Tool::Ruff,
        Tool::Sqlfluff,
        Tool::Stylua,
        Tool::Rubocop,
        Tool::PhpCsFixer,
        Tool::GoogleJavaFormat,
        Tool::Ktlint,
        Tool::Csharpier,
        Tool::CMakeFormat,
        Tool::Xmllint,
        Tool::Zig,
        Tool::Terraform,
        Tool::Scalafmt,
        Tool::Fourmolu,
        Tool::Jlfmt,
        Tool::Cljfmt,
        Tool::Efmt,
    ];

    pub fn program(self) -> &'static str {
        match self {
            Tool::RustAnalyzer => "rust-analyzer",
            Tool::Gopls => "gopls",
            Tool::Dlv => "dlv",
            Tool::JsDebug => "js-debug-dap",
            Tool::Netcoredbg => "netcoredbg",
            Tool::JavaDebug => "java-debug",
            Tool::Rdbg => "rdbg",
            Tool::PhpDebug => "php-debug-dap",
            Tool::Pylsp => "pylsp",
            Tool::Debugpy => "debugpy",
            Tool::BashLs => "bash-language-server",
            Tool::TypeScriptLs => "typescript-language-server",
            Tool::Clangd => "clangd",
            Tool::Jdtls => "jdtls",
            Tool::OmniSharp => "OmniSharp",
            Tool::KotlinLs => "kotlin-language-server",
            Tool::Phpactor => "phpactor",
            Tool::LuaLs => "lua-language-server",
            Tool::Nil => "nil",
            Tool::Sqls => "sqls",
            Tool::RubyLs => "solargraph",
            Tool::AsmLsp => "asm-lsp",
            // `Perl::LanguageServer` has no installed script; it is launched
            // through `perl`. PLS is a normal executable.
            Tool::PerlLs => "perl",
            Tool::Pls => "pls",
            Tool::DartAnalyzer => "dart",
            Tool::DartDebug => "dart",
            Tool::ElixirLs => "elixir-ls",
            Tool::SwiftLs => "sourcekit-lsp",
            Tool::HtmlLs => "vscode-html-language-server",
            Tool::CssLs => "vscode-css-language-server",
            Tool::DockerfileLs => "docker-langserver",
            Tool::CMakeLs => "neocmakelsp",
            Tool::Lemminx => "lemminx",
            Tool::Protols => "protols",
            Tool::SolidityLs => "nomicfoundation-solidity-language-server",
            Tool::ZigLs => "zls",
            Tool::TerraformLs => "terraform-ls",
            Tool::RLanguageServer => "Rscript",
            Tool::Metals => "metals",
            Tool::HaskellLs => "haskell-language-server-wrapper",
            Tool::JuliaLs => "julia",
            Tool::ClojureLsp => "clojure-lsp",
            Tool::Elp => "elp",
            Tool::VueLs => "vue-language-server",
            Tool::SvelteLs => "svelteserver",
            Tool::LldbDap => "lldb-dap",
            Tool::Rustfmt => "rustfmt",
            Tool::Gofmt => "gofmt",
            Tool::Prettier => "prettier",
            Tool::ClangFormat => "clang-format",
            Tool::Shfmt => "shfmt",
            Tool::PerlTidy => "perltidy",
            Tool::Nixfmt => "nixfmt",
            Tool::Ruff => "ruff",
            Tool::Sqlfluff => "sqlfluff",
            Tool::Stylua => "stylua",
            Tool::Rubocop => "rubocop",
            Tool::PhpCsFixer => "php-cs-fixer",
            Tool::GoogleJavaFormat => "google-java-format",
            Tool::Ktlint => "ktlint",
            Tool::Csharpier => "csharpier",
            Tool::CMakeFormat => "cmake-format",
            Tool::Xmllint => "xmllint",
            Tool::Zig => "zig",
            Tool::Terraform => "terraform",
            Tool::Scalafmt => "scalafmt",
            Tool::Fourmolu => "fourmolu",
            Tool::Jlfmt => "jlfmt",
            Tool::Cljfmt => "cljfmt",
            Tool::Efmt => "efmt",
        }
    }

    /// Additional executable names a tool may be installed under.
    ///
    /// Some ecosystems ship different launcher names depending on how the tool
    /// was installed (for example ElixirLS's `language_server.sh` release
    /// script versus the `elixir-ls` binary packaged by Homebrew/Mason). Kemori
    /// probes every name so an existing install is still found.
    pub fn candidates(self) -> &'static [&'static str] {
        match self {
            Tool::ElixirLs => &["language_server.sh", "language_server.bat"],
            Tool::LldbDap => &["lldb-vscode"],
            Tool::HaskellLs => &["haskell-language-server"],
            Tool::Lemminx => &[
                "lemminx-linux-x86_64",
                "lemminx-linux-aarch_64",
                "lemminx-osx-x86_64",
                "lemminx-osx-aarch_64",
            ],
            _ => &[],
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Tool::RustAnalyzer => "rust-analyzer",
            Tool::Gopls => "gopls",
            Tool::Dlv => "dlv",
            Tool::JsDebug => "js-debug-dap",
            Tool::Netcoredbg => "netcoredbg",
            Tool::JavaDebug => "java-debug",
            Tool::Rdbg => "rdbg",
            Tool::PhpDebug => "php-debug-dap",
            Tool::Pylsp => "pylsp",
            Tool::Debugpy => "debugpy",
            Tool::BashLs => "bash-language-server",
            Tool::TypeScriptLs => "typescript-language-server",
            Tool::Clangd => "clangd",
            Tool::Jdtls => "jdtls",
            Tool::OmniSharp => "omnisharp",
            Tool::KotlinLs => "kotlin-language-server",
            Tool::Phpactor => "phpactor",
            Tool::LuaLs => "lua-language-server",
            Tool::Nil => "nil",
            Tool::Sqls => "sqls",
            Tool::RubyLs => "solargraph",
            Tool::AsmLsp => "asm-lsp",
            Tool::PerlLs => "perl-language-server",
            Tool::Pls => "pls",
            Tool::DartAnalyzer => "dart",
            Tool::DartDebug => "dart",
            Tool::ElixirLs => "elixir-ls",
            Tool::SwiftLs => "sourcekit-lsp",
            Tool::HtmlLs => "vscode-html-language-server",
            Tool::CssLs => "vscode-css-language-server",
            Tool::DockerfileLs => "dockerfile-language-server",
            Tool::CMakeLs => "neocmakelsp",
            Tool::Lemminx => "lemminx",
            Tool::Protols => "protols",
            Tool::SolidityLs => "nomicfoundation-solidity-language-server",
            Tool::ZigLs => "zls",
            Tool::TerraformLs => "terraform-ls",
            Tool::RLanguageServer => "Rscript",
            Tool::Metals => "metals",
            Tool::HaskellLs => "haskell-language-server-wrapper",
            Tool::JuliaLs => "julia",
            Tool::ClojureLsp => "clojure-lsp",
            Tool::Elp => "elp",
            Tool::VueLs => "vue-language-server",
            Tool::SvelteLs => "svelteserver",
            Tool::LldbDap => "lldb-dap",
            Tool::Rustfmt => "rustfmt",
            Tool::Gofmt => "gofmt",
            Tool::Prettier => "prettier",
            Tool::ClangFormat => "clang-format",
            Tool::Shfmt => "shfmt",
            Tool::PerlTidy => "perltidy",
            Tool::Nixfmt => "nixfmt",
            Tool::Ruff => "ruff",
            Tool::Sqlfluff => "sqlfluff",
            Tool::Stylua => "stylua",
            Tool::Rubocop => "rubocop",
            Tool::PhpCsFixer => "php-cs-fixer",
            Tool::GoogleJavaFormat => "google-java-format",
            Tool::Ktlint => "ktlint",
            Tool::Csharpier => "csharpier",
            Tool::CMakeFormat => "cmake-format",
            Tool::Xmllint => "xmllint",
            Tool::Zig => "zig",
            Tool::Terraform => "terraform",
            Tool::Scalafmt => "scalafmt",
            Tool::Fourmolu => "fourmolu",
            Tool::Jlfmt => "jlfmt",
            Tool::Cljfmt => "cljfmt",
            Tool::Efmt => "efmt",
        }
    }

    pub fn language(self) -> LanguageId {
        match self {
            Tool::RustAnalyzer | Tool::Rustfmt => LanguageId::Rust,
            Tool::Gopls | Tool::Gofmt | Tool::Dlv => LanguageId::Go,
            Tool::Pylsp | Tool::Debugpy => LanguageId::Python,
            Tool::BashLs => LanguageId::Shell,
            Tool::TypeScriptLs => LanguageId::TypeScript,
            Tool::JsDebug => LanguageId::TypeScript,
            Tool::Clangd => LanguageId::C,
            Tool::LldbDap => LanguageId::C,
            Tool::Jdtls => LanguageId::Java,
            Tool::JavaDebug => LanguageId::Java,
            Tool::OmniSharp => LanguageId::CSharp,
            Tool::Netcoredbg => LanguageId::CSharp,
            Tool::KotlinLs => LanguageId::Kotlin,
            Tool::Phpactor => LanguageId::Php,
            Tool::PhpDebug => LanguageId::Php,
            Tool::LuaLs => LanguageId::Lua,
            Tool::Nil | Tool::Nixfmt => LanguageId::Nix,
            Tool::Sqls => LanguageId::Sql,
            Tool::RubyLs => LanguageId::Ruby,
            Tool::Rdbg => LanguageId::Ruby,
            Tool::AsmLsp => LanguageId::Assembly,
            Tool::PerlLs => LanguageId::Perl,
            Tool::Pls => LanguageId::Perl,
            Tool::DartAnalyzer => LanguageId::Dart,
            Tool::DartDebug => LanguageId::Dart,
            Tool::ElixirLs => LanguageId::Elixir,
            Tool::SwiftLs => LanguageId::Swift,
            Tool::HtmlLs => LanguageId::Html,
            Tool::CssLs => LanguageId::Css,
            Tool::DockerfileLs => LanguageId::Dockerfile,
            Tool::CMakeLs => LanguageId::CMake,
            Tool::Lemminx => LanguageId::Xml,
            Tool::Protols => LanguageId::Protobuf,
            Tool::SolidityLs => LanguageId::Solidity,
            Tool::ZigLs => LanguageId::Zig,
            Tool::TerraformLs => LanguageId::Terraform,
            Tool::RLanguageServer => LanguageId::R,
            Tool::Metals => LanguageId::Scala,
            Tool::HaskellLs => LanguageId::Haskell,
            Tool::JuliaLs => LanguageId::Julia,
            Tool::ClojureLsp => LanguageId::Clojure,
            Tool::Elp => LanguageId::Erlang,
            Tool::VueLs => LanguageId::Vue,
            Tool::SvelteLs => LanguageId::Svelte,
            Tool::Prettier => LanguageId::JavaScript,
            Tool::ClangFormat => LanguageId::C,
            Tool::Shfmt => LanguageId::Shell,
            Tool::PerlTidy => LanguageId::Perl,
            Tool::Ruff => LanguageId::Python,
            Tool::Sqlfluff => LanguageId::Sql,
            Tool::Stylua => LanguageId::Lua,
            Tool::Rubocop => LanguageId::Ruby,
            Tool::PhpCsFixer => LanguageId::Php,
            Tool::GoogleJavaFormat => LanguageId::Java,
            Tool::Ktlint => LanguageId::Kotlin,
            Tool::Csharpier => LanguageId::CSharp,
            Tool::CMakeFormat => LanguageId::CMake,
            Tool::Xmllint => LanguageId::Xml,
            Tool::Zig => LanguageId::Zig,
            Tool::Terraform => LanguageId::Terraform,
            Tool::Scalafmt => LanguageId::Scala,
            Tool::Fourmolu => LanguageId::Haskell,
            Tool::Jlfmt => LanguageId::Julia,
            Tool::Cljfmt => LanguageId::Clojure,
            Tool::Efmt => LanguageId::Erlang,
        }
    }

    /// Whether this tool serves `language`. The TypeScript server also handles
    /// JavaScript; clangd serves both C and C++.
    pub fn serves(self, language: LanguageId) -> bool {
        self.language() == language
            || (self == Tool::TypeScriptLs && language == LanguageId::JavaScript)
            || (self == Tool::JsDebug && language == LanguageId::JavaScript)
            || (self == Tool::Clangd && language == LanguageId::Cpp)
            || (self == Tool::ClangFormat && language == LanguageId::Cpp)
            || (self == Tool::ClangFormat && language == LanguageId::Protobuf)
            || (self == Tool::Prettier && language == LanguageId::Vue)
            || (self == Tool::Prettier && language == LanguageId::Svelte)
            || (self == Tool::LldbDap
                && matches!(language, LanguageId::C | LanguageId::Cpp | LanguageId::Rust))
            || (self == Tool::Prettier
                && matches!(
                    language,
                    LanguageId::TypeScript
                        | LanguageId::JavaScript
                        | LanguageId::Html
                        | LanguageId::Css
                        | LanguageId::Json
                        | LanguageId::Yaml
                        | LanguageId::Markdown
                        | LanguageId::Graphql
                        | LanguageId::Solidity
                ))
    }

    pub fn purpose(self) -> ToolPurpose {
        match self {
            Tool::RustAnalyzer
            | Tool::Gopls
            | Tool::Pylsp
            | Tool::BashLs
            | Tool::TypeScriptLs
            | Tool::Clangd
            | Tool::Jdtls
            | Tool::OmniSharp
            | Tool::KotlinLs
            | Tool::Phpactor
            | Tool::LuaLs
            | Tool::Nil
            | Tool::Sqls
            | Tool::RubyLs
            | Tool::AsmLsp
            | Tool::PerlLs
            | Tool::Pls
            | Tool::DartAnalyzer
            | Tool::ElixirLs
            | Tool::SwiftLs
            | Tool::HtmlLs
            | Tool::CssLs
            | Tool::DockerfileLs
            | Tool::CMakeLs
            | Tool::Lemminx
            | Tool::Protols
            | Tool::SolidityLs
            | Tool::ZigLs
            | Tool::TerraformLs
            | Tool::RLanguageServer
            | Tool::Metals
            | Tool::HaskellLs
            | Tool::JuliaLs
            | Tool::ClojureLsp
            | Tool::Elp
            | Tool::VueLs
            | Tool::SvelteLs => ToolPurpose::LanguageServer,
            Tool::Debugpy => ToolPurpose::DebugAdapter,
            Tool::Dlv => ToolPurpose::DebugAdapter,
            Tool::JsDebug => ToolPurpose::DebugAdapter,
            Tool::Netcoredbg => ToolPurpose::DebugAdapter,
            Tool::JavaDebug => ToolPurpose::DebugAdapter,
            Tool::Rdbg => ToolPurpose::DebugAdapter,
            Tool::PhpDebug => ToolPurpose::DebugAdapter,
            Tool::DartDebug => ToolPurpose::DebugAdapter,
            Tool::LldbDap => ToolPurpose::DebugAdapter,
            Tool::Rustfmt
            | Tool::Gofmt
            | Tool::Prettier
            | Tool::ClangFormat
            | Tool::Shfmt
            | Tool::PerlTidy
            | Tool::Nixfmt
            | Tool::Ruff
            | Tool::Sqlfluff
            | Tool::Stylua
            | Tool::Rubocop
            | Tool::PhpCsFixer
            | Tool::GoogleJavaFormat
            | Tool::Ktlint
            | Tool::Csharpier
            | Tool::CMakeFormat
            | Tool::Xmllint
            | Tool::Zig
            | Tool::Terraform
            | Tool::Scalafmt
            | Tool::Fourmolu
            | Tool::Jlfmt
            | Tool::Cljfmt
            | Tool::Efmt => ToolPurpose::Formatter,
        }
    }

    /// Arguments that make the tool print its version. `gofmt` has no version
    /// flag, so it is probed with no arguments against empty stdin.
    fn version_args(self) -> &'static [&'static str] {
        match self {
            Tool::RustAnalyzer
            | Tool::Rustfmt
            | Tool::Pylsp
            | Tool::Debugpy
            | Tool::BashLs
            | Tool::TypeScriptLs
            | Tool::Clangd
            | Tool::KotlinLs
            | Tool::Phpactor
            | Tool::LuaLs
            | Tool::Nil
            | Tool::Sqls
            | Tool::RubyLs
            | Tool::AsmLsp
            | Tool::PerlLs
            | Tool::Pls
            | Tool::DartAnalyzer
            | Tool::ElixirLs
            | Tool::SwiftLs
            | Tool::HtmlLs
            | Tool::CssLs
            | Tool::DockerfileLs
            | Tool::CMakeLs
            | Tool::Protols
            | Tool::SolidityLs
            | Tool::ZigLs
            | Tool::Prettier
            | Tool::ClangFormat
            | Tool::Shfmt
            | Tool::PerlTidy
            | Tool::Nixfmt
            | Tool::Ruff
            | Tool::Sqlfluff
            | Tool::Stylua
            | Tool::Rubocop
            | Tool::PhpCsFixer
            | Tool::GoogleJavaFormat
            | Tool::Ktlint
            | Tool::Csharpier
            | Tool::CMakeFormat
            | Tool::Xmllint => &["--version"],
            Tool::Gopls => &["version"],
            Tool::Dlv => &["version"],
            Tool::Netcoredbg => &["--version"],
            Tool::DartDebug => &["--version"],
            Tool::JavaDebug => &["--version"],
            Tool::Rdbg => &["--version"],
            // `jdtls` and `OmniSharp` have no `--version`; `--help` proves they
            // launch (and, for OmniSharp, that the .NET runtime is present).
            Tool::Jdtls | Tool::OmniSharp => &["--help"],
            Tool::LldbDap | Tool::JsDebug => &["--help"],
            Tool::Gofmt => &[],
            Tool::PhpDebug => &[],
            // LemMinX is a server binary with no version flag; it is probed by
            // starting it and confirming it stays up.
            Tool::Lemminx => &[],
            // The Zig toolchain uses `zig version`.
            Tool::Zig => &["version"],
            Tool::Terraform => &["version"],
            Tool::TerraformLs => &[],
            Tool::RLanguageServer => &["--version"],
            Tool::Metals => &["--version"],
            Tool::HaskellLs => &["--version"],
            Tool::JuliaLs => &["--version"],
            Tool::ClojureLsp => &["--version"],
            Tool::Elp => &["--version"],
            Tool::VueLs => &["--version"],
            Tool::SvelteLs => &["--version"],
            Tool::Scalafmt => &["--version"],
            Tool::Fourmolu => &["--version"],
            Tool::Jlfmt => &["--version"],
            Tool::Cljfmt => &["--version"],
            Tool::Efmt => &["--version"],
        }
    }

    /// Arguments that start this tool as a language server.
    pub fn server_args(self) -> &'static [&'static str] {
        match self {
            // `bash-language-server` needs its `start` subcommand.
            Tool::BashLs => &["start"],
            // `typescript-language-server` speaks stdio when asked.
            Tool::TypeScriptLs => &["--stdio"],
            // `OmniSharp` needs LSP mode and zero-based (LSP) positions.
            Tool::OmniSharp => &["-z", "--languageserver"],
            // `phpactor` speaks LSP through its `language-server` subcommand.
            Tool::Phpactor => &["language-server"],
            // `solargraph` needs its `stdio` subcommand.
            Tool::RubyLs => &["stdio"],
            // The Dart SDK's analysis server is launched as a subcommand.
            Tool::DartAnalyzer => &["language-server"],
            // `Perl::LanguageServer` has no installed script; it runs as a Perl
            // one-liner over stdio.
            Tool::PerlLs => &["-MPerl::LanguageServer", "-e", "Perl::LanguageServer->run"],
            // The extracted VS Code servers and neocmakelsp speak stdio.
            Tool::HtmlLs | Tool::CssLs | Tool::DockerfileLs => &["--stdio"],
            Tool::CMakeLs => &["stdio"],
            Tool::Protols => &["--stdio"],
            Tool::SolidityLs => &["--stdio"],
            Tool::TerraformLs => &["serve"],
            Tool::RLanguageServer => &["-e", "languageserver::run()"],
            Tool::HaskellLs => &["--lsp"],
            Tool::JuliaLs => &[
                "--startup-file=no",
                "--history-file=no",
                "-e",
                "using LanguageServer; runserver()",
            ],
            Tool::Elp => &["server"],
            Tool::VueLs => &["--stdio"],
            Tool::SvelteLs => &["--stdio"],
            _ => &[],
        }
    }

    /// Whether this tool can only be probed by launching its stdio server.
    ///
    /// The extracted VS Code servers reject `--version` and `--help` — they
    /// require a connection mode — so a version probe reports a perfectly good
    /// install as missing. They are verified by starting the server and
    /// confirming it stays up instead.
    fn probe_as_server(self) -> bool {
        matches!(
            self,
            Tool::HtmlLs
                | Tool::CssLs
                | Tool::DockerfileLs
                | Tool::Lemminx
                | Tool::SolidityLs
                | Tool::ZigLs
                | Tool::TerraformLs
                | Tool::RLanguageServer
                | Tool::Metals
                | Tool::HaskellLs
                | Tool::JuliaLs
                | Tool::ClojureLsp
                | Tool::Elp
                | Tool::VueLs
                | Tool::SvelteLs
                | Tool::KotlinLs
                | Tool::Sqls
                | Tool::PerlLs
                | Tool::Pls
                | Tool::ElixirLs
                | Tool::SwiftLs
                | Tool::AsmLsp
                | Tool::PhpDebug
        )
    }
}
