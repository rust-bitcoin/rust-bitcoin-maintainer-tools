// SPDX-License-Identifier: MIT AND Apache-2.0

//! Management of pinned external cargo tools and the cargo-rbmt version itself.
//!
//! Cargo currently has no native mechanism for pinning the versions of tools
//! installed via `cargo install`. The `Cargo.lock` file only covers
//! dependencies of packages in the current workspace, not standalone binaries.
//!
//! ## Configuration
//!
//! Tool versions are stored in the root `Cargo.toml`. The preferred location is
//! `[workspace.metadata.rbmt.tools]`, which works for multi-crate workspaces
//! and single-package repos with an explicit `[workspace]` table.
//!
//! ```toml
//! [workspace.metadata.rbmt.tools]
//! cargo-semver-checks = "0.46.0"
//! ```
//!
//! For single-package repos with no explicit `[workspace]` table,
//! `[package.metadata.rbmt.tools]` is used as a fallback.
//!
//! ## cargo-rbmt version pin
//!
//! In addition to external tools, this module also manages the pinned version
//! of cargo-rbmt itself via `[workspace.metadata.rbmt.version]` (or the
//! package-level fallback). When no filter is given, or when `cargo-rbmt` is
//! explicitly named in the filter, the `tools` subcommand will install or
//! update cargo-rbmt alongside the external tools.
//!
//! ```toml
//! [workspace.metadata]
//! rbmt.version = "0.5.3"
//! rbmt.tools = { zizmor = "1.23.1" }
//! ```

use std::collections::{BTreeMap, BTreeSet};

use xshell::Shell;

use crate::environment::{
    get_sub_workspace_dirs, get_workspace_root, CmdExt, ProgressGuard, WorkspaceManifest,
};

/// Filter name to include the cargo-rbmt version pin in a `tools` operation.
pub const RBMT_NAME: &str = "cargo-rbmt";

/// Where the tool pins were found in the root `Cargo.toml`.
///
/// `[workspace.metadata.rbmt.tools]` is preferred and works for both
/// multi-crate workspaces and single-package repos that have an explicit
/// `[workspace]` table. `[package.metadata.rbmt.tools]` is the fallback for
/// single-package repos with no explicit `[workspace]` table.
#[derive(Default)]
enum ToolsLocation {
    #[default]
    Workspace,
    Package,
}

/// The pinned tool versions, where they were found, and the rbmt version pin.
///
/// Defaults to an empty tools map, `Workspace` location, and `None` rbmt
/// version — suitable for bootstrapping when nothing is configured yet.
#[derive(Default)]
struct DeclaredTools {
    map: BTreeMap<String, String>,
    location: ToolsLocation,
    /// The pinned cargo-rbmt version if set.
    rbmt_version: Option<String>,
}

#[derive(serde::Deserialize, Default)]
struct RbmtTable {
    tools: Option<BTreeMap<String, String>>,
    version: Option<String>,
}

/// Read tool pins and the rbmt version pin from the root `Cargo.toml`.
///
/// Tries `[workspace.metadata.rbmt]` first, then falls back to
/// `[package.metadata.rbmt]`. Returns default-empty `DeclaredTools` if neither is
/// present, so callers can still bootstrap an `rbmt.version` pin.
fn read_tools(sh: &Shell) -> Result<DeclaredTools, Box<dyn std::error::Error>> {
    let root = get_workspace_root(sh)?;
    let contents = std::fs::read_to_string(root.join("Cargo.toml"))?;
    let cargo_toml = toml::from_str::<WorkspaceManifest<RbmtTable>>(&contents)?;

    if let Some(map) = cargo_toml.workspace.metadata.rbmt.tools {
        return Ok(DeclaredTools {
            map,
            location: ToolsLocation::Workspace,
            rbmt_version: cargo_toml.workspace.metadata.rbmt.version,
        });
    }
    if cargo_toml.workspace.metadata.rbmt.version.is_some() {
        return Ok(DeclaredTools {
            map: BTreeMap::new(),
            location: ToolsLocation::Workspace,
            rbmt_version: cargo_toml.workspace.metadata.rbmt.version,
        });
    }

    if let Some(map) = cargo_toml.package.metadata.rbmt.tools {
        return Ok(DeclaredTools {
            map,
            location: ToolsLocation::Package,
            rbmt_version: cargo_toml.package.metadata.rbmt.version,
        });
    }
    if cargo_toml.package.metadata.rbmt.version.is_some() {
        return Ok(DeclaredTools {
            map: BTreeMap::new(),
            location: ToolsLocation::Package,
            rbmt_version: cargo_toml.package.metadata.rbmt.version,
        });
    }

    Ok(DeclaredTools::default())
}

