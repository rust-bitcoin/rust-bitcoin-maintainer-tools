# Changelog

## [0.6.0] - 2026-12-18

* `lock` now recursively processes every independent workspace root in the repository, assuming each sub-workspace wants its declared lockfiles managed. A workspace can opt-out by setting `rbmt.lock.lockfiles = []`.
* `lock --lockfiles` is now a filter on each workspace's declared set rather than a global override.
* `toolchains --update-nightly` and `--update-stable` now discover and update all workspace roots that declare the relevant toolchain.
* `tools --update` now discovers and updates tools across all workspace roots that declare the relevant tools or an `rbmt.version` pin.
* Add `--no-print` flag to `api` to skip printing the current APIs to stdout.
* `api` no longer reports private changes as API diffs on nightlies from 2026-11-28 on.

## [0.5.6] - 2026-11-23

* [BREAKING] Simplify `prerelease`: remove `--force` flag and `prerelease.enabled` config; make `--baseline` optional. Without `--baseline`, checks run on all packages unconditionally. With `--baseline <ref>`, only packages with a version bump since `<ref>` are checked.
* [BREAKING] Remove `api.enabled` configuration. The `api` command now runs on all workspace packages (or those selected with `-p`), skipping packages without a library target. API snapshot validation now runs before any side-effects produced.
* `test` now defaults to the oldest configured toolchain.

## [0.5.5] - 2026-11-11

* Add `with` subcommand for running an arbitrary command with the selected lockfile and toolchain. Unlike `run`, `with` does not resolve workspace packages, iterate commits, or capture/redirect output.
* Track per-package test time and show it in the `test` summary.
* [BREAKING] Remove the `generate` command.
* [BREAKING] `lock` no longer syncs the `Cargo.lock` of nested workspaces; each workspace now declares and maintains its own lockfiles by running `cargo rbmt lock` from its own directory.
* `integration` now activates the integration package's lockfile (defaulting to the minimum declared lockfile) and gains a `--lockfile` flag.
* Beef up the `api` command's private dependency leak configuration handling.
* [BREAKING] `api` now exits 3 on private dependency leak (was 1, which is now reserved for tool errors). Exit code 2 remains for API diffs.
* More robust default merge base detection for `api`, `tree`, and `prerelease` commands.
* Output more debug information, especially for lockfile and toolchain selection.

## [0.5.4] - 2026-10-21

* Add `[workspace.metadata.rbmt.lock.lockfiles]` to declare which lockfiles `lock` generates by default.
* Derive subcommand `--lockfile` defaults from the declared lockfiles, maximum (new) for all commands except minimum (old) for `test`.
* Add `-V` and `--version` to print cargo-rbmt version.
* Add signal handling for more robust git and lockfile state management.
* Manage rbmt version with `tools`.
* Add error code 2 to `api` on API diff detection.
* Add `--install-rbmt-version` (`-I`, env `RBMT_INSTALL_RBMT_VERSION`) to auto-install the pinned rbmt version on mismatch then exit with code 79 so callers can re-run.

## [0.5.3] - 2026-08-14

* Add `tree` command which shows internal workspace packages in release order (deepest dependency chain first) to help plan release waves.
* Add global `--ignore-version` (`-i`) flag to skip the startup `rbmt.version` check.
* Add `lock` now also conservatively syncs the `Cargo.lock` of nested workspaces (e.g. embedded test crates) via `cargo fetch`. Only tracked lockfiles are managed. Opt out per nested workspace root with `[workspace.metadata.rbmt.lock] enabled = false` (`[package.metadata.rbmt.lock]` fallback for packages without a `[workspace]` table).
* Fix `tools --update` to lock install.

## [0.5.2] - 2026-08-03

* Add `--no-update` to toolchain install to avoid network requests speeding up test matrix execution.
* Flip `prerelease.enabled` default to `true` since the version bump detection is usually enough.

## [0.5.1] - 2026-07-15

* Fix bug in `run` where package name instead of package ID are passed to cargo.

## [0.5.0] - 2026-07-08

* [BREAKING] Combine `docs` and `docsrs` into one `docs` command which runs docsrs mode by default. Use `--no-docsrs` for the stable toolchain docs build.
* Add private dependency leaks in public api detection to `api`.
* [BREAKING] Refactor the `api` command around diff detection.
* Fix discrepancy between `nightly` toolchain commit date vs. publish date.
* Add `--baseline` functionality to the `run` command to run per-commit.
* Push `--lockfile` arg to be per-subcommand since about half of the subcommands don't use it.
* Add version check at runtime if `workspace.metadata.rbmt.version` is set to a semver or hash value to ensure the right version of `cargo-rbmt` is running.

## [0.4.1] - 2026-06-24

* Fix windows support with correct internal `Path` usage.
* Fix `docs`/`docsrs` bug where a package with no examples is a no-op.

## [0.4.0] - 2026-06-16

* Add dynamic MSRVs based on features to the `test` command.
* [BREAKING] Drop the `-` syntax for running an example with no default features in `test`. Instead, an empty list now means no default features.
* `api` output files no longer de-dupe equivalent lines, instead they add relevant context to each line (e.g. add the trait impl).
* Add a `sample_strategy` configuration to the `test` command in order to allow testing all possible feature sets.
* Add the `Cargo-maximum.lock` lockfile version for maximum dependency version testing.
* Tweak how build and test args are passed down in `test`.
* Rename the `--lock-file` flag to `--lockfile` to match cargo conventions (e.g. the unstable `--lockfile-path flag`). Still has an alias for backwards compatibility.
* [BREAKING] Drop the `bench` command in favor of just running `run -- bench`.
* [BREAKING] Remove the debug assertions flag from `test`, users should set `RUSTFLAGS` directly.

