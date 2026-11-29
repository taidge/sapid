# Markdown editor example

The widgets CI runs `scripts/check-markdown.ps1` with the pinned browser tools.
The same script builds and serves this fixture and runs all browser checks locally;
pass `-Playwright` when the module is outside Node's default module search path.

Build with `cargo build --manifest-path examples/markdown/Cargo.toml --target
wasm32-unknown-unknown`, run wasm-bindgen with `--target web` on the resulting
library, then copy `index.html` and `styles/sapid.css` beside its generated files.
Serve that directory with an ordinary static HTTP server.

The example exercises source editing, live previews, view switching, real
selection formatting, controlled external replacement and readonly/disabled
states. Controls below the editor are acceptance/demo controls, not part of the
reusable editor. Runtime outputs belong in the ignored `artifacts/` directory.
