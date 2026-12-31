# Coordinated release versions

The Sapid workspace exposes Glory 0.15 types and requires Glory 0.15.0 or a later compatible 0.15 patch.
Development examples use the sibling Glory checkout. Applications resolve Glory from crates.io.
The tested engine versions are Apace 0.7.0, Takia 0.17.2 and Wingy 0.32.1.
Use the five sibling source repositories. Frozen publication checks use the
Glory revision in deploy/dependencies.json.

The library requires Rust 1.99. The native example requires Rust 1.100.
All workspaces use resolver 3. Cargo.lock files
in library, example and benchmark workspaces are ignored; the separate website
repository retains its lockfiles. Check scripts generate a missing local lock once
and then use --locked. To explicitly refresh an existing resolution, run cargo update.

The native renderer uses Stylot 0.26.0 from crates.io.

Normal development CI checks pinned sibling commits. Frozen publication checks
use the engine tags or source checkout overrides recorded by the pinned Glory release. Registry-only consumers
independently verify the packaged dependency graph; sibling-source checks alone
do not establish registry compatibility.

The MSRV matrix checks both the product's pinned Glory revision and upstream main.
Only the disposable `upstream-main` CI checkout retargets Sapid's two Glory version
requirements to the checked-out facade version, before cache/lock preparation.
`scripts/ci/prepare_upstream_msrv.py` refuses existing lockfiles and foreign dependency
paths. Product-pin and publication checks retain the committed dependency requirements;
an upstream compatibility result does not validate a new release dependency.
See [licensing](licensing.md) for Apache-2.0 and retained third-party notices.