/// Write an updated version for a single tool into the appropriate metadata table.
fn write_tool_version(
    sh: &Shell,
    name: &str,
    version: &str,
    location: &ToolsLocation,
) -> Result<(), Box<dyn std::error::Error>> {
    let root = get_workspace_root(sh)?;
    let path = root.join("Cargo.toml");
    let contents = std::fs::read_to_string(&path)?;

    let mut doc: toml_edit::DocumentMut = contents.parse()?;
    let table = match location {
        ToolsLocation::Workspace => &mut doc["workspace"]["metadata"]["rbmt"]["tools"],
        ToolsLocation::Package => &mut doc["package"]["metadata"]["rbmt"]["tools"],
    };
    table[name] = toml_edit::value(version);
    std::fs::write(&path, doc.to_string())?;

    Ok(())
}

/// Write the pinned cargo-rbmt version to the appropriate metadata table.
fn write_rbmt_version(
    sh: &Shell,
    version: &str,
    location: &ToolsLocation,
) -> Result<(), Box<dyn std::error::Error>> {
    let root = get_workspace_root(sh)?;
    let path = root.join("Cargo.toml");
    let contents = std::fs::read_to_string(&path)?;

    let mut doc: toml_edit::DocumentMut = contents.parse()?;
    let table = match location {
        ToolsLocation::Workspace => &mut doc["workspace"]["metadata"]["rbmt"],
        ToolsLocation::Package => &mut doc["package"]["metadata"]["rbmt"],
    };
    table["version"] = toml_edit::value(version);
    std::fs::write(&path, doc.to_string())?;

    Ok(())
}

/// Read the installed version of a crate from `cargo install --list` output.
///
/// ```text
/// crate-name v1.2.3:
///     binary-name
/// ```
///
/// Returns `None` if the crate is not currently installed.
fn installed_version(
    sh: &Shell,
    crate_name: &str,
) -> Result<Option<String>, Box<dyn std::error::Error>> {
    let output = rbmt_cmd!(sh, "cargo install --list").read()?;

    let prefix = format!("{} v", crate_name);
    let version = output
        .lines()
        .find(|line| line.starts_with(&prefix))
        .and_then(|line| line.strip_prefix(&prefix))
        .and_then(|rest| rest.split([' ', ':']).next())
        .map(str::to_string);

    Ok(version)
}

/// Install a single tool at a pinned version using `cargo install`.
pub(crate) fn install_tool(
    sh: &Shell,
    name: &str,
    version: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    rbmt_eprintln!("Installing {}@{}", name, version);
    rbmt_cmd!(sh, "cargo install {name} --version {version} --locked").run_with_capture()?;
    Ok(())
}

/// Install a single tool at the latest version and return the resolved version.
fn install_tool_latest(sh: &Shell, name: &str) -> Result<String, Box<dyn std::error::Error>> {
    rbmt_eprintln!("Installing {} (latest)", name);
    rbmt_cmd!(sh, "cargo install {name} --locked").run_with_capture()?;

    installed_version(sh, name)?
        .ok_or_else(|| format!("{} not found in `cargo install --list` after install", name).into())
}

/// Install each tool at its pinned version.
fn install_tools(
    sh: &Shell,
    tools: &BTreeMap<String, String>,
) -> Result<(), Box<dyn std::error::Error>> {
    for (name, version) in tools {
        install_tool(sh, name, version)?;
    }
    Ok(())
}

