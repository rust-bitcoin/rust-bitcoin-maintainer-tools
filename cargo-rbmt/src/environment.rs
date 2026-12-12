// SPDX-License-Identifier: MIT AND Apache-2.0

use std::collections::HashMap;
use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::{env, fs};

use xshell::{Cmd, Shell};

/// Environment variable to control output verbosity.
const LOG_LEVEL_ENV_VAR: &str = "RBMT_LOG_LEVEL";
/// Progress message output symbols (flair).
pub const PROGRESS_SYMBOLS: &[&str] = &["b", "B", "$", "#"];
/// Cargo metadata `target.kind` values for library targets, regardless of
/// crate-type. `cargo rustdoc --lib` works on all of these.
pub const LIB_KINDS: &[&str] = &["lib", "rlib", "dylib", "cdylib", "staticlib", "proc-macro"];

/// Null-byte record delimiter used by `git ls-files -z`.
const GIT_LS_FILES_DELIM: char = '\0';

/// Controls how much output is shown during command execution.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutputMode {
    /// Show all output from commands (default).
    Verbose,
    /// Suppress tool stderr, but show progress for interactive use.
    Progress,
    /// Suppress all stderr.
    Quiet,
}

impl OutputMode {
    /// Determine output mode from `RBMT_LOG_LEVEL` environment variable.
    pub fn from_env() -> Self {
        match env::var(LOG_LEVEL_ENV_VAR).as_deref() {
            Ok("progress") => Self::Progress,
            Ok("quiet") => Self::Quiet,
            _ => Self::Verbose,
        }
    }

    /// Print a progress message respecting terminal state.
    pub(crate) fn print_progress(self, msg: &str) {
        use std::io::IsTerminal;

        match self {
            Self::Verbose => eprintln!("{msg}"),
            Self::Progress => {
                // Show a symbol based on message hash.
                let hash = msg
                    .as_bytes()
                    .iter()
                    .fold(0usize, |acc, &b| acc.wrapping_mul(31).wrapping_add(b as usize));
                let symbol = PROGRESS_SYMBOLS[hash % PROGRESS_SYMBOLS.len()];

                if std::io::stderr().is_terminal() {
                    // Disable line wrapping to prevent long messages from
                    // wrapping and breaking carriage return. Use carriage
                    // return to overwrite the same line, and ANSI escape
                    // to clear to EOL.
                    eprint!("\x1b[?7l\r[{}] {}\x1b[K", symbol, msg);
                } else {
                    // Non-terminal (CI / pipe): plain output, no escapes.
                    eprintln!("[{symbol}] {msg}");
                }
            }
            Self::Quiet => {}
        }
    }
}

/// Extension trait for commands with conditional output.
pub trait CmdExt {
    /// If running in `progress` or `quiet` mode, capture output and display on failure
    /// for easier diagnoses for the caller.
    fn run_with_capture(&mut self) -> Result<(), Box<dyn std::error::Error>>;
}

impl CmdExt for Cmd<'_> {
    fn run_with_capture(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        // In verbose mode, just run the command normally.
        if matches!(OutputMode::from_env(), OutputMode::Verbose) {
            return Ok(self.run()?);
        }

        // In quiet/progress modes, capture output and only show on failure.
        self.set_ignore_status(true);
        // Recover any previously ignored stderr for debugging.
        self.set_ignore_stderr(false);

        let output = self.output()?;

        // Show output on failure.
        if !output.status.success() {
            eprint!("{}", String::from_utf8(output.stderr)?);
            print!("{}", String::from_utf8(output.stdout)?);
            return Err(format!("Command failed: {}", output.status).into());
        }

        Ok(())
    }
}

/// Guard that clears the progress line on stderr when dropped if in Progress mode.
pub struct ProgressGuard {
    disabled: bool,
}

impl ProgressGuard {
    /// Create a new guard that will clear the progress line on drop if in Progress mode.
    pub fn new() -> Self { Self { disabled: false } }

    /// Disable the guard, clearing the progress line.
    ///
    /// Useful when handling newlines externally, like when printing a summary on stdout.
    pub fn disable(&mut self) {
        self.disabled = true;
        if OutputMode::from_env() == OutputMode::Progress {
            // Re-enable line wrapping on real terminals to clean up progress output.
            // On non-terminals (CI / pipes) there's nothing to clean up.
            if std::io::stderr().is_terminal() {
                eprintln!("\x1b[?7h");
            }
        }
    }
}

impl Default for ProgressGuard {
    fn default() -> Self { Self::new() }
}

