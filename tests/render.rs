//! Rendering smoke tests using ratatui's `TestBackend`.
//!
//! These prove the full UI composes real application state without a terminal.

use std::fs;
use std::path::{Path, PathBuf};

use kemori::app::App;
use kemori::app::ToastKind;
use kemori::app::overlay::{DiffState, Overlay};
use kemori::commands::ids;
use kemori::language::diagnostics::{Diagnostic, Severity, TextPos};
use kemori::ui::theme;
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::style::{Color, Modifier};

fn temp_project(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("kemori-render-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).unwrap();
    fs::write(dir.join("Cargo.toml"), "[package]\nname = \"demo\"\n").unwrap();
    fs::write(
        dir.join("src/main.rs"),
        "fn main() {\n    println!(\"hi\");\n}\n",
    )
    .unwrap();
    dir
}

/// Build an app and open `file`, settling detection, as these editor-rendering
/// tests expect a document to be active. Detection runs on the background worker
/// behind queued git/tool probes, so wait for the result rather than assuming a
/// fixed delay.
fn app_with_file(file: &Path) -> App {
    let mut app = App::new(Some(file)).unwrap();
    app.open_path(file.to_path_buf());
    let expected_known = std::fs::read(file)
        .map(|bytes| bytes.starts_with(b"#!"))
        .unwrap_or(false)
        || file
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| app.language.language_for_extension(extension).is_some());
    if expected_known {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while app
            .editor
            .active_document()
            .is_some_and(|doc| doc.buffer.language == kemori::language::LanguageId::Unknown)
            && std::time::Instant::now() < deadline
        {
            app.pump_background(std::time::Duration::from_millis(20));
        }
    } else {
        app.pump_background(std::time::Duration::from_millis(300));
    }
    app
}

fn draw(app: &mut App) -> String {
    draw_at(app, 120, 30)
}

fn draw_at(app: &mut App, width: u16, height: u16) -> String {
    let backend = TestBackend::new(width, height);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| kemori::ui::render(frame, app))
        .unwrap();

    let buffer = terminal.backend().buffer();
    let mut out = String::new();
    for y in 0..buffer.area.height {
        for x in 0..buffer.area.width {
            let symbol = buffer.cell((x, y)).map(|c| c.symbol()).unwrap_or(" ");
            out.push_str(symbol);
        }
        out.push('\n');
    }
    out
}

fn cleanup(dir: &Path) {
    fs::remove_dir_all(dir).ok();
}

#[test]
fn renders_project_tree_and_rust_file() {
    let dir = temp_project("editor");
    let file = dir.join("src/main.rs");
    let mut app = app_with_file(&file);

    let screen = draw(&mut app);
    assert!(screen.contains("kemori"), "header missing:\n{screen}");
    assert!(screen.contains("files"), "sidebar missing:\n{screen}");
    assert!(screen.contains("main.rs"), "file name missing:\n{screen}");
    assert!(screen.contains("fn main"), "code missing:\n{screen}");
    assert!(screen.contains("Rust"), "language missing:\n{screen}");
    assert!(
        screen.contains("src › main.rs"),
        "breadcrumbs missing:\n{screen}"
    );
    assert!(
        screen.contains("outline 1"),
        "document outline missing:\n{screen}"
    );

    cleanup(&dir);
}

#[test]
fn renders_indent_guides_at_the_detected_width() {
    let dir = temp_project("indent-guides");
    let file = dir.join("app.ts");
    fs::write(&file, "function f() {\n  if (x) {\n    y();\n  }\n}\n").unwrap();
    let mut app = app_with_file(&file);

    let screen = draw(&mut app);
    assert!(screen.contains('│'), "indent guide missing:\n{screen}");

    cleanup(&dir);
}

#[test]
fn folded_block_hides_its_lines_and_marks_the_header() {
    let dir = temp_project("folding");
    let file = dir.join("src/main.rs");
    let mut app = app_with_file(&file);
    app.execute_command(ids::FOLD_TOGGLE);

    let screen = draw(&mut app);
    assert!(
        !screen.contains("println!"),
        "folded line should be hidden:\n{screen}"
    );
    assert!(
        screen.contains('▸'),
        "the fold header should be marked:\n{screen}"
    );

    cleanup(&dir);
}

#[test]
fn breakpoint_marker_is_rendered_in_the_gutter() {
    let dir = temp_project("breakpoint");
    let file = dir.join("src/main.rs");
    let mut app = app_with_file(&file);
    app.execute_command(ids::TOGGLE_BREAKPOINT);

    let screen = draw(&mut app);
    assert!(screen.contains('●'), "breakpoint marker missing:\n{screen}");

    cleanup(&dir);
}

#[test]
fn renders_the_signature_help_popup() {
    use kemori::app::overlay::SignatureState;
    use kemori::language::lsp::convert::{Signature, SignatureHelp};

    let dir = temp_project("signature-popup");
    let file = dir.join("src/main.rs");
    let mut app = app_with_file(&file);
    app.signature = Some(SignatureState {
        help: SignatureHelp {
            signatures: vec![Signature {
                label: "fn add(a: i32, b: i32) -> i32".to_string(),
                parameters: vec!["a: i32".to_string(), "b: i32".to_string()],
                documentation: Some("Adds two numbers".to_string()),
                parameter_documentation: vec![
                    "The first number".to_string(),
                    "The second number".to_string(),
                ],
            }],
            active: 0,
            parameter: 1,
        },
        anchor: Some((10, 5)),
    });

    let screen = draw(&mut app);
    assert!(screen.contains("fn add"), "signature missing:\n{screen}");
    assert!(
        screen.contains("Adds two numbers"),
        "signature documentation missing:\n{screen}"
    );
    assert!(
        screen.contains("param: The second number"),
        "parameter documentation missing:\n{screen}"
    );

    cleanup(&dir);
}

