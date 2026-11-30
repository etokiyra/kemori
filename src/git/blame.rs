use super::*;

/// One annotated source line from `git blame`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GitBlameLine {
    /// 1-based line number in the working file.
    pub line: usize,
    pub hash: String,
    pub short: String,
    pub author: String,
    pub date: String,
    pub text: String,
}

/// Annotate every line of `path` with the commit that last changed it.
pub fn blame(root: &Path, path: &Path) -> Result<Vec<GitBlameLine>, String> {
    let path = path.to_string_lossy().to_string();
    let output = run_captured_checked(
        root,
        &["blame", "--line-porcelain", "--", path.as_str()],
        4 * 1024 * 1024,
    )?;
    Ok(parse_blame(&output))
}

/// Parse `git blame --line-porcelain` output.
fn parse_blame(output: &str) -> Vec<GitBlameLine> {
    let mut lines = Vec::new();
    let mut hash = String::new();
    let mut short = String::new();
    let mut line_number = 0;
    let mut author = String::new();
    let mut date = String::new();

    for entry in output.lines() {
        if let Some(text) = entry.strip_prefix('\t') {
            if line_number > 0 && !hash.is_empty() {
                lines.push(GitBlameLine {
                    line: line_number,
                    hash: hash.clone(),
                    short: short.clone(),
                    author: author.clone(),
                    date: date.clone(),
                    text: text.to_string(),
                });
            }
            continue;
        }
        if entry.starts_with("author ") {
            author = entry.trim_start_matches("author ").to_string();
            continue;
        }
        if let Some(time) = entry.strip_prefix("author-time ") {
            date = time
                .parse::<i64>()
                .ok()
                .map(format_epoch_date)
                .unwrap_or_default();
            continue;
        }
        let mut fields = entry.split_whitespace();
        let Some(first) = fields.next() else {
            continue;
        };
        let candidate = first.trim_start_matches('^');
        if candidate.len() == 40 && candidate.chars().all(|c| c.is_ascii_hexdigit()) {
            hash = candidate.to_string();
            short = hash.chars().take(8).collect();
            author.clear();
            date.clear();
            line_number = fields
                .nth(1)
                .and_then(|value| value.parse().ok())
                .unwrap_or(0);
        }
    }
    lines
}

/// Convert a Unix timestamp to a UTC `YYYY-MM-DD` date.
pub(super) fn format_epoch_date(seconds: i64) -> String {
    let days = seconds.div_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let mut year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = mp + if mp < 10 { 3 } else { -9 };
    if month <= 2 {
        year += 1;
    }
    format!("{year:04}-{month:02}-{day:02}")
}
