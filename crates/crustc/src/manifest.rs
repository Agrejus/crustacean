use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;

pub const DEFAULT_MANIFEST_FILE: &str = "crustacean.toml";

#[derive(Debug, Clone)]
pub struct ProjectManifest {
    pub manifest_path: PathBuf,
    #[allow(dead_code)]
    pub manifest_dir: PathBuf,
    pub project: ProjectConfig,
    pub build: BuildConfig,
    pub capabilities: CapabilityConfig,
    #[allow(dead_code)]
    pub packages: BTreeMap<String, PackageAlias>,
    pub targets: BTreeMap<BackendTarget, TargetConfig>,
    #[allow(dead_code)]
    pub interop: BTreeMap<String, InteropConfig>,
}

#[derive(Debug, Clone)]
pub struct ProjectConfig {
    pub name: String,
    pub version: String,
    pub entry: PathBuf,
    #[allow(dead_code)]
    pub source_roots: Vec<PathBuf>,
}

#[derive(Debug, Clone)]
pub struct BuildConfig {
    pub target: BackendTarget,
    pub out_dir: PathBuf,
}

#[derive(Debug, Clone, Default)]
pub struct CapabilityConfig {
    pub allow: Option<BTreeSet<Capability>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Capability {
    Async,
    File,
    Http,
    Time,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageAlias {
    pub kind: PackageAliasKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackageAliasKind {
    PortableAlias,
}

#[derive(Debug, Clone)]
pub struct TargetConfig {
    pub out_file: Option<String>,
    pub packages: BTreeMap<String, TargetPackageConfig>,
}

#[derive(Debug, Clone)]
pub struct TargetPackageConfig {
    pub package: String,
    pub version: Option<String>,
}

#[derive(Debug, Clone)]
pub struct InteropConfig {
    #[allow(dead_code)]
    pub mode: InteropMode,
    #[allow(dead_code)]
    pub symbol: Option<String>,
    #[allow(dead_code)]
    pub member: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InteropMode {
    Default,
    Module,
    Namespace,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BackendTarget {
    Cs,
    Go,
    Java,
    Js,
    Py,
    Ts,
}

impl ProjectManifest {
    pub fn load(path: &Path) -> Result<Self, String> {
        let manifest_path = path.to_path_buf();
        let manifest_dir = manifest_path.parent().unwrap_or(Path::new(".")).to_path_buf();
        let manifest_text = fs::read_to_string(path)
            .map_err(|error| format!("failed to read {}: {error}", path.display()))?;
        let raw: RawManifest = toml::from_str(&manifest_text)
            .map_err(|error| format!("failed to parse {}: {error}", path.display()))?;
        Self::from_raw(raw, manifest_path, manifest_dir)
    }

    fn from_raw(
        raw: RawManifest,
        manifest_path: PathBuf,
        manifest_dir: PathBuf,
    ) -> Result<Self, String> {
        let raw_project = raw
            .project
            .ok_or_else(|| format!("{} is missing a [project] section", manifest_path.display()))?;
        let raw_build = raw
            .build
            .ok_or_else(|| format!("{} is missing a [build] section", manifest_path.display()))?;

        let name = require_non_empty("project.name", raw_project.name)?;
        let version = raw_project
            .version
            .map(|value| require_non_empty("project.version", value))
            .transpose()?
            .unwrap_or_else(|| String::from("0.1.0"));
        let entry = resolve_relative_path(&manifest_dir, "project.entry", &raw_project.entry)?;
        if !entry.exists() {
            return Err(format!(
                "project.entry `{}` does not exist relative to {}",
                raw_project.entry,
                manifest_path.display()
            ));
        }

        let source_roots = raw_project
            .source_roots
            .unwrap_or_else(|| default_source_roots(&raw_project.entry))
            .into_iter()
            .map(|root| resolve_relative_path(&manifest_dir, "project.source_roots", &root))
            .collect::<Result<Vec<_>, _>>()?;
        if source_roots.is_empty() {
            return Err(String::from(
                "project.source_roots must contain at least one relative directory",
            ));
        }
        if !source_roots.iter().any(|root| entry.starts_with(root)) {
            return Err(format!(
                "project.entry `{}` must be located under one of project.source_roots",
                raw_project.entry
            ));
        }

        let target = BackendTarget::parse(&raw_build.target)?;
        let out_dir = resolve_relative_path(&manifest_dir, "build.out_dir", &raw_build.out_dir)?;

        let packages = raw
            .packages
            .unwrap_or_default()
            .into_iter()
            .map(|(alias, raw_alias)| {
                let alias_name = require_non_empty("packages.<alias>", alias)?;
                let kind = PackageAliasKind::parse(raw_alias.kind.as_deref().unwrap_or("portable-alias"))?;
                Ok((alias_name, PackageAlias { kind }))
            })
            .collect::<Result<BTreeMap<_, _>, String>>()?;

        let mut targets = BTreeMap::new();
        for (backend_name, raw_target) in raw.targets.unwrap_or_default() {
            let backend = BackendTarget::parse(&backend_name)?;
            let out_file = raw_target
                .out_file
                .map(|value| require_non_empty("targets.<backend>.out_file", value))
                .transpose()?;
            let mut target_packages = BTreeMap::new();
            for (alias, raw_package) in raw_target.packages.unwrap_or_default() {
                let alias_name = require_non_empty("targets.<backend>.packages.<alias>", alias)?;
                if !packages.contains_key(&alias_name) {
                    return Err(format!(
                        "targets.{}.packages.{} is defined but `packages.{}` is missing",
                        backend.as_str(),
                        alias_name,
                        alias_name
                    ));
                }
                let package = require_non_empty("targets.<backend>.packages.<alias>.package", raw_package.package)?;
                let version = raw_package
                    .version
                    .map(|value| require_non_empty("targets.<backend>.packages.<alias>.version", value))
                    .transpose()?;
                target_packages.insert(alias_name, TargetPackageConfig { package, version });
            }
            targets.insert(
                backend,
                TargetConfig {
                    out_file,
                    packages: target_packages,
                },
            );
        }

        if !packages.is_empty() {
            let selected_target = targets.get(&target).ok_or_else(|| {
                format!(
                    "build.target `{}` must define a [targets.{}] section when packages are declared",
                    target.as_str(),
                    target.as_str()
                )
            })?;
            for alias in packages.keys() {
                if !selected_target.packages.contains_key(alias) {
                    return Err(format!(
                        "package alias `{alias}` requires a mapping in [targets.{}.packages.{alias}]",
                        target.as_str()
                    ));
                }
            }
        }

        let interop = raw
            .interop
            .unwrap_or_default()
            .into_iter()
            .map(|(alias, raw_interop)| {
                let alias_name = require_non_empty("interop.<alias>", alias)?;
                if !packages.contains_key(&alias_name) {
                    return Err(format!(
                        "interop.{} is defined but `packages.{}` is missing",
                        alias_name, alias_name
                    ));
                }
                let mode = InteropMode::parse(&raw_interop.mode)?;
                let symbol = raw_interop
                    .symbol
                    .map(|value| require_non_empty("interop.<alias>.symbol", value))
                    .transpose()?;
                let member = raw_interop
                    .member
                    .map(|value| require_non_empty("interop.<alias>.member", value))
                    .transpose()?;
                Ok((
                    alias_name,
                    InteropConfig {
                        mode,
                        symbol,
                        member,
                    },
                ))
            })
            .collect::<Result<BTreeMap<_, _>, String>>()?;

        let capabilities = CapabilityConfig {
            allow: raw
                .capabilities
                .and_then(|config| config.allow)
                .map(|values| {
                    values
                        .into_iter()
                        .map(|value| Capability::parse(&value))
                        .collect::<Result<BTreeSet<_>, _>>()
                })
                .transpose()?,
        };

        Ok(Self {
            manifest_path,
            manifest_dir,
            project: ProjectConfig {
                name,
                version,
                entry,
                source_roots,
            },
            build: BuildConfig { target, out_dir },
            capabilities,
            packages,
            targets,
            interop,
        })
    }

    pub fn selected_target(&self) -> BackendTarget {
        self.build.target
    }

    pub fn entry_path(&self) -> &Path {
        &self.project.entry
    }

    pub fn out_dir_path(&self) -> &Path {
        &self.build.out_dir
    }

    pub fn selected_target_config(&self) -> Option<&TargetConfig> {
        self.targets.get(&self.build.target)
    }

    pub fn output_file_name(&self) -> String {
        if let Some(out_file) = self
            .selected_target_config()
            .and_then(|config| config.out_file.as_ref())
        {
            return out_file.clone();
        }

        match self.build.target {
            BackendTarget::Java => String::from("CrustModule.java"),
            _ => format!(
                "{}.{}",
                sanitize_file_stem(&self.project.name),
                self.build.target.file_extension()
            ),
        }
    }

    pub fn package_dependencies(&self) -> Result<BTreeMap<String, String>, String> {
        let mut dependencies = BTreeMap::new();
        let Some(target) = self.selected_target_config() else {
            return Ok(dependencies);
        };

        for (alias, mapping) in &target.packages {
            let version = mapping
                .version
                .clone()
                .unwrap_or_else(|| String::from("*"));
            if let Some(existing) = dependencies.insert(mapping.package.clone(), version.clone()) {
                if existing != version {
                    return Err(format!(
                        "package alias `{alias}` maps to `{}` with version `{version}`, which conflicts with version `{existing}` already selected for that package",
                        mapping.package
                    ));
                }
            }
        }

        Ok(dependencies)
    }
}

impl Capability {
    pub fn parse(value: &str) -> Result<Self, String> {
        match value.trim() {
            "async" => Ok(Self::Async),
            "file" => Ok(Self::File),
            "http" => Ok(Self::Http),
            "time" => Ok(Self::Time),
            other => Err(format!(
                "unsupported capability `{other}`; expected one of async, file, http, time"
            )),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Async => "async",
            Self::File => "file",
            Self::Http => "http",
            Self::Time => "time",
        }
    }
}

impl PackageAliasKind {
    fn parse(value: &str) -> Result<Self, String> {
        match value.trim() {
            "portable-alias" => Ok(Self::PortableAlias),
            other => Err(format!(
                "unsupported package kind `{other}`; expected `portable-alias`"
            )),
        }
    }
}

impl InteropMode {
    fn parse(value: &str) -> Result<Self, String> {
        match value.trim() {
            "default" => Ok(Self::Default),
            "module" => Ok(Self::Module),
            "namespace" => Ok(Self::Namespace),
            other => Err(format!(
                "unsupported interop mode `{other}`; expected one of default, module, namespace"
            )),
        }
    }
}

impl BackendTarget {
    pub fn parse(value: &str) -> Result<Self, String> {
        match value.trim() {
            "cs" => Ok(Self::Cs),
            "go" => Ok(Self::Go),
            "java" => Ok(Self::Java),
            "js" => Ok(Self::Js),
            "py" => Ok(Self::Py),
            "ts" => Ok(Self::Ts),
            other => Err(format!(
                "unsupported build.target `{other}`; expected one of cs, go, java, js, py, ts"
            )),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Cs => "cs",
            Self::Go => "go",
            Self::Java => "java",
            Self::Js => "js",
            Self::Py => "py",
            Self::Ts => "ts",
        }
    }

    pub fn file_extension(self) -> &'static str {
        match self {
            Self::Cs => "cs",
            Self::Go => "go",
            Self::Java => "java",
            Self::Js => "js",
            Self::Py => "py",
            Self::Ts => "ts",
        }
    }
}

#[derive(Debug, Deserialize)]
struct RawManifest {
    project: Option<RawProjectConfig>,
    build: Option<RawBuildConfig>,
    capabilities: Option<RawCapabilityConfig>,
    packages: Option<BTreeMap<String, RawPackageAlias>>,
    targets: Option<BTreeMap<String, RawTargetConfig>>,
    interop: Option<BTreeMap<String, RawInteropConfig>>,
}

#[derive(Debug, Deserialize)]
struct RawProjectConfig {
    name: String,
    version: Option<String>,
    entry: String,
    source_roots: Option<Vec<String>>,
}

#[derive(Debug, Deserialize)]
struct RawBuildConfig {
    target: String,
    out_dir: String,
}

#[derive(Debug, Deserialize)]
struct RawCapabilityConfig {
    allow: Option<Vec<String>>,
}

#[derive(Debug, Deserialize)]
struct RawPackageAlias {
    kind: Option<String>,
}

#[derive(Debug, Deserialize)]
struct RawTargetConfig {
    out_file: Option<String>,
    packages: Option<BTreeMap<String, RawTargetPackageConfig>>,
}

#[derive(Debug, Deserialize)]
struct RawTargetPackageConfig {
    package: String,
    version: Option<String>,
}

#[derive(Debug, Deserialize)]
struct RawInteropConfig {
    mode: String,
    symbol: Option<String>,
    member: Option<String>,
}

fn require_non_empty(label: &str, value: String) -> Result<String, String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        Err(format!("{label} must not be empty"))
    } else {
        Ok(trimmed.to_string())
    }
}

fn resolve_relative_path(base_dir: &Path, label: &str, raw: &str) -> Result<PathBuf, String> {
    if raw.trim().is_empty() {
        return Err(format!("{label} must not be empty"));
    }

    let path = PathBuf::from(raw);
    if path.is_absolute() {
        return Err(format!(
            "{label} must be relative to the manifest directory, but `{raw}` is absolute"
        ));
    }

    Ok(base_dir.join(path))
}

fn default_source_roots(entry: &str) -> Vec<String> {
    let entry_path = Path::new(entry);
    match entry_path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => vec![parent.to_string_lossy().to_string()],
        _ => vec![String::from(".")],
    }
}

fn sanitize_file_stem(name: &str) -> String {
    let sanitized: String = name
        .chars()
        .map(|ch| if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' { ch } else { '-' })
        .collect();
    let trimmed = sanitized.trim_matches('-');
    if trimmed.is_empty() {
        String::from("crust-output")
    } else {
        trimmed.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::{BackendTarget, Capability, ProjectManifest};
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn write_manifest_project(manifest_text: &str, entry_path: &str) -> std::path::PathBuf {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("time went backwards")
            .as_nanos();
        let root = std::env::temp_dir().join(format!("crustacean-manifest-{unique}"));
        let entry = root.join(entry_path);
        if let Some(parent) = entry.parent() {
            fs::create_dir_all(parent).expect("failed to create entry parent");
        }
        fs::write(&entry, "module example\n").expect("failed to write entry");
        let manifest_path = root.join(super::DEFAULT_MANIFEST_FILE);
        fs::write(&manifest_path, manifest_text).expect("failed to write manifest");
        manifest_path
    }

    #[test]
    fn loads_manifest_with_selected_target_package_mapping() {
        let manifest_path = write_manifest_project(
            r#"
[project]
name = "demo-app"
entry = "src/main.crs"
source_roots = ["src"]

[build]
target = "ts"
out_dir = "dist"

[packages.lodash]
kind = "portable-alias"

[targets.ts.packages.lodash]
package = "lodash"
version = "^4"

[interop.lodash]
mode = "module"
"#,
            "src/main.crs",
        );

        let manifest = ProjectManifest::load(&manifest_path).expect("manifest should load");
        assert_eq!(manifest.selected_target(), BackendTarget::Ts);
        assert_eq!(manifest.package_dependencies().unwrap().get("lodash"), Some(&String::from("^4")));
        assert_eq!(
            manifest.capabilities.allow,
            None,
            "capabilities should be optional in the first manifest slice"
        );

        let _ = fs::remove_dir_all(
            manifest_path
                .parent()
                .expect("manifest should have a parent directory"),
        );
    }

    #[test]
    fn rejects_missing_selected_target_package_mapping() {
        let manifest_path = write_manifest_project(
            r#"
[project]
name = "demo-app"
entry = "src/main.crs"

[build]
target = "ts"
out_dir = "dist"

[packages.lodash]
kind = "portable-alias"
"#,
            "src/main.crs",
        );

        let error = ProjectManifest::load(&manifest_path).expect_err("manifest should be rejected");
        assert!(error.contains("build.target `ts` must define a [targets.ts] section when packages are declared"));

        let _ = fs::remove_dir_all(
            manifest_path
                .parent()
                .expect("manifest should have a parent directory"),
        );
    }

    #[test]
    fn parses_capability_allow_list() {
        let manifest_path = write_manifest_project(
            r#"
[project]
name = "demo-app"
entry = "src/main.crs"

[build]
target = "py"
out_dir = "dist"

[capabilities]
allow = ["http", "time"]
"#,
            "src/main.crs",
        );

        let manifest = ProjectManifest::load(&manifest_path).expect("manifest should load");
        let allow = manifest.capabilities.allow.expect("capability allow-list should exist");
        assert!(allow.contains(&Capability::Http));
        assert!(allow.contains(&Capability::Time));

        let _ = fs::remove_dir_all(
            manifest_path
                .parent()
                .expect("manifest should have a parent directory"),
        );
    }
}
