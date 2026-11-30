/// The native LemMinX archive for this platform, if one exists.
///
/// The binaries are glibc/macOS builds; musl falls back to a system install.
fn lemminx_asset() -> Option<&'static str> {
    if libc_is_musl() {
        return None;
    }
    Some(match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") => "lemminx-linux-x86_64.zip",
        ("linux", "aarch64") => "lemminx-linux-aarch_64.zip",
        ("macos", "x86_64") => "lemminx-osx-x86_64.zip",
        ("macos", "aarch64") => "lemminx-osx-aarch_64.zip",
        _ => return None,
    })
}

/// Download and unpack the native LemMinX XML language server.
fn lemminx_attempts() -> Vec<InstallAttempt> {
    let Some(asset) = lemminx_asset() else {
        return Vec::new();
    };
    let (Some(tools), Some(downloads)) = (tools_dir(), downloads_dir()) else {
        return Vec::new();
    };
    let archive = downloads.join(asset);
    let bin = tools.join("bin");
    let binary = bin.join(asset.trim_end_matches(".zip"));
    vec![InstallAttempt::managed(
        "the native LemMinX XML server",
        vec![
            InstallStep::GithubRelease {
                repo: "redhat-developer/vscode-xml".to_string(),
                tag: LEMMINX_VERSION.to_string(),
                asset: asset.to_string(),
                dest: archive.clone(),
            },
            InstallStep::Extract {
                archive,
                dest: bin,
                strip: 0,
            },
            InstallStep::MakeExecutable { path: binary },
        ],
    )]
}

/// The native ZLS archive for this platform, if one exists.
///
/// Linux builds are glibc-only; musl falls back to a system install.
fn zls_asset() -> Option<&'static str> {
    if libc_is_musl() {
        return None;
    }
    Some(match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") => "zls-x86_64-linux.tar.xz",
        ("linux", "aarch64") => "zls-aarch64-linux.tar.xz",
        ("macos", "x86_64") => "zls-x86_64-macos.tar.xz",
        ("macos", "aarch64") => "zls-aarch64-macos.tar.xz",
        _ => return None,
    })
}

/// Download and unpack the pinned native ZLS language server.
fn zls_attempts() -> Vec<InstallAttempt> {
    let Some(asset) = zls_asset() else {
        return Vec::new();
    };
    let (Some(tools), Some(downloads)) = (tools_dir(), downloads_dir()) else {
        return Vec::new();
    };
    let archive = downloads.join(asset);
    let bin = tools.join("bin");
    vec![InstallAttempt::managed(
        "the native zls Zig server",
        vec![
            InstallStep::GithubRelease {
                repo: "zigtools/zls".to_string(),
                tag: ZLS_VERSION.to_string(),
                asset: asset.to_string(),
                dest: archive.clone(),
            },
            InstallStep::Extract {
                archive,
                dest: bin.clone(),
                strip: 0,
            },
            InstallStep::MakeExecutable {
                path: bin.join("zls"),
            },
        ],
    )]
}

/// The native Scalafmt archive for this platform, if one exists.
///
/// The zip bundles a self-contained launcher; Linux builds are glibc-only, so
/// musl falls back to a system install.
fn scalafmt_asset() -> Option<&'static str> {
    if libc_is_musl() {
        return None;
    }
    Some(match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") => "scalafmt-x86_64-pc-linux.zip",
        ("linux", "aarch64") => "scalafmt-aarch64-pc-linux.zip",
        ("macos", "x86_64") => "scalafmt-x86_64-apple-darwin.zip",
        ("macos", "aarch64") => "scalafmt-aarch64-apple-darwin.zip",
        _ => return None,
    })
}

/// Download and unpack the pinned native Scalafmt formatter.
fn scalafmt_attempts() -> Vec<InstallAttempt> {
    let Some(asset) = scalafmt_asset() else {
        return Vec::new();
    };
    let (Some(tools), Some(downloads)) = (tools_dir(), downloads_dir()) else {
        return Vec::new();
    };
    let archive = downloads.join(asset);
    let bin = tools.join("bin");
    vec![InstallAttempt::managed(
        "the native scalafmt formatter",
        vec![
            InstallStep::GithubRelease {
                repo: "scalameta/scalafmt".to_string(),
                tag: format!("v{SCALAFMT_VERSION}"),
                asset: asset.to_string(),
                dest: archive.clone(),
            },
            InstallStep::Extract {
                archive,
                dest: bin.clone(),
                strip: 0,
            },
            InstallStep::MakeExecutable {
                path: bin.join("scalafmt"),
            },
        ],
    )]
}

