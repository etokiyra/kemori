//! Throughput benchmark for Kemori's hand-written highlighters.
//!
//! Run with `sh scripts/bench-highlighters.sh`. This measures the real
//! line-oriented provider path (state carried across lines), not a synthetic
//! tokenizer in isolation. It is intentionally a development harness rather than
//! a CI budget: provider throughput is already far above interactive needs.

use std::time::Instant;

use kemori::language::{HighlightState, LanguageService};

const SOURCE: &str = r##"// comment with a "string" and a number 42
fn example(value: i32) -> i32 {
    let text = "hello, world";
    let other = r#"raw "quoted" text"#;
    if value > 0 {
        println!("{}", text);
    }
    value + 1
}

/* a block comment
   with several lines
   and punctuation: {} [] () */
struct Point { x: i32, y: i32 }
"##;

const TARGET_BYTES: usize = 1024 * 1024;
const PASSES: usize = 3;

fn main() {
    let service = LanguageService::builtin();
    let line_count = SOURCE.lines().count().max(1);
    let repeats = TARGET_BYTES / SOURCE.len().max(1);
    let lines: Vec<String> = SOURCE
        .lines()
        .map(str::to_string)
        .cycle()
        .take(line_count * repeats.max(1))
        .collect();
    let bytes: usize = lines.iter().map(|line| line.len() + 1).sum();

    println!(
        "{:<18} {:>10} {:>10} {:>12} {:>12}",
        "provider", "lines", "MiB", "median ms", "MiB/s"
    );
    let mut rows: Vec<(String, usize, usize, f64)> = Vec::new();
    for provider in service.registry.iter() {
        let mut samples = Vec::with_capacity(PASSES);
        let mut spans = 0usize;
        for _ in 0..PASSES {
            let started = Instant::now();
            let mut state = HighlightState::default();
            for line in &lines {
                let (found, next) = provider.highlight(line, state);
                spans = spans.wrapping_add(std::hint::black_box(found.len()));
                state = next;
            }
            samples.push(started.elapsed().as_secs_f64() * 1000.0);
        }
        std::hint::black_box(spans);
        samples.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let median = samples[samples.len() / 2];
        let mib = bytes as f64 / (1024.0 * 1024.0);
        let mib_per_sec = mib / (median / 1000.0);
        rows.push((format!("{:?}", provider.id()), lines.len(), bytes, median));
        println!(
            "{:<18} {:>10} {:>10.2} {:>12.3} {:>12.1}",
            rows.last().unwrap().0,
            rows.last().unwrap().1,
            mib,
            median,
            mib_per_sec
        );
    }

    let total_lines: usize = rows.iter().map(|row| row.1).sum();
    let total_bytes: usize = rows.iter().map(|row| row.2).sum();
    let slowest = rows
        .iter()
        .max_by(|a, b| a.3.partial_cmp(&b.3).unwrap_or(std::cmp::Ordering::Equal));
    println!(
        "\n{} providers, {} lines, {:.1} MiB total; slowest median {:.3} ms",
        rows.len(),
        total_lines,
        total_bytes as f64 / (1024.0 * 1024.0),
        slowest.map(|row| row.3).unwrap_or(0.0)
    );
}
