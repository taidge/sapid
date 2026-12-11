# Sapid scripts

The root of `scripts/` holds the main commands for development, CI, release,
and generated documentation. Start with `check.ps1` for local verification or
`showcase-acceptance.cjs` for a built showcase.

| Directory | Contents |
| --- | --- |
| `ci/` | CI scope, build paths, lockfiles, package checks, and site asset tooling |
| `tests/` | Regression tests for the scripts and CI tooling |
| `showcase/` | Site-wide browser checks and shared showcase harness code |
| `showcase/docs/` | Acceptance suites for showcase documentation pages, named by widget or page group |
| `widgets/` | Focused browser checks, named `<widget>-browser.cjs` or `<widget>-<scenario>-browser.cjs` |
| `audit/mantine/` | Mantine API and browser comparison tools |
| `audit/shared-pages/` | Shared-page inventory, screenshots, and review reports |
| `audit/showcase/` | Manual showcase visual probes and reports |

Use lowercase kebab-case for directory names and command filenames. Use
`snake_case.py` for internal Python modules under `ci/` and `test_*.py` for
Python test discovery. Use `test-*` for JavaScript and PowerShell tests. Let the
directory carry the subject when it is already clear, as in `showcase/docs/schedule.cjs`.

Run script tests from the repository root:

```text
python -m unittest discover -s scripts/tests -p "test_*.py"
node --test scripts/tests/test-showcase-acceptance.cjs scripts/tests/test-browser-fixture.cjs
pwsh -NoProfile -File scripts/tests/test-ci-cache.ps1
```