/// The native Fourmolu archive for this platform, if one exists.
///
/// Linux builds are dynamically linked against glibc and libgmp; musl falls
/// back to a system install, as does a host without libgmp.
fn fourmolu_asset() -> Option<&'static str> {
    if libc_is_musl() {
        return None;
    }
    Some(match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") => "fourmolu-0.21.0.0-linux-x86_64.zip",
        ("linux", "aarch64") => "fourmolu-0.21.0.0-linux-arm64.zip",
        ("macos", "x86_64") => "fourmolu-0.21.0.0-darwin-x86_64.zip",
        ("macos", "aarch64") => "fourmolu-0.21.0.0-darwin-arm64.zip",
        _ => return None,
    })
}

/// Download and unpack the pinned native Fourmolu formatter.
fn fourmolu_attempts() -> Vec<InstallAttempt> {
    let Some(asset) = fourmolu_asset() else {
        return Vec::new();
    };
    let (Some(tools), Some(downloads)) = (tools_dir(), downloads_dir()) else {
        return Vec::new();
    };
    let archive = downloads.join(asset);
    let bin = tools.join("bin");
    vec![InstallAttempt::managed(
        "the native fourmolu formatter",
        vec![
            InstallStep::GithubRelease {
                repo: "fourmolu/fourmolu".to_string(),
                tag: format!("v{FOURMOLU_VERSION}"),
                asset: asset.to_string(),
                dest: archive.clone(),
            },
            InstallStep::Extract {
                archive,
                dest: bin.clone(),
                strip: 1,
            },
            InstallStep::MakeExecutable {
                path: bin.join("fourmolu"),
            },
        ],
    )]
}

/// The native clojure-lsp archive for this platform, if one exists.
///
/// The x86_64 Linux asset is a static binary; the aarch64 Linux asset is a
/// glibc build, so musl falls back to a system install there.
fn clojure_lsp_asset() -> Option<&'static str> {
    Some(match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") => "clojure-lsp-native-static-linux-amd64.zip",
        ("linux", "aarch64") if !libc_is_musl() => "clojure-lsp-native-linux-aarch64.zip",
        ("macos", "x86_64") => "clojure-lsp-native-macos-amd64.zip",
        ("macos", "aarch64") => "clojure-lsp-native-macos-aarch64.zip",
        _ => return None,
    })
}

/// Download and unpack the pinned native clojure-lsp server.
fn clojure_lsp_attempts() -> Vec<InstallAttempt> {
    let Some(asset) = clojure_lsp_asset() else {
        return Vec::new();
    };
    let (Some(tools), Some(downloads)) = (tools_dir(), downloads_dir()) else {
        return Vec::new();
    };
    let archive = downloads.join(asset);
    let bin = tools.join("bin");
    vec![InstallAttempt::managed(
        "the native clojure-lsp server",
        vec![
            InstallStep::GithubRelease {
                repo: "clojure-lsp/clojure-lsp".to_string(),
                tag: CLOJURE_LSP_VERSION.to_string(),
                asset: asset.to_string(),
                dest: archive.clone(),
            },
            InstallStep::Extract {
                archive,
                dest: bin.clone(),
                strip: 0,
            },
            InstallStep::MakeExecutable {
                path: bin.join("clojure-lsp"),
            },
        ],
    )]
}

/// The native cljfmt archive for this platform, if one exists.
///
/// cljfmt publishes no macOS x86_64 binary, so that host uses a system install.
fn cljfmt_asset() -> Option<&'static str> {
    Some(match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") => "cljfmt-0.16.6-linux-amd64-static.tar.gz",
        ("linux", "aarch64") if !libc_is_musl() => "cljfmt-0.16.6-linux-aarch64.tar.gz",
        ("macos", "aarch64") => "cljfmt-0.16.6-darwin-aarch64.tar.gz",
        _ => return None,
    })
}

