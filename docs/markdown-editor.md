# Markdown editor

Enable `editor` and use `markdown_editor()` for Markdown input with a compact
formatting toolbar, insertion menu, undo/redo and Source / Live preview / Preview
views. Source remains mounted across mode changes.

The library pins the merged Glory Markdown implementation from GitHub. Development
examples patch that Git source to the sibling checkout; consumers do not require
the development directory layout. Library versions remain 0.9.1.

```rust
use glory::ui::{Widget, widget};
fn demo() -> impl Widget {
    widget(|scope| {
        let markdown = scope.cage("# Notes\n\n- [ ] Write something".to_owned());
        sapid::markdown_editor().value(markdown).name("Notes")
            .placeholder("Write in Markdown…")
            .on_value_change(move |next| markdown.revise(|value| *value = next))
            .show_in(scope)
    })
}
```

`default_value` and `default_mode` affect only uncontrolled inputs. `mode` and
`on_mode_change` control a `MarkdownMode`. Markdown strings are accepted/emitted
without a rich-document round trip. View changes never rewrite their value.

`controller_ref` exposes Glory's `MarkdownController`; `Command::Insert` supports
application-owned uploads. `max_bytes`, `readonly` and `enabled` guard edits
before callbacks. Formatting uses actual host selections and pauses during IME.
Use `label("Live preview", translated)` and English action names for localization.
Labels accept static strings, Cages or Bonds; language changes retain the source
input, selection and mode. Unstyled appearance also applies to the insertion
menu and URL dialog controls.
`toolbar_extra` accepts application-owned actions; `render_preview` replaces the
default preview for authenticated resource policies. Custom renderers own URL
and sanitization decisions. The default preview does not load remote images.

Classes: `sapid-markdown-editor`, `sapid-markdown-toolbar`,
`sapid-markdown-formatting`, `sapid-markdown-modes`, `sapid-markdown-body`,
`sapid-markdown-body-{source,live,preview}`, `sapid-markdown-source-pane`,
`sapid-markdown-source`, `sapid-markdown-preview-pane`. `.unstyled()` delegates
appearance while preserving behavior and semantics.

The component supplies source editing with a live preview, not inline WYSIWYG
syntax hiding or interactive table cells. Real OS IME and assistive-technology
acceptance remain distinct from protocol simulations.