## [0.3.0] - 2026-05-15

* New `generate` command ensures files are generated.
* Capture failure output in `docs`, `docsrs`, and `fmt` commands.
* Enforce toolchain in `integration` package.
* Dedupe lines in API file output.
* [BREAKING] Refactor the `test` command interface to allow any cargo commands to be passed to all the underlying `cargo test` commands.

## [0.2.1] - 2026-05-04

* Fix color output in `progress` mode.
* Add a `version` command which shows git revision and manifest version of rbmt.

## [0.2.0] - 2026-04-29

* Switch license from CC0 to Apache-2.0/MIT.
* Add `run` command as a cargo passthrough with toolchain and lockfile management.
* Add `progress` mode to `RBMT_LOG_LEVEL` for interactive use.
* Add trailing newline clean up to `fmt`.
* Add building example docs.
* More robust lockfile management when using the baseline feature of `test`.
* Support older MSRVs (e.g. 1.56.0) for lockfile management.

## 0.1.0 - 2026-03-20

Initial release of `cargo-rbmt`, a cargo subcommand for rust-bitcoin maintainer workflows. This matches the functionality of the legacy ci shell scripts and codifies a few common job patterns.

* **Lock File Management** // `lock` manages cargo lock files for minimal, existing, and recent dependency versions.
* **Toolchain Management** // `toolchains` can install and manage Rust toolchains (stable, nightly, MSRV) with automatic pinning. The correct toolchain is automatically selected per-command when necessary.
* **General Linting** // `fmt`, `lint`, `docs` and friends handle general linting.
* **Find Duplicate Dependencies** // `lint` detects duplicate dependencies in a package and across a workspace.
* **Matrix Tests** // Test across toolchains (stable, nightly, MSRV), dependencies (minimal, recent), and feature sets of a package. Can also ensure bisectability hammering all commits in a branch.
* **API Checks** // `api` can help expose accidental changes to the exposed API of a package.
* **Prerelease Help** // Run readiness checks before a crate is released with `prerelease`.
* **Tool Version Pinning** // Install and update tools pinned in workspace metadata with the `tools` command.
* **Importable CI Actions** // GitHub/Forgejo actions for common tasks like toolchain and tool version updates.

[Unreleased]: https://git.rust-bitcoin.org/rust-bitcoin/rust-bitcoin-maintainer-tools/compare/cargo-rbmt-0.6.0...HEAD
[0.6.0]: https://git.rust-bitcoin.org/rust-bitcoin/rust-bitcoin-maintainer-tools/compare/cargo-rbmt-0.5.6...cargo-rbmt-0.6.0
[0.5.6]: https://git.rust-bitcoin.org/rust-bitcoin/rust-bitcoin-maintainer-tools/compare/cargo-rbmt-0.5.5...cargo-rbmt-0.5.6
[0.5.5]: https://git.rust-bitcoin.org/rust-bitcoin/rust-bitcoin-maintainer-tools/compare/cargo-rbmt-0.5.4...cargo-rbmt-0.5.5
[0.5.4]: https://git.rust-bitcoin.org/rust-bitcoin/rust-bitcoin-maintainer-tools/compare/cargo-rbmt-0.5.3...cargo-rbmt-0.5.4
[0.5.3]: https://git.rust-bitcoin.org/rust-bitcoin/rust-bitcoin-maintainer-tools/compare/cargo-rbmt-0.5.2...cargo-rbmt-0.5.3
[0.5.2]: https://git.rust-bitcoin.org/rust-bitcoin/rust-bitcoin-maintainer-tools/compare/cargo-rbmt-0.5.1...cargo-rbmt-0.5.2
[0.5.1]: https://git.rust-bitcoin.org/rust-bitcoin/rust-bitcoin-maintainer-tools/compare/cargo-rbmt-0.5.0...cargo-rbmt-0.5.1
[0.5.0]: https://git.rust-bitcoin.org/rust-bitcoin/rust-bitcoin-maintainer-tools/compare/cargo-rbmt-0.4.1...cargo-rbmt-0.5.0
[0.4.1]: https://git.rust-bitcoin.org/rust-bitcoin/rust-bitcoin-maintainer-tools/compare/cargo-rbmt-0.4.0...cargo-rbmt-0.4.1
[0.4.0]: https://git.rust-bitcoin.org/rust-bitcoin/rust-bitcoin-maintainer-tools/compare/cargo-rbmt-0.3.0...cargo-rbmt-0.4.0
[0.3.0]: https://git.rust-bitcoin.org/rust-bitcoin/rust-bitcoin-maintainer-tools/compare/cargo-rbmt-0.2.1...cargo-rbmt-0.3.0
[0.2.1]: https://git.rust-bitcoin.org/rust-bitcoin/rust-bitcoin-maintainer-tools/compare/cargo-rbmt-0.2.0...cargo-rbmt-0.2.1
[0.2.0]: https://git.rust-bitcoin.org/rust-bitcoin/rust-bitcoin-maintainer-tools/compare/cargo-rbmt-0.1.0...cargo-rbmt-0.2.0
