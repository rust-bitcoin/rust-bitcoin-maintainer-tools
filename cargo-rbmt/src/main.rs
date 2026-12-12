// SPDX-License-Identifier: MIT AND Apache-2.0

// Allow all other modules to use environment macros.
#[macro_use]
mod environment;

mod api;
mod cleanup;
mod docs;
mod fmt;
mod git;
mod integration;
mod lint;
mod lock;
mod prerelease;
mod run;
mod semantic_version;
mod test;
mod toolchain;
mod toolchains;
mod tools;
mod tree;
mod version;
mod with;

use std::process;

use clap::{Parser, Subcommand};
use lock::{GeneratableLockFile, LockFile};
use toolchain::Toolchain;
use xshell::Shell;

#[derive(Parser)]
#[command(name = "cargo-rbmt")]
#[command(about = "Rust Bitcoin Maintainer Tools", long_about = None)]
#[command(version = env!("RBMT_BUILD_VERSION"))]
struct Cli {
    /// Filter which packages are operated on in the workspace. Can be a package's manifest name or directory.
    #[arg(short = 'p', long = "package", global = true)]
    packages: Vec<String>,

    /// Ignore the workspace's pinned rbmt version constraint.
    #[arg(
        short = 'i',
        long = "ignore-rbmt-version",
        global = true,
        conflicts_with = "install_rbmt_version"
    )]
    ignore_rbmt_version: bool,

    /// Automatically install the pinned cargo-rbmt version on mismatch, exits with code 79 on update.
    #[arg(
        short = 'I',
        long = "install-rbmt-version",
        global = true,
        env = "RBMT_INSTALL_RBMT_VERSION"
    )]
    install_rbmt_version: bool,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Check for public API changes.
    Api {
        /// Lockfile to use for dependencies. Defaults to the maximum declared lockfile.
        #[arg(long = "lockfile", alias = "lock-file", value_enum)]
        lockfile: Option<LockFile>,
        /// Git ref to use as baseline for semver comparison (tag, branch, or commit), exits with 2 if diff detected.
        #[arg(long)]
        baseline: Option<String>,
        /// Write API snapshot files.
        #[arg(long)]
        snapshot: bool,
        /// Do not print the current APIs to stdout.
        #[arg(long = "no-print", action = clap::ArgAction::SetFalse)]
        print: bool,
    },
    /// Format files using rustfmt with the nightly toolchain.
    Fmt {
        /// Check formatting without modifying files.
        #[arg(long)]
        check: bool,
    },
    /// Run the linter (clippy) for workspace and all crates.
    Lint {
        /// Lockfile to use for dependencies. Defaults to the maximum declared lockfile.
        #[arg(long = "lockfile", alias = "lock-file", value_enum)]
        lockfile: Option<LockFile>,
    },
    /// Build documentation at rust-bitcoin standards.
    Docs {
        /// Lockfile to use for dependencies. Defaults to the maximum declared lockfile.
        #[arg(long = "lockfile", alias = "lock-file", value_enum)]
        lockfile: Option<LockFile>,
        /// Build with stable toolchain instead of nightly and skip docs.rs validation.
        #[arg(long)]
        no_docsrs: bool,
        /// Open documentation in browser after building.
        #[arg(long)]
        open: bool,
    },
    /// Run tests with specified toolchain.
    Test {
        /// Lockfile to use for dependencies. Defaults to the minimum declared lockfile.
        #[arg(long = "lockfile", alias = "lock-file", value_enum)]
        lockfile: Option<LockFile>,
        /// Toolchain to use: stable, nightly, or msrv. Defaults to the oldest configured.
        #[arg(long, value_enum)]
        toolchain: Option<Toolchain>,
        /// Test every commit between the given baseline ref and HEAD to verify bisectability.
        #[arg(long)]
        baseline: Option<String>,
        /// Cargo arguments (everything after `--`).
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        cargo_args: Vec<String>,
    },
    /// Run bitcoin core integration tests.
    Integration {
        /// Lockfile to use for the integration package. Defaults to the minimum declared lockfile.
        #[arg(long = "lockfile", alias = "lock-file", value_enum)]
        lockfile: Option<LockFile>,
    },
    /// Update dependency versions in lockfiles.
    Lock {
        /// Lockfile types to generate. Defaults to the workspace's configured lockfiles.
        #[arg(long, value_delimiter = ',')]
        lockfiles: Option<Vec<GeneratableLockFile>>,
    },
    /// Run arbitrary cargo commands with toolchain and lockfile management.
    Run {
        /// Lockfile to use for dependencies. Defaults to the maximum declared lockfile.
        #[arg(long = "lockfile", alias = "lock-file", value_enum)]
        lockfile: Option<LockFile>,
        /// Toolchain to use: stable, nightly, or msrv.
        #[arg(long, value_enum, default_value_t = Toolchain::Stable)]
        toolchain: Toolchain,
        /// Run the command on every commit between the given baseline ref and HEAD to ensure consistency.
        #[arg(long)]
        baseline: Option<String>,
        /// Cargo command and arguments (everything after `--`).
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    /// Run a command with the selected lockfile and toolchain.
    With {
        /// Lockfile to use for dependencies. Defaults to the maximum declared lockfile.
        #[arg(long = "lockfile", alias = "lock-file", value_enum)]
        lockfile: Option<LockFile>,
        /// Toolchain to use: stable, nightly, or msrv.
        #[arg(long, value_enum, default_value_t = Toolchain::Stable)]
        toolchain: Toolchain,
        /// Command and arguments to run (everything after `--`).
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    /// Run pre-release readiness checks.
    Prerelease {
        /// Git ref to use as baseline for version bump detection (tag, branch, or commit).
        /// When not given, runs checks on all packages.
        #[arg(long)]
        baseline: Option<String>,
    },
    /// Install and manage nightly, stable, and MSRV toolchains.
    Toolchains {
        /// Update the nightly toolchain version.
        #[arg(long)]
        update_nightly: bool,
        /// Update the stable toolchain version.
        #[arg(long)]
        update_stable: bool,
        /// Print the workspace MSRV and exit without installing any toolchains.
        #[arg(long)]
        msrv: bool,
        /// Print the nightly toolchain version and exit without installing any toolchains.
        #[arg(long)]
        nightly: bool,
        /// Print the stable toolchain version and exit without installing any toolchains.
        #[arg(long)]
        stable: bool,
        /// Force fresh toolchain installs, maay help fix missing components.
        #[arg(long)]
        force: bool,
    },
    /// Install tools pinned in [workspace.metadata.rbmt.tools] and manage the cargo-rbmt version.
    Tools {
        /// Install each tool at its latest version, update pins, and sync the cargo-rbmt version.
        #[arg(long)]
        update: bool,
        /// Only operate on these tools (default: all tools).
        tools: Vec<String>,
    },
    /// Print version and build information.
    Version,
    /// Show internal workspace packages in release order (deepest dependency chain first).
    Tree {
        /// Git ref to use as baseline; only show packages with changes since this ref (tag, branch, or commit).
        #[arg(long)]
        baseline: Option<String>,
    },
}

#[allow(clippy::too_many_lines)]
fn main() {
    // Cargo automatically adds the subcommand name as an extra argument.
    // `cargo rbmt test` becomes `cargo-rbmt rbmt test`, so filter it out.
    let args = std::env::args()
        .enumerate()
        .filter(|(i, arg)| !(*i == 1 && arg == "rbmt"))
        .map(|(_, arg)| arg);
    let cli = Cli::parse_from(args);
    let sh = Shell::new().unwrap();

    // Check version requirement early before running any commands.
    if !cli.ignore_rbmt_version {
        match version::check(&sh, cli.install_rbmt_version) {
            Ok(version::VersionOutcome::Ok) => {}
            Ok(version::VersionOutcome::Installed) =>
                process::exit(version::AUTO_INSTALL_EXIT_CODE),
            Err(e) => {
                eprintln!("Error: {e}");
                process::exit(1);
            }
        }
    }

    match cli.command {
        Commands::Version => println!("cargo-rbmt {}", env!("RBMT_BUILD_VERSION")),
        Commands::Api { lockfile, baseline, snapshot, print } =>
            match api::run(&sh, lockfile, &cli.packages, baseline.as_deref(), snapshot, print) {
                Ok(api::ApiOutcome::Success) => {}
                Ok(api::ApiOutcome::DiffDetected(e)) => {
                    eprintln!("{}", e);
                    process::exit(2);
                }
                Ok(api::ApiOutcome::PrivateDepLeak(msg)) => {
                    eprintln!("{}", msg);
                    process::exit(3);
                }
                Err(e) => {
                    eprintln!("Error running API check: {}", e);
                    process::exit(1);
                }
            },
        Commands::Fmt { check } =>
            if let Err(e) = fmt::run(&sh, check, &cli.packages) {
                eprintln!("Error running fmt task: {}", e);
                process::exit(1);
            },
        Commands::Lint { lockfile } =>
            if let Err(e) = lint::run(&sh, lockfile, &cli.packages) {
                eprintln!("Error running lint task: {}", e);
                process::exit(1);
            },
        Commands::Docs { lockfile, no_docsrs, open } => {
            let mode = if no_docsrs { docs::DocsMode::Docs } else { docs::DocsMode::DocsRs };
            if let Err(e) = docs::run(&sh, lockfile, &cli.packages, mode, open) {
                eprintln!("Error building docs: {}", e);
                process::exit(1);
            }
        }
        Commands::Test { lockfile, toolchain, baseline, cargo_args } =>
            if let Err(e) =
                test::run(&sh, lockfile, toolchain, baseline.as_deref(), &cli.packages, &cargo_args)
            {
                eprintln!("Error running tests: {}", e);
                process::exit(1);
            },
        Commands::Integration { lockfile } =>
            if let Err(e) = integration::run(&sh, lockfile, &cli.packages) {
                eprintln!("Error running integration tests: {}", e);
                process::exit(1);
            },
        Commands::Lock { lockfiles } =>
            if let Err(e) = lock::run(&sh, lockfiles.as_ref()) {
                eprintln!("Error updating lockfiles: {}", e);
                process::exit(1);
            },
        Commands::Run { lockfile, toolchain, baseline, args } =>
            if let Err(e) =
                run::run(&sh, lockfile, toolchain, baseline.as_deref(), &cli.packages, &args)
            {
                eprintln!("Error running cargo command: {}", e);
                process::exit(1);
            },
        Commands::With { lockfile, toolchain, args } =>
            match with::run(&sh, lockfile, toolchain, &args) {
                Ok(code) => process::exit(code),
                Err(e) => {
                    eprintln!("Error running command: {}", e);
                    process::exit(1);
                }
            },
        Commands::Prerelease { baseline } =>
            if let Err(e) = prerelease::run(&sh, &cli.packages, baseline.as_deref()) {
                eprintln!("Error running pre-release checks: {}", e);
                process::exit(1);
            },
        Commands::Toolchains { update_nightly, update_stable, msrv, nightly, stable, force } =>
            if let Err(e) =
                toolchains::run(&sh, update_nightly, update_stable, msrv, nightly, stable, force)
            {
                eprintln!("Error setting up toolchains: {}", e);
                process::exit(1);
            },
        Commands::Tools { update, tools } =>
            if let Err(e) = tools::run(&sh, update, &tools) {
                eprintln!("Error managing tools: {}", e);
                process::exit(1);
            },
        Commands::Tree { baseline } =>
            if let Err(e) = tree::run(&sh, &cli.packages, baseline.as_deref()) {
                eprintln!("Error generating dependency tree: {}", e);
                process::exit(1);
            },
    }
}
