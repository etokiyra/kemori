/// Format Erlang with `efmt -`.
///
/// `-` reads the buffer snapshot from stdin and prints the formatted module to
/// stdout. Running from the file's directory lets efmt honour project-level
/// configuration and rebar3 assumptions.
pub fn efmt(path: &Path, text: &str) -> FormatOutcome {
    let cwd = path.parent().filter(|parent| !parent.as_os_str().is_empty());
    run_full(
        "efmt",
        &["-"],
        text,
        "efmt",
        "install it from Language Setup… (Kemori provisions efmt)",
        cwd,
        &[],
    )
}

#[cfg(test)]
mod erlang_tests {
    use super::*;

    #[test]
    fn efmt_formats_when_installed() {
        if !is_available("efmt") {
            return;
        }
        let outcome = efmt(Path::new("app.erl"), "foo()->bar.\n");
        match outcome {
            FormatOutcome::Formatted(formatted) => {
                assert!(formatted.contains("foo() -> bar."), "formatted: {formatted:?}");
            }
            other => panic!("expected efmt to format, got {other:?}"),
        }
    }
}