#[test]
fn renders_a_unified_diff_overlay() {
    let dir = temp_project("diff-view");
    let file = dir.join("src/main.rs");
    let mut app = app_with_file(&file);

    app.overlay = Overlay::Diff(DiffState::from_unified(
        "working tree · src/main.rs",
        "--- a/src/main.rs\n+++ b/src/main.rs\n@@ -1 +1,2 @@\n fn main() {}\n+// added\n",
    ));

    let screen = draw(&mut app);
    assert!(
        screen.contains("working tree"),
        "diff title missing:\n{screen}"
    );
    assert!(screen.contains("@@"), "hunk marker missing:\n{screen}");
    assert!(screen.contains("added"), "added line missing:\n{screen}");

    cleanup(&dir);
}

#[test]
fn renders_the_variable_tree() {
    let dir = temp_project("variable-tree");
    let file = dir.join("src/main.rs");
    let mut app = app_with_file(&file);

    let scope = app.debug.variable_tree.add_scope("Locals", 5);
    app.debug
        .variable_tree
        .add_child(scope, "count", "3", "int", 0);
    let object = app
        .debug
        .variable_tree
        .add_child(scope, "user", "{...}", "User", 9);
    app.debug.variable_tree.begin_fetch(object);
    app.debug
        .variable_tree
        .add_child(object, "name", "Ada", "String", 0);
    app.debug.variable_tree.mark_loaded(object);
    app.overlay = Overlay::Variables;

    let screen = draw(&mut app);
    assert!(
        screen.contains("Variables"),
        "tree title missing:\n{screen}"
    );
    assert!(screen.contains("Locals"), "scope missing:\n{screen}");
    assert!(screen.contains("count = 3"), "variable missing:\n{screen}");
    assert!(
        screen.contains("name = Ada"),
        "expanded child missing:\n{screen}"
    );
    assert!(
        screen.contains("→ expand"),
        "tree footer missing:\n{screen}"
    );

    cleanup(&dir);
}

#[test]
fn renders_inline_diagnostics() {
    let dir = temp_project("inline-diag");
    let file = dir.join("src/main.rs");
    let mut app = app_with_file(&file);
    {
        let doc = app.editor.active_document_mut().unwrap();
        doc.set_lsp_diagnostics(vec![Diagnostic::new(
            TextPos::new(1, 4),
            TextPos::new(1, 9),
            Severity::Warning,
            "unused variable",
        )]);
    }

    let screen = draw(&mut app);
    assert!(
        screen.contains("unused variable"),
        "inline diagnostic missing:\n{screen}"
    );

    cleanup(&dir);
}

#[test]
fn renders_welcome_when_no_file_open() {
    let dir = temp_project("welcome");
    let mut app = App::new(Some(&dir)).unwrap();

    let screen = draw(&mut app);
    assert!(screen.contains("KEMORI"), "welcome missing:\n{screen}");
    assert!(
        screen.contains("Create a new project"),
        "welcome menu missing:\n{screen}"
    );

    cleanup(&dir);
}

#[test]
fn renders_a_welcome_scene() {
    let dir = temp_project("scene");
    let mut app = App::new(Some(&dir)).unwrap();
    app.welcome_scene = kemori::ui::art::WelcomeScene::Cozy;

    let screen = draw(&mut app);
    assert!(screen.contains('ω'), "familiar missing:\n{screen}");
    assert!(screen.contains("KEMORI"), "wordmark missing:\n{screen}");

    cleanup(&dir);
}

#[test]
fn renders_every_welcome_scene() {
    let dir = temp_project("all-scenes");
    for scene in kemori::ui::art::WelcomeScene::ALL {
        let mut app = App::new(Some(&dir)).unwrap();
        app.welcome_scene = scene;
        let screen = draw(&mut app);
        assert!(
            screen.contains('ω'),
            "{scene:?} should show the familiar:\n{screen}"
        );
        assert!(
            screen.contains("KEMORI"),
            "{scene:?} should show the wordmark"
        );
    }
    cleanup(&dir);
}

#[test]
fn welcome_degrades_on_a_small_terminal() {
    let dir = temp_project("small-welcome");
    let mut app = App::new(Some(&dir)).unwrap();
    app.tree_visible = false;
    app.welcome_scene = kemori::ui::art::WelcomeScene::Study;

    // Too short for the scene, so it falls back to the wordmark and menu.
    let screen = draw_at(&mut app, 44, 14);
    assert!(
        screen.contains("KEMORI"),
        "the welcome should stay usable when small:\n{screen}"
    );
    cleanup(&dir);
}

#[test]
fn frozen_motion_still_renders_the_welcome() {
    let dir = temp_project("frozen");
    let mut app = App::new(Some(&dir)).unwrap();
    app.motion = false;

    let screen = draw(&mut app);
    assert!(screen.contains("KEMORI"), "welcome missing:\n{screen}");

    cleanup(&dir);
}

#[test]
fn command_palette_renders_overlay() {
    let dir = temp_project("palette");
    let file = dir.join("src/main.rs");
    let mut app = app_with_file(&file);
    app.execute_command(ids::PALETTE);

    let screen = draw(&mut app);
    assert!(
        screen.contains("Command Palette"),
        "palette missing:\n{screen}"
    );
    assert!(screen.contains("Save"), "commands missing:\n{screen}");
    assert!(
        screen.contains("Esc close"),
        "picker footer missing:\n{screen}"
    );

    cleanup(&dir);
}

#[test]
fn picker_empty_state_is_personable() {
    let dir = temp_project("picker-empty");
    let file = dir.join("src/main.rs");
    let mut app = app_with_file(&file);
    app.execute_command(ids::QUICK_OPEN);
    if let Overlay::Picker(picker) = &mut app.overlay {
        picker.query = "zzzzzzzz".to_string();
        picker.refilter();
    }

    let screen = draw(&mut app);
    assert!(
        screen.contains('ω'),
        "the familiar should greet an empty result:\n{screen}"
    );
    assert!(screen.contains("no matches"), "missing message:\n{screen}");

    cleanup(&dir);
}

#[test]
fn prompt_shows_confirm_hint() {
    let dir = temp_project("prompt-hint");
    let file = dir.join("src/main.rs");
    let mut app = app_with_file(&file);
    app.execute_command(ids::GOTO_LINE);

    let screen = draw(&mut app);
    assert!(
        screen.contains("Esc cancel"),
        "prompt hint missing:\n{screen}"
    );

    cleanup(&dir);
}

