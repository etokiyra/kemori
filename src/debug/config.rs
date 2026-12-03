//! Per-project launch overrides for the debugger.
//!
//! The inferred launch plan stays the default; these fields let a user supply
//! the program, arguments, working directory and environment without a
//! `launch.json`. Values are stored in the project session.

use std::path::{Path, PathBuf};

/// User-supplied launch overrides.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LaunchConfig {
    pub program: String,
    pub arguments: String,
    pub cwd: String,
    pub environment: String,
}

impl LaunchConfig {
    pub fn is_empty(&self) -> bool {
        self.program.trim().is_empty()
            && self.arguments.trim().is_empty()
            && self.cwd.trim().is_empty()
            && self.environment.trim().is_empty()
    }

    /// Resolve the program override, or keep the inferred program.
    pub fn program_path(&self, root: &Path, inferred: &Path) -> PathBuf {
        let program = self.program.trim();
        if program.is_empty() {
            return inferred.to_path_buf();
        }
        resolve(root, program)
    }

    /// Resolve the working-directory override, or use the workspace root.
    pub fn working_directory(&self, root: &Path) -> PathBuf {
        let cwd = self.cwd.trim();
        if cwd.is_empty() {
            root.to_path_buf()
        } else {
            resolve(root, cwd)
        }
    }

    /// Arguments parsed with simple single/double quote support.
    pub fn arguments(&self) -> Vec<String> {
        split_arguments(&self.arguments)
    }

    /// `KEY=VALUE` pairs separated by whitespace or commas.
    pub fn environment(&self) -> Vec<(String, String)> {
        self.environment
            .split(|character: char| character == ',' || character.is_whitespace())
            .filter_map(|pair| {
                let (key, value) = pair.split_once('=')?;
                let key = key.trim();
                (!key.is_empty()).then(|| (key.to_string(), value.to_string()))
            })
            .collect()
    }
}

fn resolve(root: &Path, value: &str) -> PathBuf {
    let path = PathBuf::from(value);
    if path.is_absolute() {
        path
    } else {
        root.join(path)
    }
}

/// Parse a command-line string, supporting `'single'` and `"double"` quotes.
pub fn split_arguments(input: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut quote = None;
    let mut escaped = false;
    for character in input.chars() {
        if escaped {
            current.push(character);
            escaped = false;
            continue;
        }
        match character {
            '\\' if quote != Some('\'') => escaped = true,
            '\'' | '"' => {
                if quote == Some(character) {
                    quote = None;
                } else if quote.is_none() {
                    quote = Some(character);
                } else {
                    current.push(character);
                }
            }
            character if character.is_whitespace() && quote.is_none() => {
                if !current.is_empty() {
                    args.push(std::mem::take(&mut current));
                }
            }
            character => current.push(character),
        }
    }
    if escaped {
        current.push('\\');
    }
    if !current.is_empty() {
        args.push(current);
    }
    args
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_quoted_arguments() {
        assert_eq!(
            split_arguments("--name 'hello world' \"two words\" plain"),
            vec!["--name", "hello world", "two words", "plain"]
        );
        assert_eq!(split_arguments(""), Vec::<String>::new());
        assert_eq!(split_arguments("a\\ b"), vec!["a b"]);
    }

    #[test]
    fn parses_environment_pairs() {
        let config = LaunchConfig {
            environment: "A=1, B=two C=three".to_string(),
            ..Default::default()
        };
        assert_eq!(
            config.environment(),
            vec![
                ("A".to_string(), "1".to_string()),
                ("B".to_string(), "two".to_string()),
                ("C".to_string(), "three".to_string()),
            ]
        );
    }

    #[test]
    fn resolves_relative_paths() {
        let root = Path::new("/project");
        let config = LaunchConfig {
            program: "bin/app".to_string(),
            cwd: "sub".to_string(),
            ..Default::default()
        };
        assert_eq!(
            config.program_path(root, Path::new("/inferred")),
            PathBuf::from("/project/bin/app")
        );
        assert_eq!(
            config.working_directory(root),
            PathBuf::from("/project/sub")
        );
    }
}
