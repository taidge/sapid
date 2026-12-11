<p align="center">
  <img src="examples/web/assets/sapid-logo.svg" width="112" alt="Sapid stingray logo">
</p>

<h1 align="center">Sapid</h1>

<p align="center"><strong>Composable Rust widgets for interfaces built with Glory.</strong></p>

<p align="center">
  <a href="https://sapid.taidge.org/">Showcase</a> ·
  <a href="docs/widgets-roadmap.md">Widget catalog</a> ·
  <a href="docs/widget-guide.md">Builder guide</a> ·
  <a href="docs/dsl.md">XML syntax</a> ·
  <a href="https://github.com/glory-rs/glory">Glory</a>
</p>

---

Sapid adds ready-to-use controls, layouts, navigation, themes and specialized
widgets to [Glory](https://glory.taidge.org/). Compose them with Rust builders or
Glory's optional `view!` syntax, while your application chooses its rendering host.

[`markdown_editor()`](docs/markdown-editor.md) provides source-preserving Markdown
editing, a compact toolbar and live previews with the optional `markdown` feature.
Try the focused [Markdown example](examples/markdown/README.md).

- **One widget model.** Sapid and Glory use the same `Widget` contract and
  `Cage` / `Bond` / `Vary` reactive state.
- **Explicit state ownership.** Controlled inputs propose changes through typed
  callbacks; local defaults are available when the widget owns its state.
- **Themes you control.** Blue and Green presets support light and dark modes.
  Complete custom palettes, size variants and style overrides stay explicit.
- **Documented capabilities.** Each catalog item records implementation scope,
  tests and host boundaries instead of promising uniform platform support.

> **This branch targets Glory 0.11.0 and compatible 0.11 patches.**
> Rust **1.99+** is required. For source development, keep `sapid`, `glory`,
> `apace`, `takia` and `wingy` as sibling repositories. See [development versions](docs/development-versions.md).

## Start building

To use this branch with Glory 0.11, add:

```toml
[dependencies]
sapid = { git = "https://github.com/taidge/sapid", branch = "main" }
glory = { version = "0.11.0", default-features = false }
```

The published Sapid 0.10.1 uses Glory 0.10. To test edits to a
sibling Glory checkout, set `glory = { path = "../glory/crates/glory" }` under
`[patch.crates-io]` in the consuming workspace.

Select Glory host features such as `web`, `ssr`, `hydrate` or `apace-shell` in
that application. Sapid leaves rendering hosts, transport, authorization and
external services under application control.

### A form in ordinary Rust

```rust
use glory::prelude::*;
use sapid::{button, checkbox, text_field};

fn preferences() -> impl Widget {
    widget(|scope| {
        let name = scope.cage(String::new());
        let updates = scope.cage(false);

        col().fill((
            text_field()
                .name("Display name")
                .value(name)
                .on_value_change(move |next| name.revise(|value| *value = next)),
            checkbox()
                .label("Email updates")
                .checked(updates)
                .on_checked_change(move |next| updates.revise(|value| *value = next)),
            button().label("Save").on_press(move || {
                println!("Saving preferences for {}", name.get());
            }),
        )).build(scope)
    })
}

fn main() -> Result {
    let app = App::memory();
    app.mount(preferences())?;
    Ok(())
}
```

`App::memory()` uses Glory's reference interpreter. To display the widget, mount
it in your application's browser or native host. Browser hosts install
[structural CSS](styles/sapid.css) and the selected theme stylesheet explicitly.
Hosts that accept CSS as a string can use `sapid::STRUCTURAL_CSS` directly.

A supplied `.value(...)` or `.checked(...)` is controlled: the callback proposes
an update and the source decides the displayed value. Omit it to use local state,
initialized with `.default_value(...)` or `.default_checked(...)`. Details live
in the [state and event guide](docs/widget-guide.md#state-and-events).

### Or use the same widgets in XML

Enable Glory's `dsl` feature:

```rust
fn save_button() -> impl glory::Widget {
    glory::view! { <sapid::Button label="Save"/> }
}
```

Imported types (`<Button/>`), concrete factories (`<{sapid::button()}/>`), raw
HTML and ordinary `impl Widget` factories compose without a second widget API.
The [DSL guide](docs/dsl.md) covers children, controlled inputs, keyed lists and
shared browser/SSR/native examples.

### Prelude imports

Use `box_()` to construct the Sapid layout widget, or import `sapid::Box`
explicitly when naming its type. A glob import of `sapid::prelude` leaves
`Box` available for the standard-library type. Import `BLUE`, `GREEN`
and widget budget constants explicitly from `sapid` where needed.

## Find your widgets

The inventory covers **219 upstream entries across 129 work items**. Completion
records a finite implementation; it does not imply full Mantine/shadcn API parity
or support on every host.

| Build with | Examples | Guides |
|---|---|---|
| Controls and forms | Buttons, text fields, choices, validation and form state | [Basic controls](docs/basic-controls.md) · [Forms](docs/form-widgets.md) |
| Layout and content | Stack, Grid, Card, typography, tables and trees | [Layout](docs/layout-widgets.md) · [DataTable](docs/data-table.md) · [Tree](docs/tree.md) |
| Navigation and layers | Tabs, menus, dialogs, drawers, sidebars and app shells | [Tabs](docs/tabs.md) · [Layers](docs/widget-guide.md#dialog-drawer-and-popover) · [AppShell](docs/sidebar-app-shell.md) |
| Dates and schedules | Date/time inputs, calendars and resource scheduling | [Dates](docs/date-picker.md) · [Schedules](docs/schedule.md) |
| Data and media | JSON/code views, files and a finite rich document editor | [Files](docs/files.md) · [Editor](docs/rich-editor.md) |

Browse the [showcase](https://sapid.taidge.org/) for widget guides, live Rust
examples, Props and Styles API references, source panels, search, theme controls
and Mantine-style component scenarios.
The [catalog](docs/widgets-roadmap.md), [capability ledger](docs/widget-capabilities.md)
and [API comparison](docs/mantine-api-comparison.md) provide the implementation
and compatibility details.

## Enable only what you need

Default features are empty. Specialized families are opt-in:

| Cargo feature | Scope |
|---|---|
| `json` | Bounded JSON input/viewing and explicit parsing |
| `code` | Code blocks and highlighting |
| `dates` | Civil date/time controls and calendars |
| `schedule` | Schedule views, timelines, recurrence and resource schedules (enables `dates`) |
| `files` | File controls with explicit permissions and budgets |
| `editor` | Finite rich documents and Web editing; native editing is rejected |
| `markdown` | Source-preserving Markdown editor backed by `glory/markdown` |

### Migrating feature flags

Enable `markdown` for `MarkdownEditor`; `editor` now enables
`RichTextEditor` alone. Enable `schedule` for schedules, calendars built
from schedule data, and recurrence. `schedule` includes `dates`, which
continues to provide standalone date and time pickers.

The [date-time picker migration table](docs/date-time-picker.md#migrating-from-the-previous-names)
maps the old popup and inline builder names to the current API.

## Make it yours

Use `Theme::from_default(&BLUE)?` or `Theme::new(&GREEN, ColorScheme::Dark)?`
with a widget's `.theme(...)` builder. A `ThemeDefinition` owns a complete base
palette and independent light/dark overrides; unsupported modes return an error.
Theme names are 1–64 ASCII lowercase letters, digits or hyphens, starting with a
letter.

Applications install `theme.stylesheet()?` beside `styles/sapid.css` in the outer
host. Widgets do not inject stylesheets or load fonts. `.size(...)`, `.class(...)`,
`.style(...)` and `.unstyled(...)` offer per-widget configuration.

The showcase's **Theme Studio** edits complete palettes, previews saved themes
across guides and exports Rust definitions. See the [theme guide](docs/theme-definitions.md)
for palette rules and evidence, or the [builder guide](docs/widget-guide.md#theme-definitions)
for a custom-theme example.

## Pick a host with confidence

Sapid uses Glory's standard Web, SSR/hydration, streaming and native Widget hosts.
Support is tracked per widget and operation:

- **Browser:** DOM interaction, hydration and Chromium accessibility-tree checks
  have dedicated acceptance suites.
- **SSR and streams:** widgets share Glory's HTML mapping and final-state adoption
  contract; interactive behavior begins in the corresponding browser host.
- **Native:** engine, raster and AccessKit checks cover documented subsets.
  Unsupported facets return typed errors; the [capability ledger](docs/widget-capabilities.md)
  records tested, rejected and pending behavior.

These checks do not establish OS IME, real-device or screen-reader speech
acceptance. The [verification record](docs/widgets-verification.md) separates
those boundaries from catalog completion and historical machine-local evidence.

## Develop and verify

From a Windows checkout with the sibling sources available:

```powershell
# Library checks
./scripts/check.ps1

# Public showcase and browser acceptance at http://127.0.0.1:8795/
./scripts/check-showcase.ps1 -Serve -Browser

# Native Rust showcase in the system WebView (uses the sibling Glory source)
cargo run --manifest-path examples/web/Cargo.toml --features wry-showcase --bin showcase_wry -- badge

# Windows WebView2 acceptance, with Playwright installed
node scripts/showcase/check-showcase-wry.cjs
```

See [development checks](docs/development-checks.md) for formatting, optional
Web/native gates and versioned build tools. Verification artifacts use the owning workspace target directory. Cargo home and
compiler temporaries inherit the caller environment. Library and example lockfiles are
prepared locally, ignored by Git and retained for `--locked` checks.

The [inventory](docs/widget-inventory.json) and generated catalog are validated by
`python scripts/widget-plan.py --check`. The older Web galleries on port 8794
remain acceptance fixtures; the Rust showcase on port 8795 is the public site.

CI selects checks from the [complete change scope](docs/ci-scopes.md). Markdown-only
changes run documentation checks. Showcase styles and pages run website checks;
library changes retain the complete Rust/native/widget checks. Pushes to `main`
deploy the [accepted showcase artifact](deploy/README.md) after all checks required
for that change pass. Full page/palette sweeps run daily and for releases.
Its [pinned dependencies](deploy/dependencies.json) describe the reproducible
production source set, separately from ordinary sibling-source development.

## Explore further

- [Widget and theme guide](docs/widget-guide.md) — builder APIs, state, fields, composites and layers.
- [DSL guide](docs/dsl.md) — one Widget contract across Rust and XML syntax.
- [Capability ledger](docs/widget-capabilities.md) — per-widget host support and evidence.
- [API surface](docs/mantine-api-surface.md) — comparison of properties and local entry points.
- [WASM size baseline](docs/wasm-size.md) — reproducible builds and actual-widget comparisons.
- [Release instructions](RELEASING.md) — dependency checks, packaging and evidence requirements.

## License

[Apache-2.0](LICENSE). See [NOTICE](NOTICE) and
[licensing details](docs/licensing.md) for retained third-party notices.