/// Download and unpack the pinned native cljfmt formatter.
fn cljfmt_attempts() -> Vec<InstallAttempt> {
    let Some(asset) = cljfmt_asset() else {
        return Vec::new();
    };
    let (Some(tools), Some(downloads)) = (tools_dir(), downloads_dir()) else {
        return Vec::new();
    };
    let archive = downloads.join(asset);
    let bin = tools.join("bin");
    vec![InstallAttempt::managed(
        "the native cljfmt formatter",
        vec![
            InstallStep::GithubRelease {
                repo: "weavejester/cljfmt".to_string(),
                tag: CLJFMT_VERSION.to_string(),
                asset: asset.to_string(),
                dest: archive.clone(),
            },
            InstallStep::Extract {
                archive,
                dest: bin.clone(),
                strip: 0,
            },
            InstallStep::MakeExecutable {
                path: bin.join("cljfmt"),
            },
        ],
    )]
}

/// The native ELP archive for this platform, if one exists.
///
/// ELP publishes glibc Linux and macOS builds; musl falls back to a system
/// install. The OTP suffix names a build target, not a runtime dependency: the
/// binary is self-contained.
fn elp_asset() -> Option<&'static str> {
    Some(match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") if !libc_is_musl() => {
            "elp-linux-x86_64-unknown-linux-gnu-otp-27.3.tar.gz"
        }
        ("linux", "aarch64") if !libc_is_musl() => {
            "elp-linux-aarch64-unknown-linux-gnu-otp-27.3.tar.gz"
        }
        ("macos", "x86_64") => "elp-macos-x86_64-apple-darwin-otp-27.3.tar.gz",
        ("macos", "aarch64") => "elp-macos-aarch64-apple-darwin-otp-27.3.tar.gz",
        _ => return None,
    })
}

/// Download and unpack the pinned native ELP Erlang server.
fn elp_attempts() -> Vec<InstallAttempt> {
    let Some(asset) = elp_asset() else {
        return Vec::new();
    };
    let (Some(tools), Some(downloads)) = (tools_dir(), downloads_dir()) else {
        return Vec::new();
    };
    let archive = downloads.join(asset);
    let bin = tools.join("bin");
    vec![InstallAttempt::managed(
        "the native ELP Erlang server",
        vec![
            InstallStep::GithubRelease {
                repo: "WhatsApp/erlang-language-platform".to_string(),
                tag: ELP_VERSION.to_string(),
                asset: asset.to_string(),
                dest: archive.clone(),
            },
            InstallStep::Extract {
                archive,
                dest: bin.clone(),
                strip: 0,
            },
            InstallStep::MakeExecutable {
                path: bin.join("elp"),
            },
        ],
    )]
}

/// The native efmt binary for this platform, if one exists.
///
/// efmt publishes musl Linux and Apple-arm64 binaries but no macOS x86_64
/// build, so that host uses a system install.
fn efmt_asset() -> Option<&'static str> {
    Some(match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") => "efmt-0.21.1.x86_64-unknown-linux-musl",
        ("linux", "aarch64") => "efmt-0.21.1.aarch64-unknown-linux-musl",
        ("macos", "aarch64") => "efmt-0.21.1.aarch64-apple-darwin",
        _ => return None,
    })
}

/// Download the pinned native efmt formatter directly into `tools/bin`.
fn efmt_attempts() -> Vec<InstallAttempt> {
    let Some(asset) = efmt_asset() else {
        return Vec::new();
    };
    let Some(tools) = tools_dir() else {
        return Vec::new();
    };
    let dest = tools.join("bin").join("efmt");
    vec![InstallAttempt::managed(
        "the native efmt formatter",
        vec![
            InstallStep::GithubRelease {
                repo: "sile/efmt".to_string(),
                tag: format!("v{EFMT_VERSION}"),
                asset: asset.to_string(),
                dest: dest.clone(),
            },
            InstallStep::MakeExecutable { path: dest },
        ],
    )]
}