#[test]
fn split_renders_both_documents() {
    let dir = temp_project("split-render");
    let a = dir.join("src/main.rs");
    let b = dir.join("src/lib.rs");
    fs::write(&a, "fn main() {}\n").unwrap();
    fs::write(&b, "pub fn kemori_split() {}\n").unwrap();
    let mut app = app_with_file(&a);
    app.open_path(b.clone());
    app.execute_command(ids::SPLIT);

    let screen = draw(&mut app);
    assert!(screen.contains("fn main"), "left pane missing:\n{screen}");
    assert!(
        screen.contains("kemori_split"),
        "right pane missing:\n{screen}"
    );
    assert!(screen.contains("│"), "separator missing:\n{screen}");

    cleanup(&dir);
}

#[test]
fn renders_toast_notification() {
    let dir = temp_project("toast-render");
    let file = dir.join("src/main.rs");
    let mut app = app_with_file(&file);
    app.push_toast(ToastKind::Success, "Formatted main.rs");

    let screen = draw(&mut app);
    assert!(
        screen.contains("Formatted main.rs"),
        "toast missing:\n{screen}"
    );

    cleanup(&dir);
}

#[test]
fn welcome_menu_lists_home_actions() {
    let dir = temp_project("welcome-menu");
    let mut app = App::new(Some(&dir)).unwrap();

    let screen = draw(&mut app);
    assert!(screen.contains("Open a file"), "menu missing:\n{screen}");
    assert!(
        screen.contains("Create a new project"),
        "create action missing:\n{screen}"
    );
    assert!(
        screen.contains("↑↓ choose"),
        "navigation hint missing:\n{screen}"
    );

    cleanup(&dir);
}

#[test]
fn welcome_renders_on_a_small_terminal() {
    let dir = temp_project("welcome-small");
    let mut app = App::new(Some(&dir)).unwrap();

    let screen = draw_at(&mut app, 40, 10);
    assert!(screen.contains("KEMORI"), "wordmark missing:\n{screen}");

    cleanup(&dir);
}

#[test]
fn new_project_overlay_renders_its_first_step() {
    let dir = temp_project("new-project-overlay");
    let mut app = App::new(Some(&dir)).unwrap();
    app.execute_command(ids::NEW_PROJECT);

    let screen = draw(&mut app);
    assert!(screen.contains("New Project"), "title missing:\n{screen}");
    assert!(
        screen.contains("use this folder"),
        "folder choice missing:\n{screen}"
    );

    cleanup(&dir);
}

#[test]
fn statusline_uses_mellow_panel_background() {
    let dir = temp_project("statusbg");
    let file = dir.join("src/main.rs");
    let mut app = app_with_file(&file);
    let backend = TestBackend::new(100, 24);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| kemori::ui::render(frame, &mut app))
        .unwrap();

    let buffer = terminal.backend().buffer();
    let y = buffer.area.height - 1;
    let has_panel = (0..buffer.area.width).any(|x| {
        buffer
            .cell((x, y))
            .is_some_and(|cell| cell.bg == theme::panel_bg())
    });
    assert!(
        has_panel,
        "statusline should use the Mellow panel background"
    );
    cleanup(&dir);
}

#[test]
fn soft_wrap_splits_a_long_line_across_rows() {
    let dir = temp_project("softwrap");
    let file = dir.join("src/main.rs");
    fs::write(&file, format!("let value = \"{}\";\n", "x".repeat(120))).unwrap();

    // Count the screen rows that show part of the filler. Without wrapping the
    // 120 characters only have one row of room; with wrapping they span several.
    let filler_rows = |screen: &str| screen.lines().filter(|line| line.contains('x')).count();

    let mut app = app_with_file(&file);
    app.tree_visible = false;
    let unwrapped = draw_at(&mut app, 40, 12);
    assert_eq!(filler_rows(&unwrapped), 1, "no wrap: one visible row");

    app.wrap = true;
    let wrapped = draw_at(&mut app, 40, 12);
    assert!(
        filler_rows(&wrapped) >= 3,
        "soft wrap should spread the line over several rows"
    );
    cleanup(&dir);
}

#[test]
fn soft_wrap_follows_the_cursor_to_the_end_of_a_long_line() {
    let dir = temp_project("softwrapcursor");
    let file = dir.join("src/main.rs");
    let filler = "y".repeat(600);
    fs::write(&file, format!("let value = \"HEAD{filler}TAIL\";\n")).unwrap();

    let mut app = app_with_file(&file);
    app.wrap = true;
    app.tree_visible = false;
    app.editor.active_document_mut().unwrap().move_end(false);
    let screen = draw_at(&mut app, 40, 12);
    assert!(
        screen.contains("TAIL"),
        "the viewport must scroll to keep the wrapped cursor visible"
    );
    assert!(
        !screen.contains("HEAD"),
        "the head is far above the scrolled viewport"
    );
    cleanup(&dir);
}

#[test]
fn soft_wrap_renders_secondary_cursors() {
    let dir = temp_project("wrapmulti");
    let file = dir.join("src/main.rs");
    let filler = "x".repeat(60);
    fs::write(&file, format!("let a = needle; {filler} let b = needle;\n")).unwrap();

    let mut app = app_with_file(&file);
    app.tree_visible = false;
    app.wrap = true;
    app.editor
        .active_document_mut()
        .unwrap()
        .move_to(kemori::editor::Position::new(0, 8));
    app.execute_command(ids::SELECT_ALL_OCCURRENCES);
    assert!(app.editor.active_document().unwrap().has_multiple_cursors());

    let backend = TestBackend::new(40, 14);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| kemori::ui::render(frame, &mut app))
        .unwrap();
    let buffer = terminal.backend().buffer();
    let has_secondary = (0..buffer.area.height).any(|y| {
        (0..buffer.area.width).any(|x| {
            buffer
                .cell((x, y))
                .is_some_and(|cell| cell.bg == theme::multi_cursor())
        })
    });
    assert!(
        has_secondary,
        "a wrapped line must still render secondary carets"
    );
    cleanup(&dir);
}

