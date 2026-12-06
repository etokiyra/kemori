# Kemori's interface design

The authoritative description of how Kemori's interface is composed: the frame,
the surface types, the responsive rules, and the interaction model. Product
direction lives in [PRODUCT.md](PRODUCT.md); the rationale for individual
decisions is in [DECISIONS.md](DECISIONS.md#ui).

The design goal is simple: **code first, chrome last.** Kemori is a terminal IDE,
not a terminal-shaped copy of a graphical editor. Every permanent row or column
must earn its space, and every surface must explain how to leave it.

---

## The frame

```
┌ top bar ────────────────────────────────────────────────────────────────┐
│ ✦ kemori · project · ⎇ branch · ✖ 2 ⚠ 5              ⟳ rust-analyzer  │
├ document bar ───────────────────────────────────────────────────────────┤
│ src › main.rs › fn main                                                 │
├ body ───────────────────────────────────────────────────────────────────┤
│ navigator        │ editor                                               │
│ files            │                                                      │
│ outline          │                                                      │
├ find bar (optional) ────────────────────────────────────────────────────┤
├ bottom panel (optional) ────────────────────────────────────────────────┤
└ statusline ─────────────────────────────────────────────────────────────┘
```

- **Top bar** carries identity and project state: brand, project, branch,
  diagnostic totals and background work. It never repeats the active file path.
- **Document bar** is adaptive. With one document it is a breadcrumb
  (`src › main.rs › fn main`); with several it is the tab strip. The active path
  therefore appears exactly once.
- **Body** is the navigator plus the editor. The navigator contains the project
  tree and, below it, the document outline. Stacking them vertically keeps the
  editor wide; the outline is a section, not a second permanent column.
- **Find bar** is a single strip above the panel, so it never covers code.
- **Bottom panel** is optional and capped at one third of the terminal. It opens
  on demand and closes with `Esc`, `Ctrl+J` or its close button.
- **Statusline** is document context: language, selection, diagnostics under the
  cursor, position, line ending, indent and scroll percentage.

The navigator, panel height and panel tab are persisted in the project session.
The navigator is resizable from 20 to 40 columns; the panel from 3 rows to a
third of the terminal.

---

## Surfaces

Kemori has four surface types. They are not interchangeable.

### Pages
A page fills the body area, keeps the top bar and statusline visible, and owns
the keyboard until it closes. Pages are for deliberate work:

- Help
- Settings
- Diff
- Project search
- Commit details
- Blame
- Replace preview
- Debug variables

A page has a title, a body and a footer. It may have a filter row and a
scrollbar. It never overlaps the top bar or statusline, and it never leaves a
sliver of the editor around its edges.

### Popovers
A popover is a compact card over the editor. It is anchored or centered in the
editor area, not the navigator, so the project tree stays readable.

- Command palette
- Quick open
- Text prompt
- Directory picker
- New-project flow
- Launch configuration
- Hover, completion and signature help

A popover has a title, a body and, when there is room, a footer. It is cleared
before drawing and clamped inside the editor area.

### Toasts
A toast is a one-line notification stacked upward from the panel or statusline.
It never lands on the panel's keys or the status text. At most three are shown;
they expire after five seconds.

### Inline
The editor gutter, inline diagnostics, completion popovers and the statusline are
inline surfaces. They follow the cursor and never steal focus.

---

## Responsive rules

| Terminal width | Navigator | Outline | Document bar | Statusline |
| --- | --- | --- | --- | --- |
| ≥ 120 | 28 (20–40) | section, up to 8 rows | tabs + breadcrumb | full |
| 100–119 | 28 | section | tabs + breadcrumb | line ending + indent |
| 80–99 | 26 | section | tabs + breadcrumb | line ending |
| 60–79 | 20 | compact section | tabs or breadcrumb | position + percent |
| < 60 | 20 or hidden | hidden | compact | position + percent |

- The navigator never takes more than a third of the width and always leaves at
  least 24 columns for the editor.
- The outline is only shown when there is a document and the body is at least 12
  rows. Its height follows the symbol count (three rows for one symbol, up to the
  configured height).
- The panel is never taller than a third of the terminal and yields entirely
  when the editor would lose its minimum.
- Footer hints drop from the right before they clip. The escape hint is always
  kept.
- Palette shortcuts are dropped entirely on narrow terminals rather than
  colliding with descriptions.

---

## Visual language

### Type roles
- **bright bold** — the active title, selected row, current symbol.
- **text** — primary content.
- **muted** — secondary metadata, section headers, values.
- **dim** — separators, hints, disabled rows.
- **accent** — focus, interactive affordances, one per region.
- **success / warn / error / info** — semantic state only.

### Spacing
- One cell of inner padding on panel and page headers.
- Two cells of indent for tree depth.
- One blank row between help sections; no blank rows in dense lists.
- Labels and values are aligned in columns, never concatenated.

### Glyphs
- `✦` — Kemori's mark; the welcome wordmark and brand only.
- `▸` / `▾` — expand / collapse.
- `❯` — selection pointer.
- `●` — unsaved document or breakpoint, depending on surface.
- `◆` — conditional breakpoint.
- `✖` / `⚠` / `ℹ` — error / warning / info.
- `⎇` — git branch.
- `☾` — project context on the welcome screen.
- `✕` — close.
- `│` / `─` — rules.
- `┃` — scrollbar thumb.

A glyph has one meaning. Titles do not use decorative stars; the brand mark is
special because it is rare.

---

## Interaction

### Keyboard
- `Ctrl+S` always saves. `Ctrl+P` quick-open, `Ctrl+Shift+P` commands, `F1` help.
- `Ctrl+B` focuses or hides the navigator, `Ctrl+E` cycles tree/editor,
  `Ctrl+J` focuses or hides the panel.
- `Alt+←` / `Alt+→` navigate jump history.
- Pages close with `Esc`; a filter clears first, then closes.
- Settings: type to filter, `↑↓` move, `Enter` change, `←→` adjust, `Esc` close.
- Help: type to filter, `↑↓` scroll, `Esc` clear/close.

### Mouse
- The wheel scrolls the viewport without moving the cursor; the next key snaps
  the view back to the cursor.
- Click a tab to switch documents.
- Click a tree row to select and activate it.
- Click a panel tab to switch; click `✕` to close the panel.
- Click the gutter to toggle a breakpoint.
- Click the statusline position to go to a line.
- Drag the navigator's right border or the panel's top border to resize.
- Click in the editor to place the cursor; drag to select.

---

## Component notes

### Navigator
The header is a quiet `files` label and a rule. File rows use a neutral bullet,
the file name, and a right-aligned git status letter. Directories use `▸`/`▾`
and the accent. The outline section has its own header and divider; the current
symbol is marked with `▸` and a selection row.

### Panel
The tab strip uses a pill for the active tab and counts only when meaningful.
The footer shows the three most relevant keys; the close button appears only
when it does not collide with the tabs. Problems group by file and align
severity, line and column.

### Palette and quick open
The query row has a selection pointer and a result counter. Results reserve a
fixed shortcut column with a guaranteed gap. Descriptions truncate with an
ellipsis before the shortcut column, never into it.

### Diff
A diff is a page with a clean file title, coloured rows and hunk navigation. Raw
`---`/`+++`/`index` plumbing is not shown. The footer reports the current hunk.

### Project search
The form is four labelled fields with option chips; results group by file with
match counts and line previews. The page has a scrollbar and a persistent footer.

### Welcome
The wordmark, tagline, optional scene and keyboard-navigable menu are centered in
the editor area. Menu metadata is consistent: a shortcut or a short count, never
a mix of prose, language lists and keys. The context line uses `~` and truncates
long paths. The scene is dropped before the menu on short terminals.

---

## Invariants

These are enforced by tests in `tests/render.rs` and the app test modules:

- A page never overwrites the top bar or statusline.
- A diff page covers the panel without leaving its border behind.
- A toast never lands on the panel keys.
- A narrow palette drops shortcuts instead of colliding.
- Settings and Help filters narrow their lists.
- Clicking a tab, panel tab, gutter, panel close button or status position
  performs the matching action.
- The wheel scrolls the viewport without moving the cursor.
- The navigator, outline and panel stay within their bounds on short terminals.

---

## Deferred

- A three-way merge editor (the conflict picker is the current path).
- Per-root task and debug plans in multi-root workspaces.
- Persistent terminal sessions across restarts.
- User-authored themes and a theme editor.
- Full mouse support for every overlay row and scrollbar drag.