impl Drop for ProgressGuard {
    fn drop(&mut self) {
        if !self.disabled {
            self.disable();
        }
    }
}

/// A workspace package as reported by `cargo metadata`.
#[derive(Clone, Debug)]
pub struct Package {
    /// The package name from the manifest.
    pub name: String,
    /// The directory path where the package is located.
    pub dir: PathBuf,
    /// The unique package identifier.
    pub id: String,
    /// Names of the package's direct, non-dev (normal and build), external and internal
    /// dependencies.
    pub deps: Vec<String>,
    /// Map from Cargo.toml dependency alias (rename) to actual package name.
    /// Only populated for dependencies using `package = "..."`. Key is the alias,
    /// value is the actual crate name from the registry.
    pub dep_aliases: HashMap<String, String>,
    /// Features defined in the package's `[features]` table, excluding `"default"`
    /// since it cannot be passed directly to `--features`. Optional dependencies
    /// appear as implicit features.
    pub features: Vec<String>,
    /// Whether the package can be published (`false` if the manifest sets `publish = false`).
    pub publish: bool,
    /// Whether the package has a library target.
    pub library: bool,
}

/// Wrap commands to respect rbmt output mode.
#[macro_export]
macro_rules! rbmt_cmd {
    ($sh:expr, $($arg:tt)*) => {{
        let mut cmd = xshell::cmd!($sh, $($arg)*);
        match $crate::environment::OutputMode::from_env() {
            $crate::environment::OutputMode::Verbose => {},
            $crate::environment::OutputMode::Progress | $crate::environment::OutputMode::Quiet => {
                // Do not print command and eat stderr.
                cmd = cmd.quiet().ignore_stderr();
            }
        }
        cmd
    }};
}

/// Create a cargo command with rbmt standards.
///
/// Forces use of a lockfile. Use [`rbmt_cmd!`] directly
/// not using one for some reason.
pub fn cargo_cmd(sh: &Shell) -> Cmd<'_> {
    let mut cmd = rbmt_cmd!(sh, "cargo --locked");
    // Force colors in interactive mode since the captured
    // output sometimes confuses cargo from enabling colors
    // automatically.
    if matches!(OutputMode::from_env(), OutputMode::Progress) {
        cmd = cmd.arg("--color=always");
    }
    cmd
}

/// Progress output macro that respects [`OutputMode`] settings.
///
/// Wraps eprintln! so that the underlying macro's vararg handling is exposed.
#[macro_export]
macro_rules! rbmt_eprintln {
    ($($arg:tt)*) => {
        $crate::environment::OutputMode::from_env()
            .print_progress(&format!($($arg)*));
    };
}