#[test]
fn toggle_soft_wrap_command_flips_the_flag() {
    let dir = temp_project("wrapcmd");
    let file = dir.join("src/main.rs");
    let mut app = app_with_file(&file);
    assert!(!app.wrap, "soft wrap is off by default");
    app.execute_command(ids::TOGGLE_WRAP);
    assert!(app.wrap);
    app.execute_command(ids::TOGGLE_WRAP);
    assert!(!app.wrap);
    cleanup(&dir);
}

#[test]
fn multi_cursor_carets_are_visible() {
    let dir = temp_project("multicursor");
    let file = dir.join("src/main.rs");
    fs::write(&file, "let foo = foo + foo;\n").unwrap();
    let mut app = app_with_file(&file);
    app.editor
        .active_document_mut()
        .unwrap()
        .move_to(kemori::editor::Position::new(0, 4));
    app.execute_command(ids::SELECT_ALL_OCCURRENCES);
    assert!(app.editor.active_document().unwrap().has_multiple_cursors());

    let backend = TestBackend::new(100, 20);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| kemori::ui::render(frame, &mut app))
        .unwrap();

    let buffer = terminal.backend().buffer();
    let has_secondary = (0..buffer.area.height).any(|y| {
        (0..buffer.area.width).any(|x| {
            buffer
                .cell((x, y))
                .is_some_and(|cell| cell.bg == theme::multi_cursor())
        })
    });
    assert!(
        has_secondary,
        "secondary cursors should render an accent block"
    );
    cleanup(&dir);
}

#[test]
fn bracket_match_is_highlighted() {
    let dir = temp_project("bracket");
    let file = dir.join("src/main.rs");
    fs::write(&file, "fn main() {\n    let x = (1 + 2);\n}\n").unwrap();
    let mut app = app_with_file(&file);
    app.editor
        .active_document_mut()
        .unwrap()
        .move_to(kemori::editor::Position::new(1, 13));

    let backend = TestBackend::new(100, 20);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| kemori::ui::render(frame, &mut app))
        .unwrap();

    let buffer = terminal.backend().buffer();
    let highlighted = (0..buffer.area.height).any(|y| {
        (0..buffer.area.width).any(|x| {
            buffer.cell((x, y)).is_some_and(|cell| {
                cell.fg == theme::bracket_match_color()
                    && cell.modifier.contains(Modifier::UNDERLINED)
            })
        })
    });
    assert!(highlighted, "matching brackets should be highlighted");
    cleanup(&dir);
}

#[test]
fn renders_nix_syntax_highlighting() {
    let dir = std::env::temp_dir().join(format!("kemori-render-nix-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("flake.nix");
    fs::write(
        &file,
        "{ pkgs, ... }: let greeting = \"hi\"; in builtins.trace greeting pkgs\n",
    )
    .unwrap();

    let mut app = app_with_file(&file);
    assert_eq!(
        app.editor.active_document().unwrap().buffer.language,
        kemori::language::LanguageId::Nix
    );
    let screen = draw(&mut app);
    assert!(screen.contains("builtins"), "the buffer should be visible");

    let backend = TestBackend::new(120, 20);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| kemori::ui::render(frame, &mut app))
        .unwrap();
    let buffer = terminal.backend().buffer();
    let has_color = |color: Color| {
        (0..buffer.area.height).any(|y| {
            (0..buffer.area.width).any(|x| buffer.cell((x, y)).is_some_and(|cell| cell.fg == color))
        })
    };
    assert!(
        has_color(
            theme::token_style(kemori::language::TokenKind::Keyword)
                .fg
                .unwrap()
        ),
        "`let`/`in` should render with the keyword colour"
    );
    assert!(
        has_color(
            theme::token_style(kemori::language::TokenKind::String)
                .fg
                .unwrap()
        ),
        "the string should render with the string colour"
    );
    cleanup(&dir);
}

#[test]
fn editor_background_stays_transparent() {
    let dir = temp_project("transparent");
    let file = dir.join("src/main.rs");
    let mut app = app_with_file(&file);
    let backend = TestBackend::new(100, 24);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| kemori::ui::render(frame, &mut app))
        .unwrap();

    let buffer = terminal.backend().buffer();
    let cell = buffer.cell((buffer.area.width - 1, 8)).unwrap();
    assert_eq!(
        cell.bg,
        Color::Reset,
        "editor background must stay transparent"
    );
    cleanup(&dir);
}

#[test]
fn tabs_keep_the_active_tab_visible_when_overflowing() {
    let dir = temp_project("tabs");
    let names = [
        "lib.rs",
        "engine.rs",
        "buffer.rs",
        "widgets.rs",
        "theme.rs",
        "art.rs",
    ];
    for name in names {
        fs::write(dir.join("src").join(name), "fn f() {}\n").unwrap();
    }

    let mut app = App::new(Some(&dir)).unwrap();
    for name in names {
        app.open_path(dir.join("src").join(name));
    }

    let screen = draw_at(&mut app, 56, 16);
    assert!(
        screen.contains("art.rs"),
        "the active tab should stay visible:\n{screen}"
    );
    assert!(
        screen.contains('‹') || screen.contains('›'),
        "overflow should be signalled:\n{screen}"
    );
    cleanup(&dir);
}

#[test]
fn long_file_names_are_truncated_in_the_tree() {
    let dir = temp_project("longnames");
    let long = "a_very_long_file_name_that_should_be_truncated.rs";
    fs::write(dir.join(long), "fn f() {}\n").unwrap();

    let mut app = App::new(Some(&dir)).unwrap();
    let screen = draw_at(&mut app, 100, 20);
    assert!(
        screen.contains('…'),
        "long names should be clipped with an ellipsis:\n{screen}"
    );
    cleanup(&dir);
}

#[test]
fn tree_filter_lists_matching_files() {
    let dir = temp_project("filter");
    fs::write(dir.join("src/engine.rs"), "fn f() {}\n").unwrap();

    let mut app = App::new(Some(&dir)).unwrap();
    app.execute_command(ids::FILTER_TREE);
    assert!(app.tree_filter.is_some());

    let filter = app.tree_filter.as_mut().unwrap();
    filter.push_char('e');
    filter.push_char('n');

    let screen = draw_at(&mut app, 100, 20);
    assert!(
        screen.contains("engine.rs"),
        "the filter should list matching files:\n{screen}"
    );
    cleanup(&dir);
}

