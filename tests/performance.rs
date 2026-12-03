//! Reproducible performance budgets.
//!
//! These are deliberately opt-in (`cargo test --release --test performance --
//! --ignored`) because they create a 50 MB file and a 100k-file project. CI runs
//! them in a dedicated job so a regression fails the build without slowing every
//! ordinary test run.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use kemori::app::App;
use ratatui::Terminal;
use ratatui::backend::TestBackend;

// Measured on a release build: startup ~300 ms (including the deliberate
// background warm-up), 50 MiB open ~188 ms, 100k-file scan ~116 ms, frame
// average ~1.1 ms / p95 ~1.8 ms. These budgets keep a large margin for slower
// CI filesystems while still catching a meaningful regression.
const STARTUP_BUDGET: Duration = Duration::from_secs(2);
const LARGE_FILE_BUDGET: Duration = Duration::from_secs(3);
const PROJECT_SCAN_BUDGET: Duration = Duration::from_secs(5);
const FRAME_AVERAGE_BUDGET: Duration = Duration::from_millis(16);
const FRAME_P95_BUDGET: Duration = Duration::from_millis(33);

struct TempTree {
    path: PathBuf,
}

impl TempTree {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("kemori-perf-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempTree {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn small_project(name: &str) -> TempTree {
    let tree = TempTree::new(name);
    fs::create_dir_all(tree.path().join("src")).unwrap();
    fs::write(
        tree.path().join("Cargo.toml"),
        "[package]\nname = \"perf\"\n",
    )
    .unwrap();
    fs::write(
        tree.path().join("src/main.rs"),
        "fn main() {\n    println!(\"perf\");\n}\n",
    )
    .unwrap();
    tree
}

fn large_file(path: &Path, bytes: usize) {
    let mut file = std::io::BufWriter::new(fs::File::create(path).unwrap());
    let line = "fn generated(value: usize) -> usize { value + 1 }\n";
    let mut written = 0;
    while written < bytes {
        file.write_all(line.as_bytes()).unwrap();
        written += line.len();
    }
    file.flush().unwrap();
}

fn percentile(samples: &mut [Duration], percent: usize) -> Duration {
    samples.sort();
    let index = (samples.len() * percent / 100).min(samples.len() - 1);
    samples[index]
}

#[test]
#[ignore = "performance budget: run explicitly or in the CI performance job"]
fn startup_budget() {
    let tree = small_project("startup");
    let started = Instant::now();
    let app = App::new(Some(tree.path())).unwrap();
    let elapsed = started.elapsed();
    assert!(app.editor.is_empty());
    eprintln!("startup: {elapsed:?} (budget {STARTUP_BUDGET:?})");
    assert!(
        elapsed < STARTUP_BUDGET,
        "startup took {elapsed:?}, over the {STARTUP_BUDGET:?} budget"
    );
}

#[test]
#[ignore = "performance budget: run explicitly or in the CI performance job"]
fn fifty_megabyte_file_budget() {
    let tree = small_project("large-file");
    let file = tree.path().join("src/generated.rs");
    large_file(&file, 50 * 1024 * 1024);
    let mut app = App::new(Some(tree.path())).unwrap();

    let started = Instant::now();
    app.open_path(file);
    let elapsed = started.elapsed();
    let document = app.editor.active_document().expect("the large file opened");
    assert!(document.is_large_file());
    eprintln!("open 50 MiB: {elapsed:?} (budget {LARGE_FILE_BUDGET:?})");
    assert!(
        elapsed < LARGE_FILE_BUDGET,
        "opening 50 MiB took {elapsed:?}, over the {LARGE_FILE_BUDGET:?} budget"
    );
}

#[test]
#[ignore = "performance budget: run explicitly or in the CI performance job"]
fn hundred_thousand_file_project_budget() {
    let tree = TempTree::new("100k");
    for directory in 0..100 {
        let dir = tree.path().join(format!("module-{directory:03}"));
        fs::create_dir_all(&dir).unwrap();
        for file in 0..1000 {
            fs::File::create(dir.join(format!("file-{file:04}.rs"))).unwrap();
        }
    }

    let started = Instant::now();
    let files = kemori::filesystem::collect_files(tree.path(), 100_000);
    let elapsed = started.elapsed();
    assert_eq!(files.len(), 100_000);
    eprintln!("scan 100k files: {elapsed:?} (budget {PROJECT_SCAN_BUDGET:?})");
    assert!(
        elapsed < PROJECT_SCAN_BUDGET,
        "scanning 100k files took {elapsed:?}, over the {PROJECT_SCAN_BUDGET:?} budget"
    );
}

#[test]
#[ignore = "performance budget: run explicitly or in the CI performance job"]
fn frame_latency_budget() {
    let tree = small_project("frames");
    let file = tree.path().join("src/main.rs");
    let mut body = String::new();
    for line in 0..5000 {
        body.push_str(&format!("fn generated_{line}() -> usize {{ {line} }}\n"));
    }
    fs::write(&file, body).unwrap();
    let mut app = App::new(Some(tree.path())).unwrap();
    app.open_path(file);
    let backend = TestBackend::new(120, 40);
    let mut terminal = Terminal::new(backend).unwrap();

    // Warm caches (layout, theme, highlight windows) before measuring.
    for _ in 0..5 {
        terminal
            .draw(|frame| kemori::ui::render(frame, &mut app))
            .unwrap();
    }
    let mut samples = Vec::new();
    for _ in 0..60 {
        let started = Instant::now();
        terminal
            .draw(|frame| kemori::ui::render(frame, &mut app))
            .unwrap();
        samples.push(started.elapsed());
    }
    let total: Duration = samples.iter().sum();
    let average = total / u32::try_from(samples.len()).unwrap();
    let p95 = percentile(&mut samples, 95);
    eprintln!(
        "frame latency: average {average:?}, p95 {p95:?} (budgets {FRAME_AVERAGE_BUDGET:?}/{FRAME_P95_BUDGET:?})"
    );
    assert!(
        average < FRAME_AVERAGE_BUDGET,
        "average frame latency {average:?} exceeded {FRAME_AVERAGE_BUDGET:?}"
    );
    assert!(
        p95 < FRAME_P95_BUDGET,
        "p95 frame latency {p95:?} exceeded {FRAME_P95_BUDGET:?}"
    );
}
