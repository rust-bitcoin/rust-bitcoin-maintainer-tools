# cargo-rbmt

A `cargo` orchestrator built with [xshell](https://github.com/matklad/xshell) that codifies `rust-bitcoin` build standards and patterns. `cargo-rbmt` manages toolchain and lockfile dependency versions for thorough and reproducible tests.

## Table of Contents

- [Environment Variables](#environment-variables)
- [Configuration](#configuration)
  - [Version Pinning](#version-pinning)
- [Commands](#commands)
  - [api](#api)
  - [docs](#docs)
  - [fmt](#fmt)
  - [integration](#integration)
  - [lint](#lint)
  - [lock](#lock)
  - [prerelease](#prerelease)
  - [run](#run)
  - [test](#test)
    - [no_std](#no_std)
    - [matrix](#matrix)
  - [toolchains](#toolchains)
  - [tools](#tools)
  - [tree](#tree)
  - [with](#with)
- [Workspace Integration](#workspace-integration)
  - [1. Install on system](#1-install-on-system)
  - [2. Add as a dev-dependency](#2-add-as-a-dev-dependency)
- [CI Actions](#ci-actions)

## Environment Variables

* `RBMT_LOG_LEVEL`
  * `verbose`: [DEFAULT] Print out underlying cargo commands and all their output, good for CI.
  * `quiet`: Suppress both cargo and rbmt stderr to reduce all noise.
  * `progress`: Show rbmt stderr on a single line with a visual indicator, for interactive use.
* `RBMT_INSTALL_RBMT_VERSION`
  * `false`: [DEFAULT] Does not attempt to update version.
  * `true`: Attempts to update to pinned version of cargo-rbmt.

## Configuration

Configuration for `cargo-rbmt` is stored in `[package.metadata.rbmt]` in a package's `Cargo.toml` manifest. Some configuration lives under `[workspace.metadata.rbmt]` in the root manifest of a workspace, but can fallback to `[package.metadata.rbmt]` if there is only one package in the repository.

> **NOTE:** Cargo reserves `[package.metadata]` and `[workspace.metadata]` as explicitly supported extension points for third-party tooling. Cargo itself ignores any keys nested under these tables, so they will never clash with a future built-in Cargo field. `[workspace.metadata]` was stabilized in Cargo 1.46 and `[package.metadata]` has been around much longer. The `rbmt` sub-key further namespaces the configuration to avoid collisions with other tools. If a repository only has one package and is not using any workspace features, use the `package` namespace because simply adding the `workspace.metadata` settings enables workspace features in cargo.

### Version Pinning

Pin a specific version of `cargo-rbmt` by setting `rbmt.version` in the `[workspace.metadata]` or `[package.metadata]` section. When a version pin is configured, `cargo-rbmt` checks its own version on startup and refuses to run if it doesn't match.

```toml
[workspace.metadata]
rbmt.version = "0.6.0"
```

Two global flags control the behaviour on mismatch.

* `--ignore-rbmt-version` (`-i`): Skip the check and run with whatever version is installed.
* `--install-rbmt-version` (`-I`) (`RBMT_INSTALL_RBMT_VERSION=true`): Install the pinned version via `cargo install`, then exit with code `79` so the caller can re-run.

The pinned version can be automatically bumped with `cargo rbmt tools --update`.

## Commands

All of `cargo-rbmt`'s subcommands use one of the lockfiles (minimal, maximum, recent, or existing) through the `--lockfile` flag. The lockfiles are generated and managed with the [`lock`](#lock) command. With no `--lockfile`, a command uses the maximum declared lockfile by default, except `test`, which uses the minimum.

### api

The `api` command helps maintain API stability by generating and diff'ing a package's public API. It uses the [public-api](https://github.com/Enselic/cargo-public-api) crate under the hood.

> **NOTE:** `api` has an implicit dependency on the version of the nightly toolchain since it relies on an unstable docsrs interface. Currently, it requires [*nightly-2025-08-02* or later](https://github.com/cargo-public-api/cargo-public-api/blob/main/README.md#compatibility-matrix).

```toml
[api]
snapshot = false
features = [ ["alloc"], ["alloc", "serde"] ]
private = ["bitcoin-internals"]
```

A package's API depends on what features are enabled, so no features enabled and all features enabled are always generated. Specific feature sets can be added through the `api.features` configuration. Use `-p` to scope the check to specific packages.

Packages without a library target (bin-only crates) are skipped automatically.

```bash
cargo rbmt api --snapshot --baseline v0.1.0
```

If the `--snapshot` flag is passed in, API files are generated under `<package-dir>/api/<feature-set>/`. If the `--no-print` flag is passed in, the current APIs are not printed to stdout. If the `--baseline` flag is set, the current APIs are compared to their versions at the given git ref. Any changes are reported and the command exits with code `2`. Private dependency leaks exit with code `3`, and hard failures like build errors exit with code `1`. Three distinct exit codes let CI flag API changes and leaks for developer review without treating them as infrastructure failures.

If there are dependencies which should not be a part of the public API, they can be listed in the `private` config. The command will fail if they are detected. This is a hack until RFC #3516 lands in cargo.

#### `#[doc(hidden)]` policy

Items marked with `#[doc(hidden)]` are *excluded from API snapshots and breaking change detection*. `#[doc(hidden)]` is an escape hatch to allow API changes without triggering breaking change warnings in CI. While hiding documentation doesn't change the actual types or signatures, it signals that the item is not part of the public API contract and may be modified or removed without warning.

### docs

The `docs` command builds documentation following the convention in the rust-bitcoin ecosystem.

```bash
cargo rbmt docs
```

### fmt

The `fmt` command formats all files in the workspace using `rustfmt` with the nightly toolchain, which is the convention in the rust-bitcoin ecosystem.

```bash
cargo rbmt fmt
cargo rbmt fmt --check
cargo rbmt fmt -p bitcoin
```

### integration

The `integration` command runs tests in isolated integration sub-packages designed to work with the [`corepc`](https://github.com/rust-bitcoin/corepc) testing framework, which provides Bitcoin Core binaries and testing infrastructure. Integration sub-packages should define its own `[package.metadata.rbmt.toolchains.stable]` to lock a stable version.

Integration sub-packages should be *standalone*, not members of a workspace. This ensures test infrastructure dependencies don't influence workspace dependency resolution which could change the minimum versions for tests.

The integration package declares and maintains its own lockfiles (see [lock](#lock)). `cargo rbmt integration` activates the package's lockfile before running tests, defaulting to the minimum declared lockfile; override with `--lockfile`.

```toml
[package.metadata.rbmt.integration]
# Integration tests package name, defaults to "bitcoind-tests".
package = "bitcoind-tests"
# Versions to test. If omitted, tests all discovered versions from Cargo.toml.
versions = ["29_0", "28_2", "27_2"]
```

### lint

The `lint` command detects duplicate dependencies, but some may be unavoidable (e.g., during dependency updates where transitive dependencies haven't caught up). Configure `[package.metadata.rbmt.lint]` to whitelist specific duplicates.

```toml
[package.metadata.rbmt.lint]
allowed_duplicates = [
    "syn",
    "bitcoin_hashes",
]
```

> **NOTE:** Linting is only enforced (through command failure) on the given *nightly* toolchain. It is possible for different versions of rust to have different lint rules and behaviour, so to keep things simple just the newest is considered fail worthy.

### lock

To ensure your package works with the full range of declared dependency versions, `cargo-rbmt` can generate lockfiles for different version scenarios.

* `Cargo-minimal.lock` - Minimum versions that satisfy your dependency constraints. Verifies that direct dependency versions aren't being bumped by transitive dependencies. This is the most rigorous test for a workspace's dependency constraints.
* `Cargo-maximum.lock` - Maximum versions that satisfy your dependency constraints. Verifies new dependency versions, in other words, that the workspace is forwards compatible. This could cause churn if upstream dependencies are not very stable.
* `Cargo-recent.lock` - Recent versions start out the same as maximum, but are conservatively updated. Versions are only increased if needed due to new dependency constraints. This is a middle ground which optimizes stability since a workspace is not exposed to unstable upstream dependencies.

The `lock` command generates and maintains these files for you. You can then use `--lockfile` with any command to test against any version set.

Declare which lockfiles your workspace maintains. `lock` generates them by default, and subcommands pick their default `--lockfile` from this set (maximum for most commands, minimum for `test`):

```toml
[workspace.metadata.rbmt.lock]
lockfiles = ["minimal", "maximum", "recent"]
```

```bash
# Generate minimal and maximum (default when no lockfiles are configured).
cargo rbmt lock
# Filter to only generate a subset of the declared lockfiles.
cargo rbmt lock --lockfiles minimal
```

The `lock` command operates on the workspace it is run in, and also recursively discovers and updates every independent workspace root (sub-workspaces with their own `Cargo.toml`) in the repository. Sub-workspaces opt-out by setting `rbmt.lock.lockfiles = []`.

When you specify `--lockfile`, the tool copies that lockfile to `Cargo.lock` before running the command. This allows you to test your code against different dependency version constraints.

```bash
# Test with minimal versions.
cargo rbmt test --lockfile minimal
# Test with maximum versions.
cargo rbmt test --lockfile maximum
```

### prerelease

The `prerelease` command performs readiness checks before releasing a package. Without `--baseline`, checks run on all packages unconditionally. With `--baseline <ref>`, only packages with a version bump in `Cargo.toml` since `<ref>` are checked.

```bash
# Check all packages unconditionally.
cargo rbmt prerelease
# Only check packages that have bumped their version since the given ref.
cargo rbmt prerelease --baseline v0.5.5
```

Use `-p` to scope checks to specific packages.

```bash
cargo rbmt prerelease -p bitcoin -p hashes
```

### run

The `run` command executes arbitrary cargo commands with the specified toolchain and lockfile.

```bash
cargo rbmt run --lockfile minimal --toolchain nightly -- <CARGO_COMMAND> [ARGS...]
```

The `--` separator tells `cargo-rbmt` to stop parsing its own flags and pass everything after it to cargo. For example, here is how to run benchmarks with the nightly toolchain.

```bash
cargo rbmt run --toolchain nightly -- bench
```

The `--baseline <ref>` flag checks that every commit between `<ref>` and `HEAD` can run the command.

### test

The `test` command runs feature matrix testing for your package. Every run unconditionally tests all features enabled, no features enabled, and each feature by itself. A package's features are auto-discovered. Randomly sampled feature subsets (number of sets grows with the number of package features) are tested per commit ID to try and catch interaction bugs without running massive matrices on every run.

The default toolchain is the oldest one configured in the workspace: MSRV when a `rust-version` is declared, pinned stable, or pinned nightly.

The `--baseline <ref>` flag checks that every commit between `<ref>` and `HEAD` passes the test suite, ensuring the branch remains bisectable.

Arguments after `--` are passed to both build and test commands.

```bash
cargo rbmt test -- -Z build-std --target x86_64-unknown-linux-gnu
```

For test-specific options use environment variables. There are many different layers under the hood, so might take some searching. For example, setting thread counts in tests uses the `RUST_TEST_THREADS` environment variable.

```bash
RUST_TEST_THREADS=4 cargo rbmt test
```

> **NOTE:** The separate build step detects implicit test code dependencies. Example runs use default settings and ignore all arguments.

```toml
[package.metadata.rbmt.test]
# Examples to run with different feature configurations.
#
# Supported formats:
# * "name" - runs with no default features.
# * "name:feature1 feature2" - runs with specific features.
examples = [
    "bip32",              # No default features
    "bip32:serde rand",   # Specific features
]

# Features to exclude from auto-discovery.
# Use for internal or alias features that should not be tested in isolation.
exclude_features = ["_internal", "default-features"]

# Always test specific feature combinations.
exact_features = [
    ["serde", "rand"],        # Test serde and rand interaction.
    ["serde", "std"],         # Assuming serde has a weak dependency on std, test interaction when enabled.
    ["rand", "std"],          # Assuming rand has a weak dependency on std, test interaction when enabled.
    ["serde", "rand", "std"], # Test both with weak dependency interaction.
]

# Run tests on all possible feature subsets instead of the default handful per-commit.
sample_strategy = "all"

# Feature-specific MSRV overrides.
msrv_overrides = { "serde" = "1.75.0" }
```

#### no_std

When a package declares `#![no_std]` in its library source, `cargo-rbmt test` automatically performs an additional verification step on the `thumbv7m-none-eabi` target to try and detect unintentional std library usage.

#### matrix

While `cargo rbmt test` runs the feature matrix for a single toolchain/lockfile pair, CI should test across multiple pairs to cover the compatibility space. Testing the *extremes*, the oldest compiler with the oldest dependencies and the newest compiler with the newest dependencies, catches the two categories of problems that matter.

| Pair          | Toolchain   | Lockfile   | Catches |
|---------------|-------------|------------|---------|
| Lower bound   | `msrv`      | `minimal`  | Code that requires a newer compiler than the declared MSRV; dependency version constraints declared too low. |
| Upper bound   | `stable`    | `maximum`  | Breaks caused by newer dependency versions (API changes, trait conflicts, version clashes). |

The combinations between these extremes (`stable/minimal`, `msrv/maximum`) are not as interesting. If the MSRV compiler builds the oldest deps, then a strictly more capable stable compiler will also build them. And the library's obligation is to ensure *some* valid dependency resolution works on the MSRV, whether users can resolve *newer* deps on their MSRV toolchain is between them and their `Cargo.lock`.

### toolchains

The `toolchains` command installs the three required toolchains for `cargo-rbmt` commands, `nightly`, `stable`, and `MSRV`. `nightly` and `stable` versions are read from the current workspace's `Cargo.toml`. When updating, all independent workspace roots that declare the toolchain are updated (see `--update-nightly`/`--update-stable`). The `MSRV` is read from all the package manifests in a workspace. Workspaces must declare a single consistent MSRV across all packages. Workspaces with conflicting `rust-version` fields are not supported.

> **NOTE:** This command requires `rustup` on the system, which is not the case for all other `cargo-rbmt` commands.

Workspace enabled repositories should set the versions under the `workspace.metadata.rbmt.toolchains` namespace in the root `Cargo.toml`. If a repository is a single package without a workspace, use the `package.metadata.rbmt.toolchains` namespace instead.

```toml
[workspace.metadata.rbmt.toolchains]
nightly = "nightly-2026-03-13"
stable = "1.93.1"
```

The current versions can be queried with the `--msrv`, `--stable`, or `--nightly` flags.

```bash
cargo +$(cargo rbmt toolchains --nightly) test --features one-off
```

The `--update-nightly` and `--update-stable` flags each install the corresponding floating toolchain, query its resolved version from `rustc`, and write the result to the pinned version of every workspace that declares the toolchain (the root manifest and any independent sub-workspaces) before proceeding with the normal install and export.

### tools

The `tools` command installs external cargo tools whose versions are pinned in the current workspace's `Cargo.toml`. The preferred location is `[workspace.metadata.rbmt.tools]`. This also manages the version of rbmt itself if set at `workspace.metadata.rbmt.version`. When updating (`--update`), all independent workspace roots that declare tools or an `rbmt.version` pin are updated.

> **Note:** Tools are installed via `cargo install`. Installing or updating a tool overwrites any previously installed version of that binary system-wide. If you rely on a specific version of a tool outside of this workflow, be aware that running `cargo rbmt tools` will replace it with the pinned version.

```toml
[workspace.metadata.rbmt.tools]
cargo-semver-checks = "0.46.0"
cargo-public-api = "0.50.1"
```

For single-package repos with no explicit `[workspace]` table, `[package.metadata.rbmt.tools]` is supported as a fallback.

```bash
# Install all tools at their pinned versions.
cargo rbmt tools

# Install only a specific tool.
cargo rbmt tools cargo-semver-checks

# Install each tool at its latest version and update the pins in every workspace that declares them.
cargo rbmt tools --update

# Update only a specific tool.
cargo rbmt tools --update cargo-public-api
```

### tree

The `tree` command shows the internal workspace dependency tree flattened into release order. It exists to help plan "waves" of releases: a package can only be published once all of its internal (workspace member) dependencies are published.

```bash
# Release order for all publishable packages in the workspace.
cargo rbmt tree
# Release order restricted to the internal dependencies of one package root.
cargo rbmt tree -p bitcoin
# Only show packages with changes since a git ref.
cargo rbmt tree --baseline bitcoin-0.33.0-beta
```

### with

The `with` command runs an arbitrary command with the selected lockfile and toolchain, transparently inheriting stdio and relaying the child's exit code. Unlike [`run`](#run), it does *not* resolve workspace packages, iterate commits, or capture/redirect output.

```bash
cargo rbmt with --lockfile maximum --toolchain nightly -- cargo mutants --in-place
```

## Workspace Integration

`cargo-rbmt` can simply be installed globally on a system or added as a dev-dependency to a package.

### 1. Install on system

Install the tool globally on your system with `cargo install`.

```bash
cargo install cargo-rbmt@0.1.0
```

Then run from anywhere in your repository as a cargo subcommand. It can also be called directly as `cargo-rbmt`.

```bash
cargo rbmt lint
```

### 2. Add as a dev-dependency

Add as a dev-dependency to a workspace member. This pins the tool version in your lockfile for reproducible builds. But this also means that `cargo-rbmt` dependencies could influence version resolution for the workspace.

```toml
[dev-dependencies]
cargo-rbmt = "0.1.0"
```

Then run via cargo.

```bash
cargo run --bin cargo-rbmt -- lint
```

It might be worth wrapping in an [xtask](https://github.com/matklad/cargo-xtask) package for a clean interface.

## CI Actions

A composite action is provided to make it easy to use `cargo-rbmt` in Github/Forgejo Actions CI. Although it might be easier to write a custom action per-repository.

For faster CI runs, consider adding cargo build caching to your workflow with something like `Swatinem/rust-cache`.

```yaml
steps:
  - uses: actions/checkout@v6
  - uses: Swatinem/rust-cache@v2
  - uses: rust-bitcoin/rust-bitcoin-maintainer-tools/.github/actions/setup-rbmt@master
  - run: cargo rbmt test
```

See the [action](../actions/setup-rbmt/action.yml) for more details.