#[test]
fn statusline_shows_selection_size() {
    let dir = temp_project("selection-status");
    let file = dir.join("src/main.rs");
    let mut app = app_with_file(&file);
    {
        let doc = app.editor.active_document_mut().unwrap();
        doc.selection = Some(kemori::editor::Selection::new(
            kemori::editor::Position::new(0, 0),
        ));
        doc.cursor = kemori::editor::Position::new(0, 5);
    }

    let screen = draw_at(&mut app, 100, 20);
    assert!(
        screen.contains("sel"),
        "the selection size should be visible:\n{screen}"
    );
    cleanup(&dir);
}

#[test]
fn gutter_and_statusline_show_diagnostics() {
    let dir = temp_project("diagnostics-ui");
    let file = dir.join("src/main.rs");
    let mut app = app_with_file(&file);
    {
        let doc = app.editor.active_document_mut().unwrap();
        doc.set_diagnostics_revision(1);
        doc.apply_diagnostics(
            1,
            vec![Diagnostic::new(
                TextPos::new(0, 10),
                TextPos::new(0, 11),
                Severity::Error,
                "unclosed `{`; expected `}`",
            )],
        );
        doc.move_to(kemori::editor::Position::new(0, 10));
    }
    // Let the diagnostic message show instead of the transient "Opened" status.
    app.clear_status();

    let screen = draw_at(&mut app, 100, 20);
    assert!(
        screen.contains('✖'),
        "the gutter should mark the error:\n{screen}"
    );
    assert!(
        screen.contains("✖ 1"),
        "the top bar should count the error:\n{screen}"
    );
    assert!(
        screen.contains("unclosed"),
        "the statusline should explain the problem under the cursor:\n{screen}"
    );
    cleanup(&dir);
}

#[test]
fn renders_project_search_with_a_replacement_preview() {
    use kemori::search::SearchMatch;

    let dir = temp_project("project-search-ui");
    let file = dir.join("src/main.rs");
    let mut app = app_with_file(&file);
    app.execute_command(ids::PROJECT_SEARCH);
    if let Overlay::ProjectSearch(state) = &mut app.overlay {
        state.query = "Name".to_string();
        state.replacement = "value".to_string();
        state.options.case_sensitive = true;
        state.set_results(vec![SearchMatch {
            path: file.clone(),
            line: 0,
            col: 0,
            text: "Name".to_string(),
            count: 1,
            preview: Some("value".to_string()),
        }]);
    } else {
        panic!("expected the project search overlay");
    }

    let screen = draw_at(&mut app, 120, 30);
    assert!(
        screen.contains("Search in Project"),
        "the overlay title should be visible:\n{screen}"
    );
    assert!(
        screen.contains("Find"),
        "the form should be visible:\n{screen}"
    );
    assert!(
        screen.contains("src/main.rs"),
        "the result should use a project-relative path:\n{screen}"
    );
    assert!(
        screen.contains("Name"),
        "the matching line should be visible:\n{screen}"
    );
    assert!(
        screen.contains("-> value"),
        "the replacement preview should be visible:\n{screen}"
    );
    assert!(
        screen.contains("Alt+Enter replace"),
        "the footer should explain the replace key:\n{screen}"
    );
    cleanup(&dir);
}

#[test]
fn project_search_keeps_its_form_on_a_small_terminal() {
    let dir = temp_project("project-search-small");
    let file = dir.join("src/main.rs");
    let mut app = app_with_file(&file);
    app.execute_command(ids::PROJECT_SEARCH);

    let screen = draw_at(&mut app, 60, 14);
    assert!(screen.contains("Search in Project"));
    assert!(screen.contains("Find"));
    cleanup(&dir);
}

#[test]
fn renders_the_bottom_panel_with_problems() {
    use kemori::app::panel::PanelTab;

    let dir = temp_project("panel-problems-ui");
    let file = dir.join("src/main.rs");
    let mut app = app_with_file(&file);
    {
        let doc = app.editor.active_document_mut().unwrap();
        doc.set_diagnostics_revision(1);
        doc.apply_diagnostics(
            1,
            vec![Diagnostic::new(
                TextPos::new(1, 4),
                TextPos::new(1, 9),
                Severity::Warning,
                "unused value",
            )],
        );
    }

    let before = draw_at(&mut app, 100, 24);
    assert!(
        !before.contains("Problems (1)"),
        "the panel is hidden until asked for:\n{before}"
    );

    app.execute_command(ids::PANEL_PROBLEMS);
    assert_eq!(app.panel.tab, PanelTab::Problems);
    let screen = draw_at(&mut app, 100, 24);
    assert!(
        screen.contains("Problems (1)"),
        "the tab strip should count the problems:\n{screen}"
    );
    assert!(
        screen.contains("main.rs"),
        "the file group header should be visible:\n{screen}"
    );
    assert!(
        screen.contains("unused value"),
        "the diagnostic should be listed:\n{screen}"
    );
    assert!(
        screen.contains("Esc editor"),
        "the panel should explain its keys:\n{screen}"
    );
    cleanup(&dir);
}

#[test]
fn renders_the_terminal_tab_and_its_empty_state() {
    use kemori::app::panel::PanelTab;

    let dir = temp_project("panel-terminal-ui");
    let file = dir.join("src/main.rs");
    let mut app = app_with_file(&file);

    app.panel.open = true;
    app.panel.tab = PanelTab::Terminal;
    let empty = draw(&mut app);
    assert!(
        empty.contains("No terminal is open"),
        "empty terminal state missing:\n{empty}"
    );
    assert!(
        empty.contains("Ctrl+Shift+T"),
        "the terminal hint should name the shortcut:\n{empty}"
    );

    #[cfg(unix)]
    {
        app.terminals
            .spawn_command(&dir, "/bin/sh", &[], "test shell", 80, 6)
            .unwrap();
        let screen = draw(&mut app);
        assert!(screen.contains("Terminal"), "tab missing:\n{screen}");
        assert!(
            screen.contains("running"),
            "session state missing:\n{screen}"
        );
        app.terminals.kill_all();
    }

    cleanup(&dir);
}

