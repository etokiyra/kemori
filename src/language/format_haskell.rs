/// Format Haskell with `fourmolu --stdin-input-file`.
///
/// Fourmolu reads stdin and prints the formatted module to stdout. Running it
/// from the file's directory lets it discover the project's `fourmolu.yaml`,
/// `.cabal` file and operator fixities on the way up the tree.
pub fn fourmolu(path: &Path, text: &str) -> FormatOutcome {
    if crate::language::haskell::is_literate(text) {
        return FormatOutcome::Failed(
            "fourmolu does not support literate Haskell; format the code block separately"
                .to_string(),
        );
    }
    let filename = path.to_string_lossy().into_owned();
    let cwd = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty());
    run_full(
        "fourmolu",
        &["--stdin-input-file", filename.as_str()],
        text,
        "fourmolu",
        "install it from Language Setup… (Kemori provisions fourmolu)",
        cwd,
        &[],
    )
}
