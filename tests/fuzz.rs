//! Deterministic corpus and property fuzzing for providers and the regex engine.
//!
//! Quick properties run in the ordinary suite. The deeper runs are `#[ignore]`d
//! and executed by `scripts/fuzz.sh` / the CI fuzz job, where
//! `KEMORI_FUZZ_ITERATIONS` and `KEMORI_FUZZ_SEED` can reproduce a failure.

use std::time::{Duration, Instant};

use kemori::language::{HighlightState, LanguageId, LanguageProvider, LanguageService};
use kemori::regex::Regex;

/// Inputs that have historically been awkward for line lexers: unclosed
/// delimiters, embedded languages, CRLF, multibyte text, NULs and nesting.
const CORPUS: &[&str] = &[
    "",
    "\n\n",
    "fn main() {\n    let s = \"hello\";\n}\n",
    "/* block start\n still inside\n*/ tail",
    "#include <stdio.h>\nint main(void) { return 0; }\n",
    "<script>let x = `${a}`;</script><style>a { color: red; }</style>",
    "fn raw() { let s = r#\"raw \" text\"#; }",
    "// comment\r\nnext\r\ntrailing\r\n",
    "\"\"\"doc\nstring\n\"\"\"\n'''\n'",
    "é 日本語 😀 \0 \t",
    "{{ mustache }} ${interpolation} #{ruby}",
    "`unclosed template\nand another `",
    "'unclosed char\n\"unclosed string",
    "[[nested]] ((parens)) {{braces}} [a-z]^$.*+?",
    "<!-- comment --><div data-x='1'>text</div>",
    "SELECT * FROM t WHERE x = 'unterminated",
    "#!/usr/bin/env python3\nif x:\n    pass\n",
];

const FRAGMENTS: &[&str] = &[
    "fn ",
    "let ",
    "mut ",
    "/* ",
    "*/",
    "// ",
    "\"",
    "'",
    "`",
    "<script>",
    "</script>",
    "<style>",
    "</style>",
    "{{",
    "}}",
    "${",
    "}",
    "{",
    "(",
    ")",
    "[",
    "]",
    "#",
    "@",
    "\\",
    "\n",
    "\r\n",
    "\t",
    "    ",
    "é",
    "日本語",
    "😀",
    "\0",
    "0x1f",
    "1.0e10",
    "#include",
    "def ",
    "class ",
    "SELECT ",
    "-- ",
    ";; ",
];

const REGEX_ALPHABET: &[char] = &[
    'a', 'b', 'c', '0', '1', '.', '*', '+', '?', '[', ']', '^', '$', '\\', 'd', 'w', 's', '-', '(',
    ')', '|', '{', '}', ' ', '\n', 'é', '日',
];

const TEXT_ALPHABET: &[char] = &[
    'a', 'A', 'b', 'B', '0', '1', ' ', '\t', '\n', 'é', '日', '😀', '.', '*', '[', ']', '\\',
];

/// A fixed xorshift generator: reproducible on every platform without a crate.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed | 1)
    }

    fn next(&mut self) -> u64 {
        let mut value = self.0;
        value ^= value >> 12;
        value ^= value << 25;
        value ^= value >> 27;
        self.0 = value;
        value.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    fn below(&mut self, limit: usize) -> usize {
        if limit == 0 {
            0
        } else {
            (self.next() as usize) % limit
        }
    }

    fn pick<T: Copy>(&mut self, values: &[T]) -> T {
        values[self.below(values.len())]
    }
}

fn documents(rng: &mut Rng, generated: usize) -> Vec<String> {
    let mut docs: Vec<String> = CORPUS.iter().map(|text| (*text).to_string()).collect();
    docs.push("x".repeat(4096));
    for _ in 0..generated {
        let mut text = String::new();
        for _ in 0..rng.below(40) {
            text.push_str(rng.pick(FRAGMENTS));
        }
        docs.push(text);
    }
    docs
}

fn line_chars(lines: &[&str], line: usize) -> Option<usize> {
    lines.get(line).map(|text| text.chars().count())
}

fn check_provider(provider: &dyn LanguageProvider, text: &str) {
    let id = provider.id();
    let lines: Vec<&str> = text.split('\n').collect();

    let mut state = HighlightState::default();
    for line in &lines {
        let (spans, next) = provider.highlight(line, state);
        let length = line.chars().count();
        let rendered = format!("{spans:?}");
        let mut previous_end = 0;
        for span in spans {
            assert!(
                span.range.start <= span.range.end && span.range.end <= length,
                "{id:?}: span {:?} outside a line of {length} chars: {line:?} {rendered}",
                span.range
            );
            assert!(
                span.range.start >= previous_end,
                "{id:?}: overlapping or unsorted spans near {:?}: {line:?} {rendered}",
                span.range
            );
            previous_end = span.range.end;
        }
        state = next;
    }

    for diagnostic in provider.diagnostics(text) {
        assert!(
            diagnostic.start.line <= diagnostic.end.line,
            "{id:?}: diagnostic ends before it starts"
        );
        if diagnostic.start.line == diagnostic.end.line {
            assert!(
                diagnostic.start.col <= diagnostic.end.col,
                "{id:?}: diagnostic ends before it starts"
            );
        }
        if let Some(length) = line_chars(&lines, diagnostic.end.line) {
            assert!(
                diagnostic.end.col <= length,
                "{id:?}: diagnostic column {} past line length {length}",
                diagnostic.end.col
            );
        }
    }

    for symbol in provider.symbols(text) {
        assert!(!symbol.name.is_empty(), "{id:?}: empty symbol name");
        let length = line_chars(&lines, symbol.line)
            .unwrap_or_else(|| panic!("{id:?}: symbol line {} out of range", symbol.line));
        assert!(
            symbol.col <= length,
            "{id:?}: symbol column {} past line length {length}",
            symbol.col
        );
    }

    let probes = [
        (0, 0),
        (lines.len() / 2, lines[lines.len() / 2].chars().count() / 2),
        (
            lines.len().saturating_sub(1),
            lines.last().map(|line| line.chars().count()).unwrap_or(0),
        ),
    ];
    for (line, col) in probes {
        if let Some(symbol) = provider.definition(text, line, col) {
            assert!(!symbol.name.is_empty(), "{id:?}: empty definition name");
        }
        for location in provider.references(text, line, col) {
            assert!(
                location.col <= location.end_col,
                "{id:?}: reference ends before it starts"
            );
            if let Some(length) = line_chars(&lines, location.line) {
                assert!(
                    location.end_col <= length,
                    "{id:?}: reference column past line length {length}"
                );
            }
        }
        for completion in provider.completions(text, line, col) {
            assert!(
                !completion.label.is_empty(),
                "{id:?}: empty completion label"
            );
        }
        let _ = provider.hover(text, line, col);
    }
}