#[test]
fn renders_task_output_in_the_bottom_panel() {
    use kemori::app::panel::{PanelTab, TaskRunState};

    let dir = temp_project("panel-output-ui");
    let file = dir.join("src/main.rs");
    let mut app = app_with_file(&file);
    app.panel.output = Some(TaskRunState::from_output(
        &dir,
        "Test",
        "cargo test",
        "success",
        true,
        "running 3 tests\nKEMORI_TASK_RAN",
    ));
    app.execute_command(ids::PANEL_OUTPUT);
    assert_eq!(app.panel.tab, PanelTab::Output);

    let screen = draw_at(&mut app, 100, 24);
    assert!(
        screen.contains("KEMORI_TASK_RAN"),
        "the task output should be visible:\n{screen}"
    );
    assert!(
        screen.contains("success"),
        "the exit verdict should be visible:\n{screen}"
    );
    cleanup(&dir);
}

#[test]
fn the_panel_keeps_the_editor_visible_on_a_short_terminal() {
    let dir = temp_project("panel-short");
    let file = dir.join("src/main.rs");
    let mut app = app_with_file(&file);
    app.execute_command(ids::PANEL_PROBLEMS);
    app.panel.height = 30;

    let screen = draw_at(&mut app, 70, 12);
    assert!(
        screen.contains("fn main"),
        "the editor must keep a row:\n{screen}"
    );
    assert!(
        screen.contains("Problems"),
        "the panel should still show its tabs:\n{screen}"
    );
    cleanup(&dir);
}

#[test]
fn diagnostics_underline_the_affected_characters() {
    let dir = temp_project("diagnostics-underline");
    let file = dir.join("src/main.rs");
    let mut app = app_with_file(&file);
    {
        let doc = app.editor.active_document_mut().unwrap();
        doc.set_diagnostics_revision(1);
        doc.apply_diagnostics(
            1,
            vec![Diagnostic::new(
                TextPos::new(0, 0),
                TextPos::new(0, 2),
                Severity::Error,
                "bad",
            )],
        );
    }

    let backend = TestBackend::new(80, 12);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| kemori::ui::render(frame, &mut app))
        .unwrap();

    // Collect every underlined grapheme; the diagnostic covers `fn`.
    let buffer = terminal.backend().buffer();
    let mut underlined = Vec::new();
    for y in 0..buffer.area.height {
        for x in 0..buffer.area.width {
            if let Some(cell) = buffer.cell((x, y))
                && cell.modifier.contains(Modifier::UNDERLINED)
            {
                underlined.push(cell.symbol().to_string());
            }
        }
    }
    assert_eq!(
        underlined,
        vec!["f".to_string(), "n".to_string()],
        "diagnostic text should be underlined"
    );
    cleanup(&dir);
}

#[test]
fn completion_popup_is_drawn() {
    let dir = temp_project("completion-ui");
    let file = dir.join("src/main.rs");
    let mut app = app_with_file(&file);
    app.execute_command(ids::COMPLETE);

    let screen = draw_at(&mut app, 100, 24);
    assert!(
        screen.contains("completions"),
        "the completion popup should be visible:\n{screen}"
    );
    cleanup(&dir);
}

#[test]
fn hover_popup_is_drawn() {
    let dir = temp_project("hover-ui");
    let file = dir.join("src/main.rs");
    let mut app = app_with_file(&file);
    app.editor
        .active_document_mut()
        .unwrap()
        .move_to(kemori::editor::Position::new(0, 3));
    app.execute_command(ids::HOVER);

    let screen = draw_at(&mut app, 100, 24);
    assert!(
        screen.contains("fn main"),
        "the hover popup should be visible:\n{screen}"
    );
    cleanup(&dir);
}

#[test]
fn editor_keeps_context_below_the_cursor() {
    let dir = temp_project("scrolloff");
    let file = dir.join("src/main.rs");
    let source: String = (0..40).map(|line| format!("line {line}\n")).collect();
    fs::write(&file, source).unwrap();

    let mut app = app_with_file(&file);
    app.editor
        .active_document_mut()
        .unwrap()
        .move_to(kemori::editor::Position::new(30, 0));

    let screen = draw_at(&mut app, 100, 20);
    assert!(
        screen.contains("line 31"),
        "a scroll margin should keep context below the cursor:\n{screen}"
    );
    cleanup(&dir);
}

#[test]
fn statusline_shows_the_line_ending() {
    let dir = temp_project("line-ending");
    let file = dir.join("src/main.rs");
    fs::write(&file, "fn main() {\r\n}\r\n").unwrap();

    let mut app = app_with_file(&file);
    let screen = draw_at(&mut app, 100, 20);
    assert!(
        screen.contains("CRLF"),
        "the line ending should appear in the statusline:\n{screen}"
    );
    cleanup(&dir);
}

#[test]
fn welcome_mascot_blinks_on_later_frames() {
    let dir = temp_project("blink");
    // No file open, so the welcome scene is shown.
    let mut app = App::new(Some(&dir)).unwrap();

    app.anim_phase = 0;
    let calm = draw_at(&mut app, 90, 24);
    assert!(
        calm.contains("･ω･"),
        "the familiar should be awake and content by default:\n{calm}"
    );

    app.anim_phase = 7;
    let blink = draw_at(&mut app, 90, 24);
    assert!(
        blink.contains("-ω-"),
        "the familiar should blink on the blink frame:\n{blink}"
    );
    cleanup(&dir);
}

#[test]
fn help_overlay_lists_shortcuts() {
    let dir = temp_project("help");
    let file = dir.join("src/main.rs");
    let mut app = app_with_file(&file);
    app.execute_command(ids::HELP);

    let screen = draw_at(&mut app, 100, 30);
    assert!(
        screen.contains("Keyboard shortcuts"),
        "the help cheatsheet should be visible:\n{screen}"
    );
    assert!(
        screen.contains("Ctrl+S"),
        "the help cheatsheet should list real shortcuts:\n{screen}"
    );
    cleanup(&dir);
}