/// Install each tool at its latest version and update the pins.
fn update_tools(
    sh: &Shell,
    tools: &BTreeMap<String, String>,
    location: &ToolsLocation,
) -> Result<(), Box<dyn std::error::Error>> {
    for (name, pinned_version) in tools {
        let latest = install_tool_latest(sh, name)?;
        if &latest == pinned_version {
            rbmt_eprintln!("{} is already at latest ({})", name, pinned_version);
        } else {
            rbmt_eprintln!("Updated {} {} -> {}", name, pinned_version, latest);
            write_tool_version(sh, name, &latest, location)?;
        }
    }
    Ok(())
}

/// A parsed `tools` command filter, what the user asked to operate on.
enum Selection {
    /// Operate on every declared tool plus the cargo-rbmt version pin.
    All,
    /// Operate on the named tools, plus the cargo-rbmt pin when requested.
    Named {
        /// Tool names to operate on.
        requested: BTreeSet<String>,
        /// Whether the cargo-rbmt itself is included.
        include_rbmt: bool,
    },
}

impl Selection {
    /// Parse the raw CLI filter into a selection.
    fn parse(filter: &[String]) -> Self {
        if filter.is_empty() {
            return Self::All;
        }
        Self::Named {
            requested: filter.iter().filter(|n| n.as_str() != RBMT_NAME).cloned().collect(),
            include_rbmt: filter.iter().any(|n| n == RBMT_NAME),
        }
    }

    /// Whether the cargo-rbmt version pin is part of the operation.
    fn include_rbmt(&self) -> bool {
        match self {
            Self::All => true,
            Self::Named { include_rbmt, .. } => *include_rbmt,
        }
    }

    /// The subset of `declared` this selection names, or all of it when `All`.
    fn select_tools(&self, declared: &BTreeMap<String, String>) -> BTreeMap<String, String> {
        match self {
            Self::All => declared.clone(),
            Self::Named { requested, .. } => declared
                .iter()
                .filter(|(name, _)| requested.contains(*name))
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
        }
    }

    /// Validate selected tools for a single workspace.
    fn validate_workspace(&self, tools: &DeclaredTools) -> Result<(), Box<dyn std::error::Error>> {
        self.validate_workspaces(std::iter::once(tools))
    }

    /// Validate against the union of tool names and cargo-rbmt declared across
    /// all discovered workspaces, erroring on any tool no workspace declares.
    fn validate_workspaces<'a>(
        &self,
        workspaces: impl IntoIterator<Item = &'a DeclaredTools>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let Self::Named { requested, include_rbmt } = self else {
            return Ok(());
        };

        // Gather all tools declared in every workspace.
        let declared: BTreeSet<&str> = workspaces
            .into_iter()
            .flat_map(|tools| {
                tools
                    .map
                    .keys()
                    .map(String::as_str)
                    .chain(tools.rbmt_version.is_some().then_some(RBMT_NAME))
            })
            .collect();

        // Find any unmatched selections.
        let unmatched_tools = requested
            .iter()
            .map(String::as_str)
            .chain(include_rbmt.then_some(RBMT_NAME))
            .filter(|name| !declared.contains(*name))
            .map(|n| format!("'{n}'"))
            .collect::<Vec<_>>()
            .join(", ");

        if !unmatched_tools.is_empty() {
            return Err(format!("no workspace declares: {}", unmatched_tools).into());
        }

        Ok(())
    }
}

