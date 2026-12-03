//! Self-update from the signed/checksummed GitHub release artifacts.
//!
//! The updater never elevates privileges: it replaces the executable it is
//! running from only when that directory is writable, otherwise it explains how
//! to reinstall. Every archive is checked against the release's `SHA256SUMS`
//! before it can replace the running binary.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use crate::language::tools::{download_artifact, fetch_text};
use crate::process::wait_captured;

/// The public repository releases are downloaded from.
pub const REPO: &str = "etokiyra/kemori";

/// How to find and choose a release.
pub struct Options {
    /// `releases/latest` API document.
    pub api_url: String,
    /// Prefix containing `vVERSION/ASSET` paths.
    pub base_url: String,
    /// Use this version instead of asking the API.
    pub latest: Option<String>,
    /// Asset suffixes to try, best first. Empty means platform defaults.
    pub candidates: Vec<String>,
    /// Parent directory for scratch files (tests use a temporary directory).
    pub work_root: Option<PathBuf>,
}

impl Options {
    /// Production settings, with environment overrides for mirrors and tests.
    pub fn github() -> Self {
        let repo = std::env::var("KEMORI_REPO").unwrap_or_else(|_| REPO.to_string());
        let api_url = std::env::var("KEMORI_UPDATE_API")
            .unwrap_or_else(|_| format!("https://api.github.com/repos/{repo}/releases/latest"));
        let base_url = std::env::var("KEMORI_UPDATE_BASE")
            .unwrap_or_else(|_| format!("https://github.com/{repo}/releases/download"));
        Self {
            api_url,
            base_url,
            latest: None,
            candidates: platform_candidates(),
            work_root: None,
        }
    }
}

/// What a self-update attempt did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdateReport {
    pub current: String,
    pub latest: String,
    pub updated: bool,
    pub path: PathBuf,
}

/// Update the executable currently running Kemori.
pub fn run() -> Result<UpdateReport, String> {
    let exe = std::env::current_exe()
        .map_err(|err| format!("could not locate the running executable: {err}"))?;
    update(&exe, env!("CARGO_PKG_VERSION"), &Options::github())
}

/// Update `exe` from a release. `current` is the running version.
pub fn update(exe: &Path, current: &str, options: &Options) -> Result<UpdateReport, String> {
    let latest = match &options.latest {
        Some(version) => version.clone(),
        None => latest_version(&options.api_url)?,
    };
    let latest = latest.trim().trim_start_matches('v').to_string();
    let up_to_date = UpdateReport {
        current: current.to_string(),
        latest: latest.clone(),
        updated: false,
        path: exe.to_path_buf(),
    };
    if !is_newer(&latest, current) {
        return Ok(up_to_date);
    }

    let candidates = if options.candidates.is_empty() {
        platform_candidates()
    } else {
        options.candidates.clone()
    };
    if candidates.is_empty() {
        return Err(format!(
            "no prebuilt Kemori release exists for {}/{}; build from source",
            std::env::consts::OS,
            std::env::consts::ARCH
        ));
    }

    let base = options.base_url.trim_end_matches('/');
    let version_base = format!("{base}/v{latest}");
    let sums = fetch_text(&format!("{version_base}/SHA256SUMS"))?;
    let scratch = scratch_dir(options.work_root.as_deref());
    std::fs::create_dir_all(&scratch)
        .map_err(|err| format!("could not create {}: {err}", scratch.display()))?;

    let result = (|| {
        let mut unpacked = None;
        for candidate in &candidates {
            let asset = format!("kemori-{latest}-{candidate}.tar.gz");
            let Some(expected) = checksum_for(&sums, &asset) else {
                continue;
            };
            let archive = scratch.join(&asset);
            let url = format!("{version_base}/{asset}");
            download_artifact(&url, &archive, &expected)?;

            let directory = scratch.join(format!("unpack-{candidate}"));
            std::fs::create_dir_all(&directory)
                .map_err(|err| format!("could not create {}: {err}", directory.display()))?;
            let binary = extract_binary(&archive, &directory)?;
            if can_run(&binary) {
                unpacked = Some(binary);
                break;
            }
        }
        let Some(binary) = unpacked else {
            return Err(format!(
                "no prebuilt Kemori {latest} build runs on this system; reinstall from source"
            ));
        };
        install(&binary, exe)?;
        Ok(UpdateReport {
            current: current.to_string(),
            latest,
            updated: true,
            path: exe.to_path_buf(),
        })
    })();

    let _ = std::fs::remove_dir_all(&scratch);
    result
}

/// Read `tag_name` from a GitHub release API response.
pub fn latest_version(api_url: &str) -> Result<String, String> {
    let body = fetch_text(api_url)?;
    let value: serde_json::Value =
        serde_json::from_str(&body).map_err(|err| format!("invalid release metadata: {err}"))?;
    value
        .get("tag_name")
        .and_then(serde_json::Value::as_str)
        .map(|tag| tag.trim().trim_start_matches('v').to_string())
        .filter(|tag| !tag.is_empty())
        .ok_or_else(|| "release metadata has no tag_name".to_string())
}

