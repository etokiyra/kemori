#[test]
fn cmake_uses_neocmakelsp_and_cmake_format() {
    assert_eq!(
        Tool::for_language(LanguageId::CMake, ToolPurpose::LanguageServer),
        Some(Tool::CMakeLs)
    );
    assert_eq!(
        Tool::for_language(LanguageId::CMake, ToolPurpose::Formatter),
        Some(Tool::CMakeFormat)
    );
    assert_eq!(Tool::CMakeLs.server_args(), &["stdio"]);
    assert_eq!(
        Tool::CMakeLs.install_command(),
        Some((
            "cargo",
            &["install", "neocmakelsp", "--version", NEOCMAKELSP_VERSION][..]
        ))
    );
    assert_eq!(
        Tool::CMakeFormat.install_command(),
        Some(("pipx", &["install", CMAKELANG_SPEC][..]))
    );
}

#[test]
fn xml_uses_lemminx_and_xmllint() {
    assert_eq!(
        Tool::for_language(LanguageId::Xml, ToolPurpose::LanguageServer),
        Some(Tool::Lemminx)
    );
    assert_eq!(
        Tool::for_language(LanguageId::Xml, ToolPurpose::Formatter),
        Some(Tool::Xmllint)
    );
    assert_eq!(Tool::Lemminx.server_args(), &[] as &[&str]);
    assert_eq!(Tool::Xmllint.install_command(), None);
    if let Some(asset) = lemminx_asset() {
        let attempts = Tool::Lemminx.install_attempts();
        let steps = &attempts.first().expect("a LemMinX plan").steps;
        assert!(steps.iter().any(|step| matches!(
            step,
            InstallStep::GithubRelease { repo, tag, asset: downloaded, .. }
                if repo == "redhat-developer/vscode-xml" && tag == LEMMINX_VERSION && downloaded == asset
        )));
        assert!(steps
            .iter()
            .any(|step| matches!(step, InstallStep::MakeExecutable { .. })));
    }
}

#[test]
fn solidity_uses_the_nomic_server_and_prettier() {
    assert_eq!(
        Tool::for_language(LanguageId::Solidity, ToolPurpose::LanguageServer),
        Some(Tool::SolidityLs)
    );
    assert_eq!(
        Tool::for_language(LanguageId::Solidity, ToolPurpose::Formatter),
        Some(Tool::Prettier)
    );
    assert_eq!(Tool::SolidityLs.server_args(), &["--stdio"]);
    assert_eq!(
        Tool::SolidityLs.install_command(),
        Some(("npm", &["install", "-g", SOLIDITY_LS_SPEC][..]))
    );
}

#[test]
fn zig_uses_zls_and_zig_fmt() {
    assert_eq!(
        Tool::for_language(LanguageId::Zig, ToolPurpose::LanguageServer),
        Some(Tool::ZigLs)
    );
    assert_eq!(
        Tool::for_language(LanguageId::Zig, ToolPurpose::Formatter),
        Some(Tool::Zig)
    );
    assert_eq!(Tool::ZigLs.server_args(), &[] as &[&str]);
    assert_eq!(Tool::Zig.install_command(), None);
    if let Some(asset) = zls_asset() {
        let attempts = Tool::ZigLs.install_attempts();
        let steps = &attempts.first().expect("a zls plan").steps;
        assert!(steps.iter().any(|step| matches!(
            step,
            InstallStep::GithubRelease { repo, tag, asset: downloaded, .. }
                if repo == "zigtools/zls" && tag == ZLS_VERSION && downloaded == asset
        )));
        assert!(steps
            .iter()
            .any(|step| matches!(step, InstallStep::MakeExecutable { .. })));
    }
}

#[test]
fn r_uses_the_languageserver_package() {
    assert_eq!(
        Tool::for_language(LanguageId::R, ToolPurpose::LanguageServer),
        Some(Tool::RLanguageServer)
    );
    assert_eq!(
        Tool::for_language(LanguageId::R, ToolPurpose::Formatter),
        None
    );
    assert_eq!(
        Tool::RLanguageServer.server_args(),
        &["-e", "languageserver::run()"]
    );
    assert_eq!(Tool::RLanguageServer.install_command(), None);
    assert!(Tool::RLanguageServer.install_attempts().is_empty());
}