#[test]
fn command_palette_shows_a_no_matches_state() {
    let dir = temp_project("palette-empty");
    let file = dir.join("src/main.rs");
    let mut app = app_with_file(&file);
    app.execute_command(ids::PALETTE);
    if let Overlay::Picker(picker) = &mut app.overlay {
        for c in "zzzzzz".chars() {
            picker.push_char(c);
        }
    }

    let screen = draw_at(&mut app, 100, 30);
    assert!(
        screen.contains("no matches"),
        "an empty filter should explain itself:\n{screen}"
    );
    cleanup(&dir);
}

/// Render and collect each cell's `(foreground, background)` so a theme change
/// can be observed without a terminal.
fn render_colors(app: &mut App) -> Vec<(Color, Color)> {
    let backend = TestBackend::new(100, 24);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| kemori::ui::render(frame, app))
        .unwrap();
    let buffer = terminal.backend().buffer();
    let mut colors = Vec::new();
    for y in 0..buffer.area.height {
        for x in 0..buffer.area.width {
            if let Some(cell) = buffer.cell((x, y)) {
                colors.push((cell.fg, cell.bg));
            }
        }
    }
    colors
}

#[test]
fn switching_themes_changes_rendered_colours() {
    use kemori::settings::ThemeId;
    let dir = temp_project("theme-switch");
    let file = dir.join("src/main.rs");
    let mut app = app_with_file(&file);

    theme::set_theme(ThemeId::Mellow);
    let mellow = render_colors(&mut app);
    theme::set_theme(ThemeId::Midnight);
    let midnight = render_colors(&mut app);
    theme::set_theme(ThemeId::Daylight);
    let daylight = render_colors(&mut app);
    theme::set_theme(ThemeId::Mellow);

    assert_ne!(
        mellow, midnight,
        "a theme swap must change the rendered colours"
    );
    assert_ne!(midnight, daylight);
    assert_ne!(mellow, daylight);
    cleanup(&dir);
}

#[test]
fn every_bundled_theme_renders_without_panicking() {
    use kemori::settings::ThemeId;
    let dir = temp_project("theme-render");
    let file = dir.join("src/main.rs");
    let mut app = app_with_file(&file);
    for id in ThemeId::ALL {
        theme::set_theme(id);
        let _ = draw(&mut app);
    }
    theme::set_theme(ThemeId::Mellow);
    cleanup(&dir);
}

#[test]
fn renders_the_settings_screen() {
    let dir = temp_project("settings");
    let file = dir.join("src/main.rs");
    let mut app = app_with_file(&file);

    app.execute_command(ids::SETTINGS);
    let screen = draw(&mut app);
    assert!(screen.contains("Settings"), "title missing:\n{screen}");
    assert!(screen.contains("Appearance"), "group missing:\n{screen}");
    assert!(screen.contains("Theme"), "theme row missing:\n{screen}");
    assert!(
        screen.contains("Mellow"),
        "default theme missing:\n{screen}"
    );
    assert!(screen.contains("Line numbers"));
    assert!(screen.contains("Animations"));
    assert!(screen.contains("Soft wrap"));
    assert!(screen.contains("Indent width"));
    assert!(screen.contains("Inline diagnostics"));
    assert!(screen.contains("Automatic completion"));
    assert!(screen.contains("Autosave"));
    assert!(screen.contains("Reset to defaults"));
    assert!(screen.contains("Back"));

    cleanup(&dir);
}

#[test]
fn the_settings_screen_renders_under_every_theme() {
    use kemori::settings::ThemeId;
    let dir = temp_project("settings-themes");
    let file = dir.join("src/main.rs");
    let mut app = app_with_file(&file);
    app.execute_command(ids::SETTINGS);

    for id in ThemeId::ALL {
        theme::set_theme(id);
        let screen = draw(&mut app);
        assert!(
            screen.contains("Mellow"),
            "{} must show the current theme",
            id.name()
        );
    }
    theme::set_theme(ThemeId::Mellow);
    cleanup(&dir);
}

#[test]
fn renders_the_docked_debug_stack_and_variables() {
    use kemori::app::debug::DebugStatus;
    use kemori::app::panel::PanelTab;
    use kemori::debug::StackFrame;

    let dir = temp_project("debug-dock-render");
    let file = dir.join("src/main.rs");
    let mut app = app_with_file(&file);
    app.debug.status = DebugStatus::Stopped;
    app.debug.frames = vec![StackFrame {
        id: 1,
        name: "main".to_string(),
        path: Some(file),
        line: 2,
        column: 5,
    }];
    app.debug.variable_tree.add_scope("Locals", 1);
    app.panel.open = true;
    app.panel.tab = PanelTab::Debug;
    app.panel.height = 14;
    app.panel.debug_frame_selected = 0;

    let screen = draw(&mut app);
    assert!(screen.contains("Debug"), "debug tab missing:\n{screen}");
    assert!(screen.contains("main"), "stack frame missing:\n{screen}");
    assert!(
        screen.contains("Locals"),
        "variable scope missing:\n{screen}"
    );

    cleanup(&dir);
}

#[test]
fn renders_a_commit_details_overlay() {
    let dir = temp_project("commit-view");
    let file = dir.join("src/main.rs");
    let mut app = app_with_file(&file);

    app.overlay = Overlay::Commit(kemori::app::overlay::CommitView::new(
        "Commit abc12345".to_string(),
        "commit abc12345\nAuthor: Kemori Test\n\n    initial history entry\n\n src/main.rs | 2 ++\n",
    ));

    let screen = draw(&mut app);
    assert!(
        screen.contains("Commit abc12345"),
        "commit title missing:\n{screen}"
    );
    assert!(
        screen.contains("initial history entry"),
        "commit subject missing:\n{screen}"
    );
    assert!(
        screen.contains("src/main.rs"),
        "commit stat missing:\n{screen}"
    );

    cleanup(&dir);
}