/// Asset suffixes for the current platform, best first.
pub fn platform_candidates() -> Vec<String> {
    candidates_for(std::env::consts::OS, std::env::consts::ARCH)
}

/// Asset suffixes for an explicit platform, for tests and diagnostics.
pub fn candidates_for(os: &str, arch: &str) -> Vec<String> {
    match (os, arch) {
        ("linux", "x86_64" | "amd64") => {
            vec!["linux-x86_64-gnu".into(), "linux-x86_64-musl".into()]
        }
        ("macos", "x86_64") => vec!["macos-x86_64".into()],
        ("macos", "aarch64" | "arm64") => vec!["macos-arm64".into()],
        _ => Vec::new(),
    }
}

/// Whether `latest` is a newer semantic version than `current`.
pub fn is_newer(latest: &str, current: &str) -> bool {
    match (version_tuple(latest), version_tuple(current)) {
        (Some(latest), Some(current)) => latest > current,
        _ => latest.trim_start_matches('v') != current.trim_start_matches('v'),
    }
}

fn version_tuple(version: &str) -> Option<(u64, u64, u64)> {
    let core = version.trim().trim_start_matches('v').split('-').next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next().unwrap_or("0").parse().ok()?;
    let patch = parts.next().unwrap_or("0").parse().ok()?;
    Some((major, minor, patch))
}

fn checksum_for(sums: &str, asset: &str) -> Option<String> {
    for line in sums.lines() {
        let mut fields = line.split_whitespace();
        let hash = fields.next()?;
        let name = fields.next()?;
        if name.trim_start_matches('*') == asset
            && hash.len() == 64
            && hash.bytes().all(|byte| byte.is_ascii_hexdigit())
        {
            return Some(hash.to_string());
        }
    }
    None
}

fn scratch_dir(root: Option<&Path>) -> PathBuf {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_nanos())
        .unwrap_or(0);
    root.map(Path::to_path_buf)
        .unwrap_or_else(std::env::temp_dir)
        .join(format!("kemori-update-{}-{stamp}", std::process::id()))
}

fn extract_binary(archive: &Path, directory: &Path) -> Result<PathBuf, String> {
    let mut child = Command::new("tar")
        .arg("-xzf")
        .arg(archive)
        .arg("-C")
        .arg(directory)
        .arg("kemori")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|err| format!("this update needs `tar` on PATH: {err}"))?;
    let captured = wait_captured(&mut child, Duration::from_secs(60), 1024 * 1024)
        .map_err(|err| format!("could not unpack {}: {err}", archive.display()))?;
    let success = captured
        .status
        .map(|status| status.success())
        .unwrap_or(false);
    if !success {
        return Err(format!(
            "could not unpack {}: {}",
            archive.display(),
            first_line(&captured.stderr)
        ));
    }
    let binary = directory.join("kemori");
    if !binary.is_file() {
        return Err(format!(
            "{} does not contain a `kemori` binary",
            archive.display()
        ));
    }
    Ok(binary)
}

/// A glibc binary that cannot start is worse than a portable build that can.
fn can_run(binary: &Path) -> bool {
    let mut child = match Command::new("ldd")
        .arg(binary)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(child) => child,
        // macOS and static-only systems may not have ldd; the release build was
        // produced for this platform, so let the checksum be the gate.
        Err(_) => return true,
    };
    let Ok(captured) = wait_captured(&mut child, Duration::from_secs(30), 256 * 1024) else {
        return true;
    };
    // `ldd` exits non-zero for a static binary too, so inspect the message
    // rather than the status: only a missing shared library means it cannot run.
    let mut output = String::from_utf8_lossy(&captured.stdout).into_owned();
    output.push_str(&String::from_utf8_lossy(&captured.stderr));
    !output.contains("not found")
}

fn install(binary: &Path, exe: &Path) -> Result<(), String> {
    let directory = exe
        .parent()
        .ok_or_else(|| format!("{} has no parent directory", exe.display()))?;
    let temporary = directory.join(format!(".kemori-update-{}", std::process::id()));
    let _ = std::fs::remove_file(&temporary);
    std::fs::copy(binary, &temporary).map_err(|err| {
        format!(
            "could not write next to {}: {err}; reinstall with scripts/install.sh or your package manager",
            exe.display()
        )
    })?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&temporary, std::fs::Permissions::from_mode(0o755));
    }
    if let Err(err) = std::fs::rename(&temporary, exe) {
        let _ = std::fs::remove_file(&temporary);
        return Err(format!(
            "could not replace {}: {err}; reinstall with scripts/install.sh or your package manager",
            exe.display()
        ));
    }
    Ok(())
}