#[test]
fn scala_uses_metals_and_scalafmt() {
    assert_eq!(
        Tool::for_language(LanguageId::Scala, ToolPurpose::LanguageServer),
        Some(Tool::Metals)
    );
    assert_eq!(
        Tool::for_language(LanguageId::Scala, ToolPurpose::Formatter),
        Some(Tool::Scalafmt)
    );
    assert_eq!(Tool::Metals.server_args(), &[] as &[&str]);
    assert_eq!(Tool::Metals.install_command(), None);
    assert!(Tool::Metals.install_attempts().is_empty());
    assert_eq!(Tool::Scalafmt.install_command(), None);
    if let Some(asset) = scalafmt_asset() {
        let attempts = Tool::Scalafmt.install_attempts();
        let steps = &attempts.first().expect("a scalafmt plan").steps;
        assert!(steps.iter().any(|step| matches!(
            step,
            InstallStep::GithubRelease { repo, tag, asset: downloaded, .. }
                if repo == "scalameta/scalafmt"
                    && tag == &format!("v{SCALAFMT_VERSION}")
                    && downloaded == asset
        )));
        assert!(steps
            .iter()
            .any(|step| matches!(step, InstallStep::MakeExecutable { .. })));
    }
}

#[test]
fn haskell_uses_hls_and_fourmolu() {
    assert_eq!(
        Tool::for_language(LanguageId::Haskell, ToolPurpose::LanguageServer),
        Some(Tool::HaskellLs)
    );
    assert_eq!(
        Tool::for_language(LanguageId::Haskell, ToolPurpose::Formatter),
        Some(Tool::Fourmolu)
    );
    assert_eq!(Tool::HaskellLs.server_args(), &["--lsp"]);
    assert_eq!(Tool::HaskellLs.install_command(), None);
    assert!(Tool::HaskellLs.install_attempts().is_empty());
    assert_eq!(Tool::Fourmolu.install_command(), None);
    if let Some(asset) = fourmolu_asset() {
        assert!(asset.contains(FOURMOLU_VERSION));
        let attempts = Tool::Fourmolu.install_attempts();
        let steps = &attempts.first().expect("a fourmolu plan").steps;
        assert!(steps.iter().any(|step| matches!(
            step,
            InstallStep::GithubRelease { repo, tag, asset: downloaded, .. }
                if repo == "fourmolu/fourmolu"
                    && tag == &format!("v{FOURMOLU_VERSION}")
                    && downloaded == asset
        )));
        assert!(steps
            .iter()
            .any(|step| matches!(step, InstallStep::MakeExecutable { .. })));
    }
}

#[test]
fn known_bin_dirs_include_julia_locations() {
    let dirs = known_bin_dirs();
    for suffix in [".julia/bin", ".juliaup/bin"] {
        assert!(
            dirs.iter().any(|dir| dir.ends_with(suffix)),
            "discovery should search a directory ending in {suffix}"
        );
    }
}

#[test]
fn julia_uses_languageserver_and_jlfmt() {
    assert_eq!(
        Tool::for_language(LanguageId::Julia, ToolPurpose::LanguageServer),
        Some(Tool::JuliaLs)
    );
    assert_eq!(
        Tool::for_language(LanguageId::Julia, ToolPurpose::Formatter),
        Some(Tool::Jlfmt)
    );
    assert_eq!(Tool::JuliaLs.server_args(), &[
        "--startup-file=no",
        "--history-file=no",
        "-e",
        "using LanguageServer; runserver()",
    ]);
    assert_eq!(Tool::JuliaLs.install_command(), None);
    assert!(Tool::JuliaLs.install_attempts().is_empty());
    assert_eq!(Tool::Jlfmt.install_command(), None);
    assert!(Tool::Jlfmt.install_attempts().is_empty());
}

