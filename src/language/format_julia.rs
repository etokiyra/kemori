/// Format Julia with JuliaFormatter's `jlfmt` CLI.
///
/// With no path argument `jlfmt` reads stdin and writes the formatted code to
/// stdout. Running it from the file's directory and passing `--config-dir=.`
/// lets it find a project `.JuliaFormatter.toml` in the usual way.
pub fn jlfmt(path: &Path, text: &str) -> FormatOutcome {
    let cwd = path.parent().filter(|parent| !parent.as_os_str().is_empty());
    run_full(
        "jlfmt",
        &["--config-dir=."],
        text,
        "jlfmt",
        "install Julia and run `pkg> app add JuliaFormatter` for the jlfmt CLI",
        cwd,
        &[],
    )
}

#[cfg(test)]
mod julia_tests {
    use super::*;

    #[test]
    fn jlfmt_missing_is_reported() {
        if is_available("jlfmt") {
            return;
        }
        let outcome = jlfmt(Path::new("Main.jl"), "f(x)=x\n");
        assert_eq!(
            outcome,
            FormatOutcome::ToolMissing {
                tool: "jlfmt".to_string(),
                hint: "install Julia and run `pkg> app add JuliaFormatter` for the jlfmt CLI"
                    .to_string(),
            }
        );
    }
}