fn first_line(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes)
        .lines()
        .find(|line| !line.trim().is_empty())
        .unwrap_or("tar failed")
        .trim()
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::language::tools::file_sha256;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("kemori-update-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write_release(root: &Path, version: &str, candidate: &str, contents: &str) -> PathBuf {
        let staging = root.join("staging");
        std::fs::create_dir_all(&staging).unwrap();
        std::fs::write(staging.join("kemori"), contents).unwrap();
        let release = root.join(format!("v{version}"));
        std::fs::create_dir_all(&release).unwrap();
        let asset = format!("kemori-{version}-{candidate}.tar.gz");
        let archive = release.join(&asset);
        let status = Command::new("tar")
            .arg("-czf")
            .arg(&archive)
            .arg("-C")
            .arg(&staging)
            .arg("kemori")
            .status()
            .unwrap();
        assert!(status.success());
        let hash = file_sha256(&archive).unwrap();
        std::fs::write(release.join("SHA256SUMS"), format!("{hash}  {asset}\n")).unwrap();
        release
    }

    #[test]
    fn version_comparison_is_numeric() {
        assert!(is_newer("3.3.2", "3.3.1"));
        assert!(is_newer("v3.4.0", "3.3.9"));
        assert!(!is_newer("3.3.1", "3.3.1"));
        assert!(!is_newer("3.2.9", "3.3.1"));
    }

    #[test]
    fn platform_candidates_match_release_assets() {
        assert_eq!(
            candidates_for("linux", "x86_64"),
            vec!["linux-x86_64-gnu", "linux-x86_64-musl"]
        );
        assert_eq!(candidates_for("macos", "aarch64"), vec!["macos-arm64"]);
        assert!(candidates_for("linux", "aarch64").is_empty());
    }

    #[test]
    fn parses_checksums_and_release_metadata() {
        let sums = "a".repeat(64)
            + "  kemori-3.3.2-linux-x86_64-gnu.tar.gz\n"
            + &"b".repeat(64)
            + "  kemori-3.3.2-linux-x86_64-musl.tar.gz\n";
        assert_eq!(
            checksum_for(&sums, "kemori-3.3.2-linux-x86_64-musl.tar.gz"),
            Some("b".repeat(64))
        );
        assert_eq!(checksum_for(&sums, "missing.tar.gz"), None);

        let api = temp_dir("api");
        let path = api.join("latest.json");
        std::fs::write(&path, r#"{"tag_name":"v9.9.9"}"#).unwrap();
        assert_eq!(
            latest_version(&format!("file://{}", path.display())).unwrap(),
            "9.9.9"
        );
        std::fs::remove_dir_all(&api).ok();
    }

    #[test]
    fn updates_a_checksummed_archive_and_leaves_it_up_to_date() {
        if Command::new("tar").arg("--version").output().is_err() {
            return;
        }
        let root = temp_dir("apply");
        let install = root.join("bin");
        std::fs::create_dir_all(&install).unwrap();
        let exe = install.join("kemori");
        std::fs::write(&exe, "old").unwrap();
        let release = write_release(&root, "9.9.9", "test", "new");
        let _ = release;

        let options = Options {
            api_url: "file:///unused".into(),
            base_url: format!("file://{}", root.display()),
            latest: Some("9.9.9".into()),
            candidates: vec!["test".into()],
            work_root: Some(root.join("work")),
        };
        let report = update(&exe, "9.9.8", &options).unwrap();
        assert!(report.updated);
        assert_eq!(report.latest, "9.9.9");
        assert_eq!(std::fs::read_to_string(&exe).unwrap(), "new");

        let again = update(&exe, "9.9.9", &options).unwrap();
        assert!(!again.updated);
        assert_eq!(std::fs::read_to_string(&exe).unwrap(), "new");
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn a_bad_checksum_never_replaces_the_binary() {
        if Command::new("tar").arg("--version").output().is_err() {
            return;
        }
        let root = temp_dir("checksum");
        let install = root.join("bin");
        std::fs::create_dir_all(&install).unwrap();
        let exe = install.join("kemori");
        std::fs::write(&exe, "old").unwrap();
        write_release(&root, "9.9.9", "test", "new");
        let sums = root.join("v9.9.9/SHA256SUMS");
        std::fs::write(
            &sums,
            format!("{}  kemori-9.9.9-test.tar.gz\n", "0".repeat(64)),
        )
        .unwrap();

        let options = Options {
            api_url: "file:///unused".into(),
            base_url: format!("file://{}", root.display()),
            latest: Some("9.9.9".into()),
            candidates: vec!["test".into()],
            work_root: Some(root.join("work")),
        };
        let error = update(&exe, "9.9.8", &options).unwrap_err();
        assert!(error.contains("checksum mismatch"), "{error}");
        assert_eq!(std::fs::read_to_string(&exe).unwrap(), "old");
        std::fs::remove_dir_all(&root).ok();
    }
}