#[test]
fn clojure_uses_clojure_lsp_and_cljfmt() {
    assert_eq!(
        Tool::for_language(LanguageId::Clojure, ToolPurpose::LanguageServer),
        Some(Tool::ClojureLsp)
    );
    assert_eq!(
        Tool::for_language(LanguageId::Clojure, ToolPurpose::Formatter),
        Some(Tool::Cljfmt)
    );
    assert_eq!(Tool::ClojureLsp.server_args(), &[] as &[&str]);
    assert_eq!(Tool::ClojureLsp.install_command(), None);
    assert!(!Tool::ClojureLsp.install_attempts().is_empty());
    assert_eq!(Tool::Cljfmt.install_command(), None);
    if let Some(asset) = clojure_lsp_asset() {
        let attempts = Tool::ClojureLsp.install_attempts();
        let steps = &attempts.first().expect("a clojure-lsp plan").steps;
        assert!(steps.iter().any(|step| matches!(
            step,
            InstallStep::GithubRelease { repo, tag, asset: downloaded, .. }
                if repo == "clojure-lsp/clojure-lsp"
                    && tag == CLOJURE_LSP_VERSION
                    && downloaded == asset
        )));
        assert!(steps
            .iter()
            .any(|step| matches!(step, InstallStep::MakeExecutable { .. })));
    }
    if let Some(asset) = cljfmt_asset() {
        assert!(asset.contains(CLJFMT_VERSION));
        let attempts = Tool::Cljfmt.install_attempts();
        let steps = &attempts.first().expect("a cljfmt plan").steps;
        assert!(steps.iter().any(|step| matches!(
            step,
            InstallStep::GithubRelease { repo, tag, asset: downloaded, .. }
                if repo == "weavejester/cljfmt"
                    && tag == CLJFMT_VERSION
                    && downloaded == asset
        )));
    }
}

#[test]
fn erlang_uses_elp_and_efmt() {
    assert_eq!(
        Tool::for_language(LanguageId::Erlang, ToolPurpose::LanguageServer),
        Some(Tool::Elp)
    );
    assert_eq!(
        Tool::for_language(LanguageId::Erlang, ToolPurpose::Formatter),
        Some(Tool::Efmt)
    );
    assert_eq!(Tool::Elp.server_args(), &["server"]);
    assert_eq!(Tool::Elp.install_command(), None);
    if let Some(asset) = elp_asset() {
        assert!(asset.contains("otp-27.3"));
        let attempts = Tool::Elp.install_attempts();
        let steps = &attempts.first().expect("an ELP plan").steps;
        assert!(steps.iter().any(|step| matches!(
            step,
            InstallStep::GithubRelease { repo, tag, asset: downloaded, .. }
                if repo == "WhatsApp/erlang-language-platform"
                    && tag == ELP_VERSION
                    && downloaded == asset
        )));
    }
    if let Some(asset) = efmt_asset() {
        assert!(asset.contains(EFMT_VERSION));
        let attempts = Tool::Efmt.install_attempts();
        let steps = &attempts.first().expect("an efmt plan").steps;
        assert!(steps.iter().any(|step| matches!(
            step,
            InstallStep::GithubRelease { repo, tag, asset: downloaded, .. }
                if repo == "sile/efmt"
                    && tag == &format!("v{EFMT_VERSION}")
                    && downloaded == asset
        )));
    }
}

#[test]
fn vue_uses_vue_language_server_and_prettier() {
    assert_eq!(
        Tool::for_language(LanguageId::Vue, ToolPurpose::LanguageServer),
        Some(Tool::VueLs)
    );
    assert_eq!(
        Tool::for_language(LanguageId::Vue, ToolPurpose::Formatter),
        Some(Tool::Prettier)
    );
    assert_eq!(Tool::VueLs.server_args(), &["--stdio"]);
    assert_eq!(
        Tool::VueLs.install_command(),
        Some(("npm", &["install", "-g", VUE_LS_SPEC][..]))
    );
    assert!(Tool::VueLs.serves(LanguageId::Vue));
    assert!(Tool::Prettier.serves(LanguageId::Vue));
}

#[test]
fn svelte_uses_svelte_language_server_and_prettier() {
    assert_eq!(
        Tool::for_language(LanguageId::Svelte, ToolPurpose::LanguageServer),
        Some(Tool::SvelteLs)
    );
    assert_eq!(
        Tool::for_language(LanguageId::Svelte, ToolPurpose::Formatter),
        Some(Tool::Prettier)
    );
    assert_eq!(Tool::SvelteLs.server_args(), &["--stdio"]);
    assert_eq!(
        Tool::SvelteLs.install_command(),
        Some(("npm", &["install", "-g", SVELTE_LS_SPEC][..]))
    );
    assert!(Tool::Prettier.serves(LanguageId::Svelte));
}

#[test]
fn prettier_install_includes_the_svelte_plugin() {
    assert_eq!(
        Tool::Prettier.install_command(),
        Some((
            "npm",
            &[
                "install",
                "-g",
                PRETTIER_SPEC,
                PRETTIER_SOLIDITY_SPEC,
                PRETTIER_SVELTE_SPEC,
            ][..]
        ))
    );
}
