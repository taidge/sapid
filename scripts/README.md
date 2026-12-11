# Sapid Scripts

Scripts under `scripts/` are organized into layers by role:

- **`scripts/` (root entrypoints):** Primary local and CI CLI entrypoints:
  - Build/test gates: `check.ps1`, `check-dsl.ps1`, `check-markdown.ps1`, `check-msrv.ps1`, `check-showcase.ps1`, `format.ps1`, `audit-dependencies.ps1`
  - Tooling & release: `install-build-tools.ps1`, `deploy-pages.ps1`, `release.py`, `verify-registry.py`
  - Browser acceptance runners: `browser.cjs`, `showcase-acceptance.cjs`
  - Catalog/doc generators: `widget-plan.py`, `capability-gallery.py`, `showcase-catalog.py`
- **`scripts/ci/`:** Internal CI, build-path, lockfile, packaging, asset-fingerprinting, and scope-classification modules (`ci_scope.py`, `check_doc_links.py`, `checkout_engines.py`, `ci-cache-paths.ps1`, `library_lock.py`, `local-build-paths.*`, `audit_evidence.py`, `registry_package_audit.py`, `normalized_publication.py`, `prepare_upstream_msrv.py`, `site-assets.py`, `snapshot-workspace.py`).
- **`scripts/tests/`:** Unit and regression tests for scripts, CI scope, formatting, DSL paths, tool integrity, and release gates (`test_*.py`, `test_*.cjs`, `test-*.ps1`, `test-*.py`).
- **`scripts/showcase/`:** Active showcase site, routing, Theme Studio, layout, style, and WebView2 acceptance scripts, plus shared browser harness helpers (`showcase-browser-env.cjs`, `showcase-playground-checks.cjs`, `check-theme-export.ps1`, `test_theme_studio_browser.cjs`).
  - **`scripts/showcase/remediation/`:** Active showcase page-remediation acceptance suites orchestrated by `showcase-acceptance.cjs`.
- **`scripts/widgets/`:** Focused widget-level Playwright browser verification scripts (`*-showcase-browser.cjs`, `*-browser.cjs`).
- **`scripts/audit/`:** Historical/manual audit, upstream Mantine API comparison, and visual review scripts (`audit-*`, `mantine-api-*`, `render-shared-page-review.py`, `showcase-example-*`, `showcase-panel-*`, `showcase-reference-*`, `showcase-remediation-p1.cjs`, etc.).
