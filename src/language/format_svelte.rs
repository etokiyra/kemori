/// Format a Svelte component with Prettier and `prettier-plugin-svelte`.
///
/// A Kemori-installed plugin is passed explicitly because Prettier only
/// auto-loads plugins from the project's own `node_modules`.
pub fn svelte(path: &Path, text: &str) -> FormatOutcome {
    let filepath = path.to_string_lossy().into_owned();
    let plugin = crate::language::tools::prettier_svelte_plugin()
        .map(|path| path.to_string_lossy().into_owned())
        .unwrap_or_else(|| "prettier-plugin-svelte".to_string());
    let args = [
        "--plugin",
        plugin.as_str(),
        "--stdin-filepath",
        filepath.as_str(),
    ];
    run(
        "prettier",
        &args,
        text,
        "prettier",
        "install Prettier from Language Setup… (it includes the Svelte plugin)",
    )
}
