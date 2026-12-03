//! Command-line parsing.
//!
//! The parser is deliberately dependency-free and separated from terminal
//! startup, so argument handling can be tested without a TTY.

use std::path::PathBuf;

/// A command-line target and optional 1-based cursor position.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    pub path: PathBuf,
    pub line: Option<usize>,
    /// 1-based column; defaults to the first column.
    pub column: usize,
}

impl Target {
    /// The zero-based `(row, column)` used by the editor.
    pub fn position(&self) -> Option<(usize, usize)> {
        self.line
            .map(|line| (line.saturating_sub(1), self.column.saturating_sub(1)))
    }
}

/// Parsed command-line options.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Cli {
    pub target: Option<Target>,
    /// Show a diff instead of opening the target normally.
    pub diff: bool,
    /// Open the target immediately and keep the terminal attached.
    pub wait: bool,
    /// Do not start language servers for this session.
    pub no_lsp: bool,
}

/// What the process should do after parsing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Run(Cli),
    SelfUpdate,
    Help,
    Version,
}

/// Parse arguments, excluding the program name.
pub fn parse<I, S>(args: I) -> Result<Action, String>
where
    I: IntoIterator<Item = S>,
    S: Into<String>,
{
    let mut cli = Cli::default();
    let mut help = false;
    let mut version = false;
    let mut self_update = false;
    let mut positional: Vec<String> = Vec::new();
    let mut literal = false;

    for argument in args {
        let argument = argument.into();
        if !literal && argument == "--" {
            literal = true;
            continue;
        }
        if !literal && argument.starts_with('-') && argument != "-" {
            match argument.as_str() {
                "-h" | "--help" => help = true,
                "-V" | "--version" => version = true,
                "--diff" => cli.diff = true,
                "--wait" => cli.wait = true,
                "--no-lsp" => cli.no_lsp = true,
                "--self-update" => self_update = true,
                _ => return Err(format!("unknown option `{argument}`")),
            }
            continue;
        }
        positional.push(argument);
    }

    if help {
        return Ok(Action::Help);
    }
    if version {
        return Ok(Action::Version);
    }
    if self_update {
        if !positional.is_empty() || cli.diff || cli.wait || cli.no_lsp {
            return Err("--self-update cannot be combined with a path or other options".into());
        }
        return Ok(Action::SelfUpdate);
    }
    if positional.len() > 1 {
        return Err("only one path may be given".to_string());
    }
    cli.target = positional.pop().map(|raw| parse_target(&raw)).transpose()?;
    if cli.diff
        && cli
            .target
            .as_ref()
            .is_some_and(|target| target.line.is_some())
    {
        return Err("--diff accepts a path without a line position".to_string());
    }
    Ok(Action::Run(cli))
}

/// Split `path:line[:column]` into its path and 1-based position.
pub fn parse_target(raw: &str) -> Result<Target, String> {
    let mut rest = raw;
    let mut numbers: Vec<usize> = Vec::new();
    for _ in 0..2 {
        let Some((head, tail)) = rest.rsplit_once(':') else {
            break;
        };
        if tail.is_empty() || !tail.bytes().all(|byte| byte.is_ascii_digit()) {
            break;
        }
        let value = tail
            .parse::<usize>()
            .map_err(|_| format!("invalid position in `{raw}`"))?;
        numbers.push(value);
        rest = head;
    }
    if rest.is_empty() {
        return Err(format!("missing path in `{raw}`"));
    }
    let (line, column) = match numbers.as_slice() {
        [] => (None, 1),
        [line] => (Some(*line), 1),
        [column, line] => (Some(*line), *column),
        _ => unreachable!(),
    };
    if line == Some(0) {
        return Err("line numbers start at 1".to_string());
    }
    if column == 0 {
        return Err("columns start at 1".to_string());
    }
    Ok(Target {
        path: PathBuf::from(rest),
        line,
        column,
    })
}

/// The text printed by `--help`.
pub fn help() -> &'static str {
    concat!(
        "Kemori — a terminal-native IDE\n",
        "\n",
        "Usage:\n",
        "  kemori [OPTIONS] [PATH[:LINE[:COL]]]\n",
        "\n",
        "Arguments:\n",
        "  PATH                  Open a file or project on the welcome screen\n",
        "  PATH:LINE[:COL]       Open the file directly at a 1-based line and column\n",
        "\n",
        "Options:\n",
        "      --diff [PATH]     Show the working-tree diff for PATH, or the\n",
        "                        changed-files picker when PATH is omitted\n",
        "      --wait            Open the target immediately and stay attached until\n",
        "                        you quit (Kemori is always attached to the terminal)\n",
        "      --no-lsp          Do not start language servers for this session\n",
        "      --self-update     Download and install the latest release\n",
        "  -h, --help            Print this help and exit\n",
        "  -V, --version         Print the version and exit\n",
    )
}

/// The text printed by `--version`.
pub fn version() -> String {
    format!("kemori {}", env!("CARGO_PKG_VERSION"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(args: &[&str]) -> Cli {
        match parse(args.iter().copied()).unwrap() {
            Action::Run(cli) => cli,
            other => panic!("expected Run, got {other:?}"),
        }
    }

    #[test]
    fn parses_a_plain_path() {
        let cli = run(&["src/main.rs"]);
        let target = cli.target.unwrap();
        assert_eq!(target.path, PathBuf::from("src/main.rs"));
        assert_eq!(target.position(), None);
        assert!(!cli.diff && !cli.wait && !cli.no_lsp);
    }

    #[test]
    fn parses_line_and_column_positions() {
        let cli = run(&["src/main.rs:12"]);
        let target = cli.target.unwrap();
        assert_eq!(target.path, PathBuf::from("src/main.rs"));
        assert_eq!(target.position(), Some((11, 0)));

        let cli = run(&["src/main.rs:12:4"]);
        let target = cli.target.unwrap();
        assert_eq!(target.position(), Some((11, 3)));
    }

    #[test]
    fn parses_all_flags_and_the_literal_separator() {
        let cli = run(&["--diff", "--wait", "--no-lsp", "--", "-notes.txt"]);
        assert!(cli.diff && cli.wait && cli.no_lsp);
        assert_eq!(cli.target.unwrap().path, PathBuf::from("-notes.txt"));
    }

    #[test]
    fn diff_without_a_path_is_allowed() {
        let cli = run(&["--diff"]);
        assert!(cli.diff);
        assert!(cli.target.is_none());
    }

    #[test]
    fn rejects_unknown_options_and_bad_positions() {
        assert!(parse(["--wat"]).is_err());
        assert!(parse(["a.rs", "b.rs"]).is_err());
        assert!(parse(["a.rs:0"]).is_err());
        assert!(parse(["a.rs:2:0"]).is_err());
        assert!(parse(["--diff", "a.rs:2"]).is_err());
        assert_eq!(parse(["--self-update"]).unwrap(), Action::SelfUpdate);
        assert!(parse(["--self-update", "a.rs"]).is_err());
    }

    #[test]
    fn help_and_version_win_over_targets() {
        assert_eq!(parse(["--help", "a.rs"]).unwrap(), Action::Help);
        assert_eq!(parse(["-V"]).unwrap(), Action::Version);
        assert!(help().contains("\n      --no-lsp"));
        assert!(help().contains("--self-update"));
        assert!(version().starts_with("kemori "));
    }
}