fn provider_fuzz(seed: u64, generated: usize) {
    let service = LanguageService::builtin();
    let mut rng = Rng::new(seed);
    let docs = documents(&mut rng, generated);
    let mut providers: Vec<LanguageId> = service.registry.iter().map(|p| p.id()).collect();
    providers.sort_by_key(|id| format!("{id:?}"));
    for id in providers {
        let provider = service.provider(id);
        for text in &docs {
            check_provider(provider, text);
        }
    }
}

fn random_pattern(rng: &mut Rng) -> String {
    let length = rng.below(20);
    (0..length).map(|_| rng.pick(REGEX_ALPHABET)).collect()
}

fn random_text(rng: &mut Rng) -> String {
    let length = rng.below(240);
    (0..length).map(|_| rng.pick(TEXT_ALPHABET)).collect()
}

fn check_regex(pattern: &str, text: &str) {
    let Ok(regex) = Regex::new(pattern) else {
        return;
    };
    let chars: Vec<char> = text.chars().collect();
    for case_insensitive in [false, true] {
        for from in [0, chars.len() / 2, chars.len()] {
            if let Some((start, end)) = regex.find(&chars, from, case_insensitive) {
                assert!(
                    start >= from && start <= end && end <= chars.len(),
                    "pattern {pattern:?} returned {start}..{end} for from {from} and len {}",
                    chars.len()
                );
            }
        }
        assert_eq!(
            regex.find(&chars, 0, case_insensitive).is_some(),
            regex.is_match(&chars, case_insensitive),
            "find/is_match disagree for {pattern:?}"
        );
    }
}

fn regex_fuzz(seed: u64, patterns: usize) {
    let mut rng = Rng::new(seed);
    for _ in 0..patterns {
        let pattern = random_pattern(&mut rng);
        let text = random_text(&mut rng);
        check_regex(&pattern, &text);
        // Arbitrary Unicode patterns must return Ok/Err rather than panic.
        let _ = Regex::new(&random_text(&mut rng));
    }
}

fn env_usize(name: &str, fallback: usize) -> usize {
    std::env::var(name)
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(fallback)
}

fn env_seed() -> u64 {
    std::env::var("KEMORI_FUZZ_SEED")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(0x00c0_ffee_1234_5678)
}

#[test]
fn providers_survive_a_deterministic_corpus() {
    provider_fuzz(0x1234_5678_9abc_def0, 8);
}

#[test]
fn regex_survives_deterministic_patterns() {
    regex_fuzz(0x0fed_cba9_8765_4321, 400);
}

#[test]
fn regex_literal_and_case_properties_hold() {
    let mut rng = Rng::new(0x5555);
    for _ in 0..200 {
        let text = random_text(&mut rng);
        let chars: Vec<char> = text.chars().collect();
        for literal in ['a', 'Z', '0', '_', ' ', 'é', '日'] {
            let regex = Regex::new(&literal.to_string()).unwrap();
            let expected = chars.iter().position(|ch| *ch == literal);
            assert_eq!(
                regex.find(&chars, 0, false),
                expected.map(|index| (index, index + 1)),
                "literal {literal:?} in {text:?}"
            );
        }
        let regex = Regex::new("a").unwrap();
        let expected = chars.iter().position(|ch| ch.eq_ignore_ascii_case(&'a'));
        assert_eq!(
            regex.find(&chars, 0, true),
            expected.map(|index| (index, index + 1)),
            "case-insensitive a in {text:?}"
        );
    }
}

#[test]
fn pathological_regex_hits_its_step_budget_without_hanging() {
    let pattern = "a*".repeat(40) + "b";
    let regex = Regex::new(&pattern).unwrap();
    let text: Vec<char> = "a".repeat(4000).chars().collect();
    let started = Instant::now();
    let _ = regex.find(&text, 0, false);
    let elapsed = started.elapsed();
    assert!(
        elapsed < Duration::from_secs(5),
        "pathological pattern took {elapsed:?}"
    );
}

#[test]
#[ignore = "deep deterministic fuzz: run by scripts/fuzz.sh and CI"]
fn deep_provider_fuzz() {
    provider_fuzz(env_seed(), env_usize("KEMORI_FUZZ_ITERATIONS", 300));
}

#[test]
#[ignore = "deep deterministic fuzz: run by scripts/fuzz.sh and CI"]
fn deep_regex_fuzz() {
    regex_fuzz(
        env_seed() ^ 0x9e37_79b9_7f4a_7c15,
        env_usize("KEMORI_FUZZ_ITERATIONS", 300) * 20,
    );
}
