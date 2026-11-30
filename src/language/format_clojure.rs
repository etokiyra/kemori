/// Format Clojure with `cljfmt fix -q -`.
///
/// `-` reads the buffer snapshot from stdin and writes the formatted form to
/// stdout; running from the file's directory lets cljfmt discover project
/// configuration and the project root.
pub fn cljfmt(path: &Path, text: &str) -> FormatOutcome {
    let cwd = path.parent().filter(|parent| !parent.as_os_str().is_empty());
    run_full(
        "cljfmt",
        &["fix", "-q", "-"],
        text,
        "cljfmt",
        "install it from Language Setup… (Kemori provisions cljfmt)",
        cwd,
        &[],
    )
}

#[cfg(test)]
mod clojure_tests {
    use super::*;

    #[test]
    fn cljfmt_formats_when_installed() {
        if !is_available("cljfmt") {
            return;
        }
        let outcome = cljfmt(Path::new("Main.clj"), "(defn foo[x](+ x 1))\n");
        match outcome {
            FormatOutcome::Formatted(formatted) => {
                assert!(formatted.contains("(defn foo [x]"), "formatted: {formatted:?}");
            }
            other => panic!("expected cljfmt to format, got {other:?}"),
        }
    }
}
