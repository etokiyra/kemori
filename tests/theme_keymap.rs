//! Light-theme legibility and key-chord contract tests.

use std::fs;
use std::path::{Path, PathBuf};

use kemori::app::App;
use kemori::commands::{CommandRegistry, keymap_markdown};
use kemori::settings::ThemeId;
use kemori::ui::theme::{self, Theme};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::style::Color;

fn temp_project(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("kemori-theme-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).unwrap();
    fs::write(dir.join("Cargo.toml"), "[package]\nname = \"demo\"\n").unwrap();
    fs::write(
        dir.join("src/main.rs"),
        "fn main() {\n    let value = 42;\n    println!(\"{value}\");\n}\n",
    )
    .unwrap();
    dir
}

fn app_with_file(file: &Path) -> App {
    let mut app = App::new(Some(file)).unwrap();
    app.open_path(file.to_path_buf());
    app
}

fn luminance(color: Color) -> Option<f64> {
    let Color::Rgb(red, green, blue) = color else {
        return None;
    };
    let channel = |value: u8| {
        let value = f64::from(value) / 255.0;
        if value <= 0.039_28 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    };
    Some(0.2126 * channel(red) + 0.7152 * channel(green) + 0.0722 * channel(blue))
}

fn contrast(a: Color, b: Color) -> f64 {
    let a = luminance(a).expect("foreground must be RGB");
    let b = luminance(b).expect("background must be RGB");
    let (light, dark) = if a > b { (a, b) } else { (b, a) };
    (light + 0.05) / (dark + 0.05)
}

fn foregrounds(theme: &Theme) -> Vec<(&'static str, Color)> {
    let mut colors = vec![
        ("accent", theme.accent),
        ("accent_soft", theme.accent_soft),
        ("star", theme.star),
        ("text", theme.text),
        ("text_bright", theme.text_bright),
        ("muted", theme.muted),
        ("faint", theme.faint),
        ("success", theme.success),
        ("warn", theme.warn),
        ("error", theme.error),
        ("info", theme.info),
        ("hint", theme.hint),
        ("bracket_match", theme.bracket_match),
    ];
    let syntax = theme.syntax;
    colors.extend([
        ("plain", syntax.plain),
        ("keyword", syntax.keyword),
        ("type", syntax.type_),
        ("function", syntax.function),
        ("string", syntax.string),
        ("number", syntax.number),
        ("comment", syntax.comment),
        ("macro", syntax.macro_),
        ("constant", syntax.constant),
        ("operator", syntax.operator),
        ("attribute", syntax.attribute),
    ]);
    colors
}

#[test]
fn daylight_text_meets_wcag_aa_on_its_surfaces() {
    let theme = theme::theme_for(ThemeId::Daylight);
    for (name, foreground) in foregrounds(theme) {
        for (surface, background) in [
            ("editor", theme.bg_dark),
            ("panel", theme.panel_bg),
            ("cursorline", theme.cursorline_bg),
        ] {
            let ratio = contrast(foreground, background);
            assert!(
                ratio >= 4.5,
                "Daylight {name} on {surface} is {ratio:.2}:1, below WCAG AA 4.5:1"
            );
        }
    }
    for (name, foreground) in [("text", theme.text), ("bright", theme.text_bright)] {
        for (surface, background) in [
            ("selection", theme.selection_bg),
            ("sidebar selection", theme.sidebar_selected_bg),
            ("search", theme.search_bg),
            ("current search", theme.search_current_bg),
            ("document highlight", theme.document_highlight_bg),
        ] {
            let ratio = contrast(foreground, background);
            assert!(
                ratio >= 4.5,
                "Daylight {name} on {surface} is {ratio:.2}:1, below WCAG AA 4.5:1"
            );
        }
    }
}

#[test]
fn daylight_keeps_dark_accents_small() {
    let dir = temp_project("light-surface");
    let file = dir.join("src/main.rs");
    let mut app = app_with_file(&file);
    theme::set_theme(ThemeId::Daylight);
    let backend = TestBackend::new(120, 30);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| kemori::ui::render(frame, &mut app))
        .unwrap();
    let buffer = terminal.backend().buffer();
    let mut painted = 0;
    let mut dark = 0;
    for y in 0..buffer.area.height {
        for x in 0..buffer.area.width {
            let Some(cell) = buffer.cell((x, y)) else {
                continue;
            };
            if cell.bg == Color::Reset {
                continue;
            }
            painted += 1;
            let value = luminance(cell.bg)
                .unwrap_or_else(|| panic!("Daylight painted non-RGB background {:?}", cell.bg));
            if value <= 0.5 {
                dark += 1;
                assert_eq!(
                    y,
                    buffer.area.height - 1,
                    "Daylight painted a dark surface outside the status bar at ({x}, {y})"
                );
            }
        }
    }
    assert!(
        painted > 0,
        "the light theme should paint at least one surface"
    );
    assert!(
        dark * 10 <= painted,
        "Daylight painted {dark} dark cells out of {painted}; only small accents are allowed"
    );
    theme::set_theme(ThemeId::Mellow);
    fs::remove_dir_all(&dir).ok();
}

fn valid_chord(chord: &str) -> bool {
    let mut parts = chord.split('+');
    let Some(key) = parts.next_back() else {
        return false;
    };
    if key.is_empty() {
        return false;
    }
    let named = [
        "Arrows", "Tab", "Enter", "Esc", "Space", "Home", "End", "PageUp", "PageDown", "↑", "↓",
        "←", "→",
    ];
    let key_ok = key.chars().count() == 1
        || named.contains(&key)
        || key
            .strip_prefix('F')
            .is_some_and(|number| number.parse::<u8>().is_ok());
    if !key_ok {
        return false;
    }
    parts.all(|modifier| matches!(modifier, "Ctrl" | "Shift" | "Alt"))
}

#[test]
fn command_shortcuts_are_unique_well_formed_and_documented() {
    let registry = CommandRegistry::builtin();
    let keymap = keymap_markdown();
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    for command in registry.all() {
        let Some(shortcut) = command.shortcut else {
            continue;
        };
        let lowercase = shortcut.to_ascii_lowercase();
        assert!(
            seen.insert(lowercase),
            "shortcut `{shortcut}` is bound to more than one command"
        );
        let chords: Vec<&str> = shortcut.split_whitespace().collect();
        assert!(
            (1..=2).contains(&chords.len()),
            "`{shortcut}` is not a one- or two-chord sequence"
        );
        for chord in chords {
            assert!(
                valid_chord(chord),
                "`{shortcut}` has an invalid chord `{chord}`"
            );
        }
        assert!(
            keymap.contains(&format!(
                "| {} | `{shortcut}` | {} |",
                command.category, command.title
            )),
            "`{shortcut}` ({}) is missing from the generated keymap",
            command.title
        );
    }
}