/// Get list of package names and their directories in the workspace using cargo metadata.
/// Returns tuples of (`package_name`, `directory_path`) to support various workspace layouts including nested crates.
///
/// # Arguments
///
/// * `package_filter` - Optional filter for specific package names. If empty, returns all packages.
///
/// # Errors
///
/// Returns an error if any requested package name doesn't exist in the workspace.
pub fn get_workspace_packages(
    sh: &Shell,
    package_filter: &[String],
) -> Result<Vec<Package>, Box<dyn std::error::Error>> {
    let metadata = rbmt_cmd!(sh, "cargo metadata --no-deps --format-version 1").read()?;
    let json: serde_json::Value = serde_json::from_str(&metadata)?;

    let all_packages: Vec<Package> = json["packages"]
        .as_array()
        .ok_or("Missing 'packages' field in cargo metadata")?
        .iter()
        .filter_map(|package| {
            // Malformed entries are silently skipped.
            let manifest_path = PathBuf::from(package["manifest_path"].as_str()?);
            // Metadata lists one entry per (dependency, kind, target)
            // combination, so the same crate can appear multiple times; sort
            // and dedup for deterministic output. Dev-dependencies are excluded.
            let mut deps: Vec<String> = package["dependencies"]
                .as_array()?
                .iter()
                .filter(|d| d["kind"].as_str() != Some("dev"))
                .filter_map(|d| d["name"].as_str().map(String::from))
                .collect();
            deps.sort();
            deps.dedup();

            // Collect dependency aliases, rename to actual package name.
            let dep_aliases: HashMap<String, String> = package["dependencies"]
                .as_array()?
                .iter()
                .filter_map(|d| {
                    // Only collect renamed dependencies.
                    let alias = d["rename"].as_str()?;
                    let name = d["name"].as_str().expect("cargo metadata: name is always present");
                    Some((alias.to_string(), name.to_string()))
                })
                .collect();
            // Includes implicit features cargo synthesizes for optional dependencies,
            // `default` is excluded.
            let features: Vec<String> = package["features"]
                .as_object()?
                .keys()
                .filter(|k| *k != "default")
                .cloned()
                .collect();

            // Defaults to `false` if the target list is missing or malformed.
            let library = package["targets"].as_array().is_some_and(|targets| {
                targets.iter().any(|target| {
                    target["kind"].as_array().is_some_and(|kinds| {
                        kinds.iter().any(|kind| LIB_KINDS.contains(&kind.as_str().unwrap_or("")))
                    })
                })
            });

            Some(Package {
                name: package["name"].as_str()?.to_string(),
                dir: manifest_path.parent()?.to_path_buf(),
                id: package["id"].as_str()?.to_string(),
                deps,
                dep_aliases,
                features,
                // `publish = false` in a manifest is an empty array in metadata;
                // a missing field or a list of registries both mean publishable.
                publish: package["publish"].as_array() != Some(&vec![]),
                library,
            })
        })
        .collect();

    // If no package filter specified, return all packages.
    if package_filter.is_empty() {
        return Ok(all_packages);
    }

    // Resolve each requested string to a canonical manifest name,
    // falling back to directory basename matching if no manifest name matches.
    let mut resolved_names: Vec<String> = Vec::new();
    let mut errors: Vec<String> = Vec::new();

    for requested in package_filter {
        // Exact manifest name match.
        if all_packages.iter().any(|pkg| &pkg.name == requested) {
            resolved_names.push(requested.clone());
            continue;
        }

        // Fall back to directory basename match.
        let dir_matches: Vec<&Package> = all_packages
            .iter()
            .filter(|pkg| {
                pkg.dir.file_name().and_then(|n| n.to_str()).is_some_and(|n| n == requested)
            })
            .collect();

        match dir_matches.len() {
            0 => {
                errors.push(format!("Package not found in workspace: '{}'", requested));
            }
            1 => {
                resolved_names.push(dir_matches[0].name.clone());
            }
            _ => {
                errors.push(format!(
                    "Ambiguous package '{}': use the manifest name to disambiguate.",
                    requested
                ));
            }
        }
    }

    if !errors.is_empty() {
        let mut error_msg = errors.join("\n\n");

        error_msg.push_str("\n\nAvailable packages (manifest name / directory):");
        for pkg in &all_packages {
            error_msg.push_str(&format!("\n  - {} ({})", pkg.name, pkg.dir.display()));
        }

        return Err(error_msg.into());
    }

    // Filter to only resolved packages.
    let package_info: Vec<Package> = all_packages
        .into_iter()
        .filter(|pkg| resolved_names.iter().any(|r| r == &pkg.name))
        .collect();

    Ok(package_info)
}

/// Get the workspace root directory from metadata.
///
/// This is the directory containing the top-level `Cargo.toml`. It is the
/// authoritative location for workspace-level files, regardless of where
/// the shell's current directory happens to be.
///
/// For single-package repositories with no explicit `[workspace]` table, Cargo
/// creates an implicit workspace and `workspace_root` resolves to the package
/// directory itself. This is also the behavior of subpackages which are excluded
/// from a workspace or not in a workspace at all.
pub fn get_workspace_root(sh: &Shell) -> Result<PathBuf, Box<dyn std::error::Error>> {
    let metadata = rbmt_cmd!(sh, "cargo metadata --no-deps --format-version 1").read()?;
    let json: serde_json::Value = serde_json::from_str(&metadata)?;
    let root = json["workspace_root"].as_str().ok_or("Missing workspace_root in cargo metadata")?;
    Ok(PathBuf::from(root))
}

/// Find every independent workspace root below `workspace_root`.
///
/// Uses `git ls-files` to find tracked manifest `Cargo.toml` files and checks
/// each with `cargo metadata` to determine whether it is an independent
/// workspace root (i.e. its workspace root is itself, not an ancestor).
pub(crate) fn get_sub_workspace_dirs(sh: &Shell, workspace_root: &Path) -> Vec<PathBuf> {
    let _dir = sh.push_dir(workspace_root);
    let Ok(output) = rbmt_cmd!(sh, "git ls-files --cached -z -- .").read() else {
        return Vec::new();
    };

    let mut dirs = Vec::new();
    for path in output.split_terminator(GIT_LS_FILES_DELIM) {
        let Some(sub_dir) = path.strip_suffix("/Cargo.toml") else { continue };
        let dir = workspace_root.join(sub_dir);
        let _dir = sh.push_dir(&dir);
        if let Ok(root) = get_workspace_root(sh) {
            if root == dir {
                dirs.push(dir);
            }
        }
    }
    dirs
}