#[test]
fn renders_a_blame_overlay() {
    let dir = temp_project("blame-view");
    let file = dir.join("src/main.rs");
    let mut app = app_with_file(&file);

    app.overlay = Overlay::Blame(kemori::app::overlay::BlameView::new(
        "Blame · src/main.rs".to_string(),
        vec![
            "      1  abc12345  Kemori Test  2026-11-30  │ fn main() {".to_string(),
            "      2  abc12345  Kemori Test  2026-11-30  │     println!(\"hi\");".to_string(),
        ],
    ));

    let screen = draw(&mut app);
    assert!(
        screen.contains("Blame · src/main.rs"),
        "title missing:\n{screen}"
    );
    assert!(screen.contains("Kemori Test"), "author missing:\n{screen}");
    assert!(screen.contains("fn main"), "line text missing:\n{screen}");

    cleanup(&dir);
}

#[test]
fn pages_keep_the_top_bar_and_statusline_visible() {
    let dir = temp_project("pages-frame");
    let file = dir.join("src/main.rs");
    let mut app = app_with_file(&file);
    app.execute_command(ids::HELP);

    let screen = draw_at(&mut app, 80, 24);
    let lines: Vec<&str> = screen.lines().collect();
    assert!(
        lines.first().is_some_and(|line| line.contains("kemori")),
        "the top bar should stay visible:\n{screen}"
    );
    assert!(
        lines.last().is_some_and(|line| line.contains("Ln 1")),
        "the statusline should stay visible:\n{screen}"
    );
    assert!(
        screen.contains("Keyboard shortcuts"),
        "the page should be visible:\n{screen}"
    );
    assert!(
        !screen.contains("✦ files"),
        "the page should cover the navigator cleanly:\n{screen}"
    );
    cleanup(&dir);
}

#[test]
fn diff_pages_cover_the_panel_without_leaving_borders() {
    let dir = temp_project("diff-page");
    let file = dir.join("src/main.rs");
    let mut app = app_with_file(&file);
    app.execute_command(ids::PANEL_PROBLEMS);
    app.overlay = Overlay::Diff(DiffState::from_unified(
        "working tree · src/main.rs",
        "--- a/src/main.rs\n+++ b/src/main.rs\n@@ -1 +1,2 @@\n fn main() {}\n+// added\n",
    ));

    let screen = draw_at(&mut app, 120, 36);
    assert!(
        screen.contains("working tree"),
        "the diff page should be visible:\n{screen}"
    );
    assert!(
        !screen.contains("Esc editor"),
        "the diff page should cover the panel keys:\n{screen}"
    );
    assert!(
        screen
            .lines()
            .last()
            .is_some_and(|line| line.contains("Ln 1")),
        "the statusline should stay visible:\n{screen}"
    );
    cleanup(&dir);
}

#[test]
fn toasts_sit_above_the_panel_border() {
    let dir = temp_project("toast-lane");
    let file = dir.join("src/main.rs");
    let mut app = app_with_file(&file);
    app.execute_command(ids::PANEL_PROBLEMS);
    app.push_toast(ToastKind::Success, "Formatted main.rs");

    let screen = draw_at(&mut app, 120, 36);
    let toast_line = screen
        .lines()
        .find(|line| line.contains("Formatted main.rs"))
        .unwrap_or_else(|| panic!("toast missing:\n{screen}"));
    assert!(
        !toast_line.contains("Esc editor"),
        "the toast must not land on the panel keys:\n{screen}"
    );
    assert!(
        screen.contains("Esc editor"),
        "the panel keys should still be visible:\n{screen}"
    );
    cleanup(&dir);
}

#[test]
fn palette_drops_shortcuts_instead_of_colliding_on_a_narrow_terminal() {
    let dir = temp_project("palette-narrow");
    let file = dir.join("src/main.rs");
    let mut app = app_with_file(&file);
    app.execute_command(ids::PALETTE);

    let screen = draw_at(&mut app, 60, 20);
    assert!(
        screen.contains("Command Palette"),
        "the palette should be visible:\n{screen}"
    );
    assert!(
        !screen.contains("Ctrl+S"),
        "shortcuts should be dropped before they collide:\n{screen}"
    );
    cleanup(&dir);
}

#[test]
fn settings_filter_narrows_the_list() {
    let dir = temp_project("settings-filter");
    let file = dir.join("src/main.rs");
    let mut app = app_with_file(&file);
    app.execute_command(ids::SETTINGS);
    if let Overlay::Settings(state) = &mut app.overlay {
        state.query = "wrap".to_string();
    }

    let screen = draw_at(&mut app, 100, 30);
    assert!(
        screen.contains("Soft wrap"),
        "the matching setting should be visible:\n{screen}"
    );
    assert!(
        !screen.contains("Line numbers"),
        "unmatched settings should be filtered out:\n{screen}"
    );
    cleanup(&dir);
}

#[test]
fn help_filter_narrows_the_cheatsheet() {
    let dir = temp_project("help-filter");
    let file = dir.join("src/main.rs");
    let mut app = app_with_file(&file);
    app.execute_command(ids::HELP);
    if let Overlay::Help(help) = &mut app.overlay {
        help.query = "save".to_string();
    }

    let screen = draw_at(&mut app, 100, 30);
    assert!(
        screen.contains("Save All"),
        "the matching shortcut should be visible:\n{screen}"
    );
    assert!(
        !screen.contains("Undo"),
        "unmatched shortcuts should be filtered out:\n{screen}"
    );
    cleanup(&dir);
}

#[test]
fn the_debug_panel_lists_breakpoints_without_a_session() {
    let dir = temp_project("debug-breakpoints");
    let file = dir.join("src/main.rs");
    let mut app = app_with_file(&file);
    app.execute_command(ids::TOGGLE_BREAKPOINT);
    app.execute_command(ids::PANEL_DEBUG);

    let screen = draw_at(&mut app, 100, 30);
    assert!(
        screen.contains("Breakpoints"),
        "the breakpoint section should be visible:\n{screen}"
    );
    assert!(
        screen.contains("main.rs:1"),
        "the breakpoint location should be visible:\n{screen}"
    );
    cleanup(&dir);
}