/// Install and manage pinned tools and the cargo-rbmt version itself.
///
/// When `update` is false, each tool and cargo-rbmt are installed at their
/// pinned versions from the root workspace only. When `update` is true, the
/// root workspace and any sub-workspaces have tool versions updated in place.
///
/// The filter controls which items are operated on. When empty, everything is
/// included (all external tools plus cargo-rbmt). The special name
/// `cargo-rbmt` includes the rbmt version pin in the operation.
pub fn run(sh: &Shell, update: bool, filter: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let _progress = ProgressGuard::new();
    rbmt_eprintln!("Installing tools...");

    let selection = Selection::parse(filter);

    if !update {
        // Install tools in root workspace only, with strict validation.
        let tools = read_tools(sh)?;
        selection.validate_workspace(&tools)?;
        install_tools(sh, &selection.select_tools(&tools.map))?;
        if selection.include_rbmt() {
            if let Some(ref pin) = tools.rbmt_version {
                install_tool(sh, RBMT_NAME, pin)?;
            }
        }
        return Ok(());
    }

    // Read the tool configuration of every workspace root.
    let workspace_root = get_workspace_root(sh)?;
    let mut workspace_dirs = vec![workspace_root.clone()];
    workspace_dirs.extend(get_sub_workspace_dirs(sh, &workspace_root));
    let mut workspace_configs = Vec::new();
    for dir in &workspace_dirs {
        let _dir = sh.push_dir(dir);
        workspace_configs.push(((*dir).clone(), read_tools(sh)?));
    }
    selection.validate_workspaces(workspace_configs.iter().map(|(_, tools)| tools))?;
    // Update tools in each workspace.
    for (dir, tools) in &workspace_configs {
        let _dir = sh.push_dir(dir);
        update_tools(sh, &selection.select_tools(&tools.map), &tools.location)?;
        if selection.include_rbmt() {
            if let Some(ref pinned) = tools.rbmt_version {
                let latest = install_tool_latest(sh, RBMT_NAME)?;
                if pinned != &latest {
                    write_rbmt_version(sh, &latest, &tools.location)?;
                }
            }
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn declared(map: &[(&str, &str)], rbmt_version: Option<&str>) -> DeclaredTools {
        DeclaredTools {
            map: map.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
            location: ToolsLocation::Workspace,
            rbmt_version: rbmt_version.map(str::to_string),
        }
    }

    fn selection(filter: &[&str]) -> Selection {
        Selection::parse(&filter.iter().map(ToString::to_string).collect::<Vec<_>>())
    }

    #[test]
    fn validate_workspace_accepts_declared_tool() {
        let workspace = declared(&[("zizmor", "1.0.0")], None);
        assert!(selection(&["zizmor"]).validate_workspace(&workspace).is_ok());
    }

    #[test]
    fn validate_workspace_rejects_unknown_tool() {
        let workspace = declared(&[("zizmor", "1.0.0")], None);
        assert!(selection(&["zizmore"]).validate_workspace(&workspace).is_err());
    }

    #[test]
    fn validate_workspace_rejects_rbmt_when_undeclared() {
        let workspace = declared(&[("zizmor", "1.0.0")], None);
        assert!(selection(&[RBMT_NAME]).validate_workspace(&workspace).is_err());
    }

    #[test]
    fn validate_workspaces_accepts_tool_declared_in_any_workspace() {
        let a = declared(&[("zizmor", "1.0.0")], None);
        let b = declared(&[("cargo-audit", "1.0.0")], None);
        assert!(selection(&["zizmor"]).validate_workspaces(&[a, b]).is_ok());
    }

    #[test]
    fn validate_workspaces_rejects_tool_declared_in_no_workspace() {
        let a = declared(&[("zizmor", "1.0.0")], None);
        assert!(selection(&["zizmore"]).validate_workspaces(&[a]).is_err());
    }

    #[test]
    fn validate_workspaces_accepts_rbmt_from_any_workspace() {
        let a = declared(&[("zizmor", "1.0.0")], None);
        let b = declared(&[], Some("0.5.3"));
        assert!(selection(&["zizmor", RBMT_NAME]).validate_workspaces(&[a, b]).is_ok());
    }

    #[test]
    fn validate_workspaces_rejects_rbmt_when_undeclared() {
        let a = declared(&[("zizmor", "1.0.0")], None);
        assert!(selection(&[RBMT_NAME]).validate_workspaces(&[a]).is_err());
    }
}