/// Get the cargo target directory from metadata.
///
/// This respects `CARGO_TARGET_DIR`, .cargo/config.toml, and other cargo
/// target directory configuration.
pub fn get_target_dir(sh: &Shell) -> Result<PathBuf, Box<dyn std::error::Error>> {
    let metadata = rbmt_cmd!(sh, "cargo metadata --no-deps --format-version 1").read()?;
    let json: serde_json::Value = serde_json::from_str(&metadata)?;
    let target_dir =
        json["target_directory"].as_str().ok_or("Missing target_directory in cargo metadata")?;
    Ok(PathBuf::from(target_dir))
}

/// A minimal representation of a package manifest (`Cargo.toml`).
///
/// Only fields not available via `cargo metadata` are included here. Prefer
/// `cargo metadata` for all other package information since it is the stable,
/// supported interface for querying package data.
pub struct Manifest {
    /// The `exclude` field from `[package]`, listing paths excluded from publishing.
    pub exclude: Vec<String>,
}

impl Manifest {
    /// Read and parse the `Cargo.toml` in the given package directory.
    pub fn read(package_dir: &Path) -> Result<Self, Box<dyn std::error::Error>> {
        #[derive(serde::Deserialize)]
        struct CargoToml {
            package: CargoPackage,
        }

        #[derive(serde::Deserialize)]
        struct CargoPackage {
            #[serde(default)]
            exclude: Vec<String>,
        }

        let contents = fs::read_to_string(package_dir.join("Cargo.toml"))?;
        let cargo_toml: CargoToml = toml::from_str(&contents)?;

        Ok(Self { exclude: cargo_toml.package.exclude })
    }
}

/// A minimal representation of a `Cargo.toml` for deserializing `[package.metadata.rbmt]`.
///
/// `T` is the type of the `[package.metadata.rbmt]` table. Each subcommand module defines its
/// own `T` containing only the fields it needs.
///
/// ```ignore
/// #[derive(serde::Deserialize, Default)]
/// struct RbmtTable {
///     #[serde(default)]
///     lint: LintConfig,
/// }
///
/// let path = package_dir.join("Cargo.toml");
/// let contents = fs::read_to_string(&path)?;
/// let config = toml::from_str::<PackageManifest<RbmtTable>>(&contents)?
///     .package.metadata.rbmt.lint;
/// ```
#[derive(serde::Deserialize, Default)]
pub(crate) struct PackageManifest<T: Default> {
    #[serde(default)]
    pub(crate) package: PackageTable<T>,
}

/// A minimal representation of a `Cargo.toml` for deserializing both
/// `[workspace.metadata.rbmt]` and `[package.metadata.rbmt]` simultaneously.
///
/// Used when a module needs to prefer the workspace namespace and fall back to
/// the package namespace, as with `[workspace.metadata.rbmt.tools]`.
///
/// ```ignore
/// let contents = fs::read_to_string(&path)?;
/// let toml = toml::from_str::<WorkspaceManifest<RbmtTable>>(&contents)?;
/// let config = toml.workspace.metadata.rbmt.tools
///     .or(toml.package.metadata.rbmt.tools);
/// ```
#[derive(serde::Deserialize, Default)]
pub(crate) struct WorkspaceManifest<T: Default> {
    #[serde(default)]
    pub(crate) workspace: WorkspaceTable<T>,
    #[serde(default)]
    pub(crate) package: PackageTable<T>,
}

/// The `[workspace]` table of a `Cargo.toml`, generic over the `[workspace.metadata.rbmt]` type.
#[derive(serde::Deserialize, Default)]
pub(crate) struct WorkspaceTable<T: Default> {
    #[serde(default)]
    pub(crate) metadata: MetadataTable<T>,
}

/// The `[package]` table of a `Cargo.toml`, generic over the `[package.metadata.rbmt]` type.
#[derive(serde::Deserialize, Default)]
pub(crate) struct PackageTable<T: Default> {
    #[serde(default)]
    pub(crate) metadata: MetadataTable<T>,
}

/// The `[*.metadata]` table of a `Cargo.toml`, generic over the `[*.metadata.rbmt]` type.
#[derive(serde::Deserialize, Default)]
pub(crate) struct MetadataTable<T: Default> {
    #[serde(default)]
    pub(crate) rbmt: T,
}
