// Copyright 2019-2024 Tauri Programme within The Commons Conservancy
// SPDX-License-Identifier: Apache-2.0
// SPDX-License-Identifier: MIT

use crate::error::{bail, Context as ErrorContext};
use crate::Result;
use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

pub struct DetectedPlugin {
  pub name: String,
  pub har_path: PathBuf,
}

#[derive(Debug, Deserialize)]
pub struct OhPackage {
  pub name: String,
  pub version: String,
}

#[derive(Debug, Clone)]
pub struct PluginMeta {
  pub name: String,
  pub identifier: String,
  pub class_name: String,
  pub har_path: PathBuf,
}

pub fn detect_plugins(cargo_manifest_path: &Path) -> Result<Vec<String>> {
  let content = fs::read_to_string(cargo_manifest_path)
    .with_context(|| format!("failed to read {}", cargo_manifest_path.display()))?;

  let manifest: toml_edit::DocumentMut = content
    .parse::<toml_edit::DocumentMut>()
    .context("failed to parse Cargo.toml")?;

  let mut plugins = Vec::new();

  if let Some(deps) = manifest.get("dependencies").and_then(|d| d.as_table()) {
    collect_plugins_from_table(deps, &mut plugins);
  }

  if let Some(target_deps) = manifest.get("target").and_then(|t| t.as_table()) {
    for (_, target_val) in target_deps.iter() {
      if let Some(target_table) = target_val.as_table() {
        if let Some(deps) = target_table.get("dependencies").and_then(|d| d.as_table()) {
          collect_plugins_from_table(deps, &mut plugins);
        }
      }
    }
  }

  plugins.sort();
  plugins.dedup();

  log::info!("Detected {} plugins: {:?}", plugins.len(), plugins);

  Ok(plugins)
}

fn collect_plugins_from_table(table: &toml_edit::Table, plugins: &mut Vec<String>) {
  for (name, _) in table.iter() {
    if name.starts_with("tauri-plugin-") {
      plugins.push(name.replace("tauri-plugin-", ""));
    }
  }
}

pub fn find_plugin_har(plugin_name: &str, project_dir: &Path) -> Result<PathBuf> {
  validate_plugin_name(plugin_name)?;

  let canonical_project = project_dir
    .canonicalize()
    .context("failed to canonicalize project directory")?;

  // Build the candidate search paths. Order matters: the first existing path
  // wins, so more-specific (in-tree) candidates come first.
  let mut search_paths: Vec<PathBuf> = Vec::new();

  // 1. App in-tree plugins: `<app>/plugins/<name>/openharmony`.
  search_paths.push(
    canonical_project
      .join("plugins")
      .join(plugin_name)
      .join("openharmony"),
  );

  // 2. Walk up from the app's src-tauri dir to find a `plugins-workspace`
  //    sibling (or the app living inside one). Covers both the monorepo
  //    sibling layout (`<root>/<app>/src-tauri`) and the demo layout
  //    (`plugins-workspace/examples/<app>/src-tauri`, arbitrary depth) without
  //    hard-coding a fixed number of `parent()` hops.
  if let Some(root) = find_ancestor_with_plugins_workspace(&canonical_project) {
    search_paths.push(
      root
        .join("plugins-workspace")
        .join("plugins")
        .join(plugin_name)
        .join("openharmony"),
    );
  }

  // 3. Workspace root resolved from CARGO_MANIFEST_DIR (source dev run) or
  //    TAURI_WORKSPACE_ROOT env (installed binary). Same ancestor walk as #2
  //    but anchored at the cli crate dir, so the two are independent: when
  //    running from source, #2 (anchored at the app) usually wins; for an
  //    installed binary whose CARGO_MANIFEST_DIR points at the build machine,
  //    only the env override yields a real path.
  let workspace_root = get_tauri_workspace_root();
  if !workspace_root.as_os_str().is_empty() {
    search_paths.push(
      workspace_root
        .join("plugins-workspace")
        .join("plugins")
        .join(plugin_name)
        .join("openharmony"),
    );
  }

  for path in &search_paths {
    if path.exists() {
      log::info!("Found plugin '{}' at: {}", plugin_name, path.display());
      return Ok(path.clone());
    }
  }

  log::warn!(
    "Plugin '{}' not found in any search path, may not support OpenHarmony",
    plugin_name
  );

  bail!(
    "Plugin '{}' OpenHarmony HAR not found. Searched paths:\n{}",
    plugin_name,
    search_paths
      .iter()
      .map(|p| p.display().to_string())
      .collect::<Vec<_>>()
      .join("\n")
  )
}

/// Walk up from `start` to the nearest ancestor directory that contains a
/// `plugins-workspace` child (or is itself named `plugins-workspace`), and
/// return that ancestor's parent (the monorepo root). Returns `None` if no
/// such ancestor exists. This makes plugin HAR discovery robust to the app
/// sitting at arbitrary depth inside a monorepo, instead of assuming a fixed
/// `parent().parent()` depth.
fn find_ancestor_with_plugins_workspace(start: &Path) -> Option<PathBuf> {
  let mut current = start;
  loop {
    if current.join("plugins-workspace").is_dir() {
      return Some(current.to_path_buf());
    }
    match current.parent() {
      Some(parent) => current = parent,
      None => return None,
    }
  }
}

pub fn detect_all_plugins(project_dir: &Path) -> Result<Vec<DetectedPlugin>> {
  let cargo_manifest = project_dir.join("Cargo.toml");

  if !cargo_manifest.exists() {
    bail!("Cargo.toml not found at {}", cargo_manifest.display())
  }

  let plugin_names = detect_plugins(&cargo_manifest)?;

  let mut detected: Vec<DetectedPlugin> = Vec::new();

  for name in &plugin_names {
    match find_plugin_har(name, project_dir) {
      Ok(har_path) => {
        detected.push(DetectedPlugin {
          name: name.clone(),
          har_path,
        });
      }
      Err(e) => {
        log::warn!("Skipping plugin '{}': {}", name, e);
      }
    }
  }

  log::info!("Successfully located {} plugin HARs", detected.len());

  Ok(detected)
}

fn get_tauri_workspace_root() -> PathBuf {
  // Explicit override wins: used by an installed tauri-cli binary whose
  // CARGO_MANIFEST_DIR points at the build machine and thus cannot locate the
  // workspace by walking ancestors.
  if let Ok(root) = std::env::var("TAURI_WORKSPACE_ROOT") {
    return PathBuf::from(root);
  }

  // Running from source: CARGO_MANIFEST_DIR points at the dev machine's
  // `tauri/crates/tauri-cli`. Walk up to the nearest ancestor containing a
  // `plugins-workspace` sibling (the monorepo root).
  let manifest_dir = std::env::var("CARGO_MANIFEST_DIR")
    .map(PathBuf::from)
    .unwrap_or_default();

  find_ancestor_with_plugins_workspace(&manifest_dir).unwrap_or_default()
}

pub fn parse_oh_package(har_path: &Path) -> Result<OhPackage> {
  let oh_package_path = har_path.join("oh-package.json5");

  if !oh_package_path.exists() {
    bail!(
      "oh-package.json5 not found at {}",
      oh_package_path.display()
    )
  }

  let content = fs::read_to_string(&oh_package_path)
    .with_context(|| format!("failed to read {}", oh_package_path.display()))?;

  let oh_package: OhPackage = parse_json5(&content)
    .with_context(|| format!("failed to parse {}", oh_package_path.display()))?;

  log::info!(
    "Parsed oh-package: name={}, version={}",
    oh_package.name,
    oh_package.version
  );

  Ok(oh_package)
}

pub fn infer_class_name(plugin_name: &str) -> String {
  let pascal = plugin_name
    .split('-')
    .map(|part| {
      let mut chars = part.chars();
      match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
      }
    })
    .collect::<String>();

  format!("{}Plugin", pascal)
}

pub fn parse_plugin_meta(har_path: &Path, plugin_name: &str) -> Result<PluginMeta> {
  let oh_package = parse_oh_package(har_path)?;

  let identifier = oh_package.name;

  let class_name =
    try_parse_class_name_from_index(har_path).unwrap_or_else(|| infer_class_name(plugin_name));

  Ok(PluginMeta {
    name: plugin_name.to_string(),
    identifier,
    class_name,
    har_path: har_path.to_path_buf(),
  })
}

fn try_parse_class_name_from_index(har_path: &Path) -> Option<String> {
  let index_path = har_path.join("src/main/ets/index.ets");

  if !index_path.exists() {
    return None;
  }

  let content = match fs::read_to_string(&index_path) {
    Ok(c) => c,
    Err(e) => {
      log::warn!("Failed to read index.ets: {}", e);
      return None;
    }
  };

  // Patterns cover the export forms plugins use to surface their ArkTS class:
  //  - `export { default as <Class>Plugin }`   (default-as-Class re-export)
  //  - `export { <Class>Plugin as default }`   (Class-as-default, used by the
  //    dialog/notification/global-shortcut built-ins after relocation)
  //  - `export default class <Class>Plugin`
  //  - `export class <Class>Plugin extends Plugin`
  let patterns = [
    r"export\s+\{\s*\w+\s+as\s+(\w+Plugin)\s*\}",
    r"export\s+\{\s*(\w+Plugin)\s+as\s+\w+\s*\}",
    r"export\s+default\s+class\s+(\w+Plugin)",
    r"export\s+class\s+(\w+Plugin)\s+extends\s+Plugin",
  ];

  for pattern in &patterns {
    let re = regex::Regex::new(pattern).ok()?;
    for caps in re.captures_iter(&content) {
      if let Some(m) = caps.get(1) {
        let class_name = m.as_str();
        if validate_class_name_pattern(class_name) {
          return Some(class_name.to_string());
        }
      }
    }
  }

  None
}

fn validate_class_name_pattern(name: &str) -> bool {
  name.ends_with("Plugin")
    && name.len() > 6
    && name.chars().all(|c| c.is_ascii_alphabetic())
    && name
      .chars()
      .next()
      .map(|c| c.is_uppercase())
      .unwrap_or(false)
}

fn parse_json5<T: DeserializeOwned>(content: &str) -> Result<T> {
  json5::from_str(content).context("failed to parse JSON5 content")
}

pub fn validate_plugin_name(name: &str) -> Result<()> {
  if name.is_empty() || name.len() > 64 {
    bail!("Plugin name must be 1-64 characters")
  }
  if !name
    .chars()
    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
  {
    bail!("Plugin name must only contain alphanumeric, hyphen, or underscore")
  }
  if name.starts_with('-') || name.starts_with('_') {
    bail!("Plugin name cannot start with hyphen or underscore")
  }
  Ok(())
}

/// Validates an ohpm package name - the `name` field of a plugin HAR's
/// oh-package.json5. Accepts both plain (`plugin-dialog`) and scoped
/// (`@tauri/plugin-dialog`) names: each part may only contain ASCII letters,
/// digits, `-`, `_` and `.`, and must neither be empty nor start/end with `.`
/// or `_` (the directory and import path constraints ohpm itself enforces).
///
/// Deliberately not restricted to the official `@tauri/plugin-` prefix: the
/// app-local plugin layout (`<src-tauri>/plugins/<name>/openharmony`, see
/// [`find_plugin_har`]) ships HARs under their own package names.
fn validate_identifier(identifier: &str) -> Result<()> {
  let parts: Vec<&str> = if let Some(scoped) = identifier.strip_prefix('@') {
    let Some((scope, name)) = scoped.split_once('/') else {
      bail!("Scoped ohpm package name '{identifier}' is missing a '/' after the scope");
    };
    vec![scope, name]
  } else {
    vec![identifier]
  };

  for part in parts {
    if part.is_empty() {
      bail!("ohpm package name '{identifier}' has an empty part");
    }
    if !part
      .chars()
      .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
    {
      bail!("ohpm package name '{identifier}' may only contain letters, digits, '-', '_' and '.'");
    }
    if part.starts_with(['.', '_']) || part.ends_with(['.', '_']) {
      bail!("ohpm package name '{identifier}' has a part starting or ending with '.' or '_'");
    }
  }

  Ok(())
}

fn validate_class_name(class_name: &str) -> Result<()> {
  if !class_name.ends_with("Plugin") {
    bail!("Class name must end with 'Plugin'")
  }
  let base = class_name.trim_end_matches("Plugin");
  if base.is_empty() {
    bail!("Class name base cannot be empty")
  }
  if !base.chars().all(|c| c.is_ascii_alphabetic()) {
    bail!("Class name base must only contain alphabetic characters")
  }
  if !base
    .chars()
    .next()
    .map(|c| c.is_uppercase())
    .unwrap_or(false)
  {
    bail!("Class name must start with uppercase letter")
  }
  Ok(())
}

pub fn validate_plugin_meta(meta: &PluginMeta) -> Result<()> {
  validate_plugin_name(&meta.name)?;
  validate_identifier(&meta.identifier)?;
  validate_class_name(&meta.class_name)?;
  Ok(())
}

pub fn copy_plugin_har(meta: &PluginMeta, dest_dir: &Path) -> Result<PathBuf> {
  validate_plugin_name(&meta.name)?;

  let canonical_dest = dest_dir
    .canonicalize()
    .context("failed to canonicalize destination directory")?;

  let canonical_har = meta
    .har_path
    .canonicalize()
    .context("failed to canonicalize plugin HAR path")?;

  let plugin_dest = canonical_dest.join(&meta.name);

  log::info!(
    "Copying plugin '{}' from {} to {}",
    meta.name,
    canonical_har.display(),
    plugin_dest.display()
  );

  if plugin_dest.exists() {
    fs::remove_dir_all(&plugin_dest).with_context(|| {
      format!(
        "failed to remove existing plugin directory at {}",
        plugin_dest.display()
      )
    })?;
  }

  fs::create_dir_all(&plugin_dest).with_context(|| {
    format!(
      "failed to create plugin directory at {}",
      plugin_dest.display()
    )
  })?;

  for entry in WalkDir::new(&canonical_har)
    .into_iter()
    .filter_map(|e| e.ok())
  {
    let src_path = entry.path();
    let relative = src_path
      .strip_prefix(&canonical_har)
      .context("failed to strip prefix from source path")?;

    // Skip build artifacts: `.tauri/` is the generated `@tauri/app` runtime HAR
    // (produced by `tauri_plugin::Builder::ohos_path`), `target/` is Rust build
    // output. Copying either into the generated project would duplicate the
    // runtime already provided by the `tauri/` module and pollute `oh-package`.
    if relative.starts_with(".tauri") || relative.starts_with("target") {
      continue;
    }

    verify_relative_path_safe(relative)?;

    let dest_path = plugin_dest.join(relative);

    if entry.file_type().is_dir() {
      fs::create_dir_all(&dest_path)
        .with_context(|| format!("failed to create directory {}", dest_path.display()))?;
    } else {
      verify_path_within_destination(&dest_path, &plugin_dest)?;
      fs::copy(src_path, &dest_path).with_context(|| {
        format!(
          "failed to copy {} to {}",
          src_path.display(),
          dest_path.display()
        )
      })?;

      if relative.ends_with("oh-package.json5") || relative.ends_with("build-profile.json5") {
        adjust_paths_in_file(&dest_path)?;
      }
    }
  }

  log::info!("Successfully copied plugin '{}' HAR", meta.name);
  Ok(plugin_dest)
}

fn verify_relative_path_safe(relative: &Path) -> Result<()> {
  for component in relative.components() {
    match component {
      std::path::Component::Prefix(_) | std::path::Component::RootDir => {
        bail!("Absolute path component in relative path")
      }
      std::path::Component::ParentDir => {
        bail!("Parent directory traversal in path")
      }
      std::path::Component::Normal(name) => {
        let name_str = name.to_string_lossy();
        if name_str.contains("..") || name_str.contains('\\') {
          bail!("Unsafe path component: {}", name_str)
        }
      }
      std::path::Component::CurDir => {}
    }
  }
  Ok(())
}

fn verify_path_within_destination(dest_path: &Path, dest_root: &Path) -> Result<()> {
  let dest_path_str = dest_path.to_string_lossy();
  let dest_root_str = dest_root.to_string_lossy();

  if !dest_path_str.starts_with(&*dest_root_str) {
    bail!(
      "Destination path '{}' is outside plugin directory '{}'",
      dest_path.display(),
      dest_root.display()
    )
  }

  Ok(())
}

fn adjust_paths_in_file(file_path: &Path) -> Result<()> {
  let content = fs::read_to_string(file_path)
    .with_context(|| format!("failed to read {}", file_path.display()))?;

  let adjusted = content
    .replace(
      "\"@tauri/app\": \"file:../../../tauri\"",
      "\"@tauri/app\": \"file:../tauri\"",
    )
    .replace(
      "\"@tauri/app\": \"file:../../tauri\"",
      "\"@tauri/app\": \"file:../tauri\"",
    )
    .replace("../../../tauri", "../tauri")
    .replace("../../tauri", "../tauri");

  fs::write(file_path, adjusted)
    .with_context(|| format!("failed to write {}", file_path.display()))?;
  Ok(())
}

pub fn update_build_profile(project_dir: &Path, plugins: &[PluginMeta]) -> Result<()> {
  let build_profile_path = project_dir.join("build-profile.json5");

  log::info!(
    "Updating build-profile.json5 with {} plugins",
    plugins.len()
  );

  let content = fs::read_to_string(&build_profile_path)
    .with_context(|| "failed to read build-profile.json5")?;

  let mut profile: Value = parse_json5(&content).context("failed to parse build-profile.json5")?;

  let modules = profile
    .get_mut("modules")
    .and_then(|v| v.as_array_mut())
    .with_context(|| "build-profile.json5 has no 'modules' array")?;

  for plugin in plugins {
    // OHOS module names must match ^[a-zA-Z][0-9a-zA-Z_.]*$ (no hyphens)
    let module_name = plugin.name.replace('-', "");
    if !modules
      .iter()
      .any(|m| m.get("name").and_then(|v| v.as_str()) == Some(&module_name))
    {
      log::info!("Adding module for plugin '{}'", plugin.name);

      let module = serde_json::json!({
        "name": module_name,
        "srcPath": format!("./{}", plugin.name),
        "targets": [{
          "name": "default",
          "applyToProducts": ["default"]
        }]
      });

      modules.push(module);
    } else {
      log::info!("Module '{}' already exists, skipping", plugin.name);
    }
  }

  let updated = serialize_json5(&profile)?;
  fs::write(&build_profile_path, updated).with_context(|| "failed to write build-profile.json5")?;

  log::info!("Successfully updated build-profile.json5");
  Ok(())
}

/// Rewrite `build-profile.json5`'s `modules` array to activate exactly the
/// given entry modules - `["entry_mobile"]` for a single-form build,
/// `["entry_mobile", "entry_desktop"]` for `--app` - preserving the shared
/// non-entry modules already present (`tauri`, `dialog`, ...). This selects
/// which entry HAP(s) hvigor builds.
///
/// Note: entry modules are rebuilt from scratch (only `name`/`srcPath`/`targets`
/// are written). User customizations on an entry's build-profile module object
/// (e.g. an added `buildOption`) would be dropped - the template-generated
/// entries don't carry any, so this is acceptable. Non-entry modules are
/// preserved verbatim.
pub fn write_build_profile_modules(project_dir: &Path, active_entries: &[&str]) -> Result<()> {
  let build_profile_path = project_dir.join("build-profile.json5");
  let content = fs::read_to_string(&build_profile_path)
    .with_context(|| "failed to read build-profile.json5")?;
  let mut profile: Value = parse_json5(&content).context("failed to parse build-profile.json5")?;

  // Keep non-entry modules (tauri, dialog, ...); drop any entry-* module so we
  // can re-insert only the active ones.
  let kept: Vec<Value> = {
    let modules = profile
      .get_mut("modules")
      .and_then(|m| m.as_array_mut())
      .with_context(|| "build-profile.json5 has no 'modules' array")?;
    let mut kept = Vec::new();
    for m in modules.iter() {
      let is_entry = m
        .get("name")
        .and_then(|n| n.as_str())
        .map(|n| n.starts_with("entry"))
        .unwrap_or(false);
      if !is_entry {
        kept.push(m.clone());
      }
    }
    kept
  };

  let mut new_modules: Vec<Value> = active_entries
    .iter()
    .map(|name| {
      serde_json::json!({
        "name": name,
        "srcPath": format!("./{name}"),
        "targets": [{ "name": "default", "applyToProducts": ["default"] }]
      })
    })
    .collect();
  new_modules.extend(kept);

  {
    let modules = profile
      .get_mut("modules")
      .and_then(|m| m.as_array_mut())
      .with_context(|| "build-profile.json5 has no 'modules' array")?;
    *modules = new_modules;
  }

  let updated = serialize_json5(&profile)?;
  fs::write(&build_profile_path, updated).with_context(|| "failed to write build-profile.json5")?;
  log::info!("Activated entry modules: {:?}", active_entries);
  Ok(())
}

/// Rewrite `entry_{form}/src/main/module.json5`'s `deviceTypes` to the given
/// subset, so conf `deviceTypes` changes take effect on rebuild without
/// re-running `ohos init`. `form` selects the entry module (`entry_{form}`).
pub fn write_entry_device_types(
  project_dir: &Path,
  form: &str,
  device_types: &[String],
) -> Result<()> {
  let module = format!("entry_{form}");
  let module_json = project_dir.join(format!("{module}/src/main/module.json5"));
  let content = fs::read_to_string(&module_json)
    .with_context(|| format!("failed to read {module}/src/main/module.json5"))?;
  let mut doc: Value =
    parse_json5(&content).with_context(|| format!("failed to parse {module} module.json5"))?;
  let module_obj = doc
    .get_mut("module")
    .and_then(|m| m.as_object_mut())
    .with_context(|| format!("{module}/src/main/module.json5 has no 'module' object"))?;
  module_obj.insert(
    "deviceTypes".to_string(),
    Value::Array(
      device_types
        .iter()
        .map(|d| Value::String(d.clone()))
        .collect(),
    ),
  );
  let updated = serialize_json5(&doc)?;
  fs::write(&module_json, updated)
    .with_context(|| format!("failed to write {module}/src/main/module.json5"))?;
  Ok(())
}

/// Rewrite `entry_{form}/src/main/module.json5`'s `requestPermissions` per the
/// conf's `bundle.openHarmony.requestPermissions` FOR THIS FORM (review
/// tauri#262 item 5), so the configured list applies on rebuild without
/// re-running `ohos init` (same injection point as
/// [`write_entry_device_types`] / [`write_entry_continuation`]). The caller
/// selects the form's list with [`super::request_permissions_for_form`] —
/// the per-form schema replaced the old single bundle-level list, which
/// could not express "keep the mobile baseline, replace the desktop one".
///
/// The configured list **replaces that form's scaffold baseline wholesale** -
/// it is the single source of truth for that form's whole
/// `requestPermissions` block, so pruning the baseline means configuring the
/// app's real permission set (issue Eulogizethesun/tauri#220). `None` (the
/// field unset, or this form's key unset) leaves module.json5 untouched,
/// matching the `device_types` precedent for "not configured". **Removing a
/// previously-set config is a no-op, not a reset**: the last-written block
/// stays until a new list is configured.
///
/// The scaffold baselines the configured lists replace (form-differentiated,
/// review tauri#262 item 5):
/// - `entry_mobile` (5): `ohos.permission.INTERNET`,
///   `ohos.permission.SET_WINDOW_TRANSPARENT`,
///   `ohos.permission.PREPARE_APP_TERMINATE`,
///   `ohos.permission.PRIVACY_WINDOW`,
///   `ohos.permission.PUBLISH_AGENT_REMINDER`;
/// - `entry_desktop` (8): the mobile five plus
///   `ohos.permission.WINDOW_TOPMOST`,
///   `ohos.permission.LOCK_WINDOW_CURSOR`, `ohos.permission.PRINT`.
///
/// An **empty array is a wholesale deletion too**: `requestPermissions: { "mobile": [] }`
/// writes an empty block into `entry_mobile`, wiping its
/// baseline (network capability silently lost) - there is no "empty means
/// keep the baseline" special case; only unset (`None`) preserves it.
///
/// These are OpenHarmony **OS** manifest permissions, orthogonal to Tauri's
/// ACL/capabilities permissions (which gate IPC access to commands/plugins).
pub fn write_entry_request_permissions(
  project_dir: &Path,
  form: &str,
  request_permissions: Option<&[tauri_utils::config::OhosRequestPermission]>,
) -> Result<()> {
  let Some(permissions) = request_permissions else {
    return Ok(());
  };
  validate_request_permissions(permissions)?;

  let module = format!("entry_{form}");
  let module_json = project_dir.join(format!("{module}/src/main/module.json5"));
  let content = fs::read_to_string(&module_json)
    .with_context(|| format!("failed to read {module}/src/main/module.json5"))?;
  let mut doc: Value =
    parse_json5(&content).with_context(|| format!("failed to parse {module} module.json5"))?;
  let module_obj = doc
    .get_mut("module")
    .and_then(|m| m.as_object_mut())
    .with_context(|| format!("{module}/src/main/module.json5 has no 'module' object"))?;
  module_obj.insert(
    "requestPermissions".to_string(),
    Value::Array(permissions.iter().map(request_permission_value).collect()),
  );
  let updated = serialize_json5(&doc)?;
  fs::write(&module_json, updated)
    .with_context(|| format!("failed to write {module}/src/main/module.json5"))?;
  Ok(())
}

/// Validates the configured `requestPermissions` and renders it as the compact
/// JSON string the entry module.json5 templates embed verbatim (the
/// `form-request-permissions` variable, same pre-serialized flow as
/// `form-device-types`). Every entry normalizes to the OS object element
/// (`{"name": ...}` plus `reason`/`usedScene`) - the config's bare-string form
/// is a convenience and must not reach module.json5 as a bare string (issue
/// Eulogizethesun/tauri#220).
pub fn request_permissions_json(
  permissions: &[tauri_utils::config::OhosRequestPermission],
) -> Result<String> {
  validate_request_permissions(permissions)?;
  serde_json::to_string(
    &permissions
      .iter()
      .map(request_permission_value)
      .collect::<Vec<Value>>(),
  )
  .context("failed to serialize requestPermissions")
}

/// Fail-fast validation of the configured `requestPermissions`:
/// - every entry's `name` must be an `ohos.permission.*` grant;
/// - names must be unique across the list;
/// - the object form's `reason` must be non-empty and `usedScene.when` must be
///   `inuse` or `always`.
///
/// No grant-mode table is enforced here - the OS/AGC signing profile is the
/// arbiter of which permissions are grantable, and the error names the
/// offending value (issue Eulogizethesun/tauri#220). The `when`/reason axes
/// are checked here and not by the toolchain: hvigor only verifies field
/// presence for user_grant permissions, so a bogus `when` or empty `reason`
/// would otherwise surface silently at app-market review.
pub fn validate_request_permissions(
  permissions: &[tauri_utils::config::OhosRequestPermission],
) -> Result<()> {
  let mut seen = std::collections::HashSet::new();
  for permission in permissions {
    let name = permission.name();
    if !name.starts_with("ohos.permission.") {
      bail!(
        "invalid requestPermissions entry `{}`: permission names must start with `ohos.permission.` (issue Eulogizethesun/tauri#220)",
        name
      );
    }
    if !seen.insert(name) {
      bail!(
        "invalid requestPermissions entry `{}`: duplicate permission name - each permission may only be requested once (issue Eulogizethesun/tauri#220)",
        name
      );
    }
    if let tauri_utils::config::OhosRequestPermission::Detailed(detail) = permission {
      if detail.reason.trim().is_empty() {
        bail!(
          "invalid requestPermissions entry `{}`: the object form requires a non-empty `reason` string resource for user_grant permissions (issue Eulogizethesun/tauri#220)",
          name
        );
      }
      if !matches!(detail.used_scene.when.as_str(), "inuse" | "always") {
        bail!(
          "invalid requestPermissions entry `{}`: `usedScene.when` must be `inuse` or `always`, got `{}` (issue Eulogizethesun/tauri#220)",
          name,
          detail.used_scene.when
        );
      }
    }
  }
  Ok(())
}

/// Renders one configured permission entry as the `module.json5` element the
/// OS expects: `{"name": ...}` for the bare-name form, plus `reason` and
/// `usedScene` for the user_grant object form.
fn request_permission_value(permission: &tauri_utils::config::OhosRequestPermission) -> Value {
  match permission {
    tauri_utils::config::OhosRequestPermission::Name(name) => serde_json::json!({ "name": name }),
    tauri_utils::config::OhosRequestPermission::Detailed(detail) => serde_json::json!({
      "name": detail.name,
      "reason": detail.reason,
      "usedScene": {
        "abilities": detail.used_scene.abilities,
        "when": detail.used_scene.when,
      }
    }),
  }
}

/// Rewrite `entry_{form}/src/main/module.json5`'s `continuable`/`continueType`
/// (app continuation gating) per the conf's `bundle.openHarmony` settings, so
/// conf changes take effect on rebuild without re-running `ohos init` (same
/// injection point as [`write_entry_device_types`]).
///
/// `continuable == Some(true)` writes `continuable: true` plus `continueType`
/// (`continue_type` when provided, else falling back to `[identifier]` - the
/// same app installed on both devices then matches automatically). Any other
/// `continuable` value **removes** both keys, so toggling back to disabled also
/// takes effect on rebuild.
pub fn write_entry_continuation(
  project_dir: &Path,
  form: &str,
  continuable: Option<bool>,
  continue_type: Option<&[String]>,
  identifier: &str,
) -> Result<()> {
  let module = format!("entry_{form}");
  let module_json = project_dir.join(format!("{module}/src/main/module.json5"));
  let content = fs::read_to_string(&module_json)
    .with_context(|| format!("failed to read {module}/src/main/module.json5"))?;
  let mut doc: Value =
    parse_json5(&content).with_context(|| format!("failed to parse {module} module.json5"))?;
  let ability = doc
    .get_mut("module")
    .and_then(|m| m.get_mut("abilities"))
    .and_then(|a| a.as_array_mut())
    .and_then(|a| a.get_mut(0))
    .and_then(|a| a.as_object_mut())
    .with_context(|| format!("{module}/src/main/module.json5 has no abilities[0] object"))?;

  if continuable == Some(true) {
    let types: Vec<String> = match continue_type {
      Some(types) if !types.is_empty() => types.to_vec(),
      // Same app on both devices matches automatically via the shared identifier.
      _ => vec![identifier.to_string()],
    };
    ability.insert("continuable".to_string(), Value::Bool(true));
    ability.insert(
      "continueType".to_string(),
      Value::Array(types.into_iter().map(Value::String).collect()),
    );
  } else {
    // Removing a missing key is a no-op - safe toggle-back to disabled.
    ability.remove("continuable");
    ability.remove("continueType");
  }

  let updated = serialize_json5(&doc)?;
  fs::write(&module_json, updated)
    .with_context(|| format!("failed to write {module}/src/main/module.json5"))?;
  Ok(())
}

pub fn update_entry_package(project_dir: &Path, plugins: &[PluginMeta]) -> Result<()> {
  let entry_module = super::active_entry_module();
  let oh_package_path = project_dir.join(format!("{entry_module}/oh-package.json5"));

  log::info!(
    "Updating {entry_module}/oh-package.json5 with {} plugins",
    plugins.len()
  );

  let content = fs::read_to_string(&oh_package_path)
    .with_context(|| format!("failed to read {entry_module}/oh-package.json5"))?;

  let mut package: Value =
    parse_json5(&content).context("failed to parse entry oh-package.json5")?;

  let dependencies = package
    .get_mut("dependencies")
    .and_then(|v| v.as_object_mut())
    .with_context(|| format!("{entry_module}/oh-package.json5 has no 'dependencies' object"))?;

  for plugin in plugins {
    if !dependencies.contains_key(&plugin.identifier) {
      log::info!(
        "Adding dependency '{}' -> 'file:../{}'",
        plugin.identifier,
        plugin.name
      );

      dependencies.insert(
        plugin.identifier.clone(),
        Value::String(format!("file:../{}", plugin.name)),
      );
    } else {
      log::info!("Dependency '{}' already exists", plugin.identifier);
    }
  }

  let updated = serialize_json5(&package)?;
  fs::write(&oh_package_path, updated)
    .with_context(|| format!("failed to write {entry_module}/oh-package.json5"))?;

  log::info!("Successfully updated {entry_module}/oh-package.json5");

  update_entry_ability(project_dir, &entry_module, plugins)?;

  Ok(())
}

fn split_relative_path(path: &str) -> (&str, &str) {
  match path.rfind(|c| c == '/' || c == '\\') {
    Some(index) => (&path[..index], &path[index + 1..]),
    None => ("", path),
  }
}

fn core_har_version(file_name: &str) -> Option<&str> {
  file_name
    .strip_prefix("ohos-rs-ability-")
    .and_then(|rest| rest.strip_suffix(".har"))
    .filter(|version| !version.is_empty() && !version.contains('<'))
}

/// True when a `file:` dependency/override value for `key` is not a packed
/// HAR path for that package: it still carries the `<version>` placeholder or
/// uses the unversioned legacy fallback name (`ohos-rs-ability.har` /
/// `ohos-rs-ability-plugin-<name>.har`) that `ohos init` wrote when no packed
/// HAR was discoverable.
fn is_placeholder_har_path(value: &str, key: &str) -> bool {
  let Some(path) = value.strip_prefix("file:") else {
    return false;
  };
  let file_name = split_relative_path(path).1;
  if file_name.contains("<version>") {
    return true;
  }
  if key == "@ohos-rs/ability" {
    !super::project::has_packed_har_version(file_name, "ohos-rs-ability-")
      || file_name.contains("-plugin-")
  } else if let Some(name) = key.strip_prefix("@ohos-rs/ability-plugin-") {
    let prefix = format!("ohos-rs-ability-plugin-{name}-");
    !super::project::has_packed_har_version(file_name, &prefix)
  } else {
    false
  }
}

fn normalize_relative_path(path: &str) -> String {
  let mut parts: Vec<&str> = Vec::new();
  for component in path.split(|c| c == '/' || c == '\\') {
    match component {
      "" | "." => {}
      ".." => {
        if parts.last().is_some_and(|last| *last != "..") {
          parts.pop();
        } else {
          parts.push("..");
        }
      }
      other => parts.push(other),
    }
  }
  parts.join("/")
}

/// Records a root override pin, keeping the first entry for a key unless a
/// later entry was migrated from a legacy core (`force` upgrades an
/// unforced entry so desktop/mobile entries do not lose the migration).
fn push_root_override(
  overrides: &mut Vec<(String, String, bool)>,
  key: String,
  rel: String,
  force: bool,
) {
  if let Some(existing) = overrides.iter_mut().find(|(existing, _, _)| *existing == key) {
    if force && !existing.2 {
      existing.1 = rel;
      existing.2 = true;
    }
  } else {
    overrides.push((key, rel, force));
  }
}

/// Backfills the #145 split ability packages into projects generated before
/// the split. Each entry `oh-package.json5` gains any missing
/// `@ohos-rs/ability-plugin-*` dependencies derived from the packed HARs in
/// the core HAR's `dist` directory. Legacy projects whose `@ohos-rs/ability`
/// dependency still points at the pre-#145 checkout-root aggregate
/// `ability.har` are migrated to the newest packed
/// `dist/ohos-rs-ability-<version>.har` first, so the plugin HARs resolve
/// beside it and the stale aggregate is not kept. The project-root
/// `oh-package.json5` `overrides` gains the matching `file:` pins (the core
/// override is updated when that legacy core was migrated). Existing plugin
/// keys keep their value unless it still carries the un-packed `<version>`
/// placeholder, which is repaired to the real packed path. A project that
/// already has every key with real paths is left untouched.
pub fn migrate_ability_split_dependencies(project_dir: &Path) -> Result<()> {
  let mut root_overrides: Vec<(String, String, bool)> = Vec::new();
  for entry in ["entry_mobile", "entry_desktop"] {
    let entry_dir = project_dir.join(entry);
    let oh_package_path = entry_dir.join("oh-package.json5");
    if !oh_package_path.exists() {
      continue;
    }
    let content = fs::read_to_string(&oh_package_path)
      .with_context(|| format!("failed to read {}", oh_package_path.display()))?;
    let mut package: Value = parse_json5(&content)
      .with_context(|| format!("failed to parse {}", oh_package_path.display()))?;
    let Some(deps) = package
      .get_mut("dependencies")
      .and_then(|v| v.as_object_mut())
    else {
      continue;
    };
    let Some(original_core_rel) = deps
      .get("@ohos-rs/ability")
      .and_then(|v| v.as_str())
      .and_then(|dep| dep.strip_prefix("file:"))
      .map(str::to_string)
    else {
      continue;
    };
    let (original_core_dir, original_core_file) = split_relative_path(&original_core_rel);
    let mut core_rel = original_core_rel.clone();
    let mut core_abs = entry_dir.join(&core_rel);
    let mut migrated_legacy_core = false;
    // Pre-#145 projects declared the checkout-root aggregate `ability.har`,
    // which has no packed sibling plugin HARs and no version suffix; the
    // generated fallback can also leave an unversioned `dist/ohos-rs-ability.har`.
    // Migrate either to the newest packed core first, looking both in a nested
    // `dist` beside the current path and in the current path's own directory.
    if core_har_version(original_core_file).is_none() {
      if let Some(core_parent) = core_abs.parent() {
        let nested = core_parent.join("dist");
        let packed_core = super::project::core_har_in(&nested)
          .map(|path| (path, true))
          .or_else(|| {
            super::project::core_har_in(core_parent).map(|path| (path, false))
          });
        if let Some((packed_core, in_dist)) = packed_core {
          if let Some(packed_name) = packed_core.file_name().and_then(|n| n.to_str()) {
            let dir_prefix = match (original_core_dir.is_empty(), in_dist) {
              (true, true) => "dist".to_string(),
              (true, false) => String::new(),
              (false, true) => format!("{original_core_dir}/dist"),
              (false, false) => original_core_dir.to_string(),
            };
            core_rel = if dir_prefix.is_empty() {
              packed_name.to_string()
            } else {
              format!("{dir_prefix}/{packed_name}")
            };
            core_abs = entry_dir.join(&core_rel);
            migrated_legacy_core = true;
          }
        }
      }
    }
    let (core_dir, core_file) = split_relative_path(&core_rel);
    let sibling_plugins: Vec<(String, String)> =
      super::project::ability_plugin_hars_beside(&core_abs)
        .into_iter()
        .filter_map(|(name, path)| {
          Some((
            name.to_string(),
            path.file_name()?.to_string_lossy().into_owned(),
          ))
        })
        .collect();
    if core_har_version(core_file).is_none() {
      log::warn!(
        "{entry}/oh-package.json5 points at '{}' with no packed core HAR beside it; skipping dependency migration",
        original_core_rel
      );
      continue;
    }
    let mut changed = migrated_legacy_core;
    if migrated_legacy_core {
      deps.insert(
        "@ohos-rs/ability".to_string(),
        Value::String(format!("file:{core_rel}")),
      );
      log::info!("Migrated {entry}/oh-package.json5 core dependency to packed '{core_rel}'");
    }
    let mut package_rels: Vec<(String, String)> = Vec::new();
    for name in super::project::ABILITY_PLUGIN_HARS {
      let key = format!("@ohos-rs/ability-plugin-{name}");
      let Some((_, plugin_file)) = sibling_plugins.iter().find(|(found, _)| found == name) else {
        log::warn!("cannot find packed plugin HAR for {key} beside '{core_rel}'; skipping");
        continue;
      };
      let rel = if core_dir.is_empty() {
        plugin_file.clone()
      } else {
        format!("{core_dir}/{plugin_file}")
      };
      let placeholder = deps
        .get(&key)
        .and_then(|v| v.as_str())
        .is_some_and(|value| is_placeholder_har_path(value, &key));
      if !deps.contains_key(&key) || placeholder {
        deps.insert(key.clone(), Value::String(format!("file:{rel}")));
        changed = true;
      }
      match deps
        .get(&key)
        .and_then(|v| v.as_str())
        .and_then(|dep| dep.strip_prefix("file:"))
      {
        Some(current_rel) => package_rels.push((key, current_rel.to_string())),
        None => log::warn!(
          "Dependency '{key}' is not a file: path; skipping its root override pin"
        ),
      }
    }
    if changed {
      let updated = serialize_json5(&package)?;
      fs::write(&oh_package_path, updated)
        .with_context(|| format!("failed to write {}", oh_package_path.display()))?;
      log::info!("Migrated {entry}/oh-package.json5 with split ability plugin dependencies");
    }
    push_root_override(
      &mut root_overrides,
      "@ohos-rs/ability".to_string(),
      normalize_relative_path(&format!("{entry}/{core_rel}")),
      migrated_legacy_core,
    );
    for (key, rel) in package_rels {
      push_root_override(
        &mut root_overrides,
        key,
        normalize_relative_path(&format!("{entry}/{rel}")),
        false,
      );
    }
  }
  if root_overrides.is_empty() {
    return Ok(());
  }
  let root_path = project_dir.join("oh-package.json5");
  if !root_path.exists() {
    log::warn!(
      "cannot pin split ability overrides: {} does not exist",
      root_path.display()
    );
    return Ok(());
  }
  let content = fs::read_to_string(&root_path)
    .with_context(|| format!("failed to read {}", root_path.display()))?;
  let mut package: Value =
    parse_json5(&content).with_context(|| format!("failed to parse {}", root_path.display()))?;
  let root = package
    .as_object_mut()
    .with_context(|| format!("{} is not a JSON5 object", root_path.display()))?;
  let overrides = root
    .entry("overrides".to_string())
    .or_insert_with(|| Value::Object(serde_json::Map::new()));
  let overrides = overrides.as_object_mut().with_context(|| {
    format!(
      "{}/oh-package.json5 overrides is not an object",
      project_dir.display()
    )
  })?;
  let mut changed = false;
  for (key, rel, force) in root_overrides {
    let desired = format!("file:{rel}");
    let stale = overrides
      .get(&key)
      .and_then(|value| value.as_str())
      .is_some_and(|value| {
        value != desired && (force || is_placeholder_har_path(value, &key))
      });
    if !overrides.contains_key(&key) || stale {
      overrides.insert(key, Value::String(desired));
      changed = true;
    }
  }
  if changed {
    let updated = serialize_json5(&package)?;
    fs::write(&root_path, updated)
      .with_context(|| format!("failed to write {}", root_path.display()))?;
    log::info!("Migrated root oh-package.json5 split ability overrides");
  }
  Ok(())
}

/// Idempotently sync the plugin imports and `STATIC_PLUGINS` registrations in
/// an entry module's `EntryAbility.ets` with the detected plugin set, and the
/// `@ohos-rs/ability` bridge plugin factories with the canonical list.
///
/// That file is generated once at `ohos init` from the handlebars template
/// (`{{#each plugins}}` loops) and, like the rest of `gen/`, is never
/// regenerated on subsequent builds - so plugins added to the app's
/// `Cargo.toml` after init would get their HAR copied and wired into
/// build-profile/oh-package, but never reach the ArkTS plugin registry and
/// fail at runtime with "Plugin not found: <name>". This backfills the two
/// generated blocks the same way the template would have.
///
/// Bridge-backed plugins fail harder: a Rust-side bridge declaration without
/// the matching ArkTS factory in `bridgePlugins` aborts bridge session setup,
/// freezing the whole app - not just the missing plugin - so the canonical
/// factory list is backfilled the same additive way (see
/// [`sync_bridge_plugin_factories`]).
///
/// Existing plugin lines (including hand edits) are preserved, with these
/// exceptions: the core `@ohos-rs/ability` import block is normalized (comments
/// and formatting are not preserved; surviving factory bindings move to their
/// split packages while factories hard-removed upstream are dropped; non-named
/// namespace/default/side-effect imports are left untouched), and bridge
/// factories hard-removed upstream (`REMOVED_BRIDGE_PLUGIN_FACTORIES`) are
/// removed from the core/plugin
/// imports and the `bridgePlugins` array, and the pre-#145 aggregate
/// `bridgePlugins = allBridgePlugins` is migrated to explicit per-package lazy
/// factories.
pub fn update_entry_ability(
  project_dir: &Path,
  entry_module: &str,
  plugins: &[PluginMeta],
) -> Result<()> {
  let ability_path = project_dir
    .join(entry_module)
    .join("src/main/ets/entryability/EntryAbility.ets");

  let content = fs::read_to_string(&ability_path)
    .with_context(|| format!("failed to read {}", ability_path.display()))?;

  ensure_current_entry_ability_template(project_dir, entry_module, &content)?;

  let mut lines: Vec<String> = content.lines().map(|l| l.to_string()).collect();

  // Anchors: the `@tauri/app` import for new plugin imports, and the
  // STATIC_PLUGINS declaration (or its last `.set(` line) for new
  // registrations. If the file was not generated from the standard template
  // (no import anchor), skip - nothing to backfill into.
  let Some(import_anchor) = collect_import_statements(&lines)
    .iter()
    .filter(|stmt| stmt.module.as_deref() == Some("@tauri/app"))
    .map(|stmt| stmt.end)
    .min()
  else {
    log::warn!(
      "{entry_module}/EntryAbility.ets has no '@tauri/app' import anchor; skipping plugin registry sync"
    );
    return Ok(());
  };

  let shapes = code_shapes(&lines);
  let mut reg_anchor = shapes
    .iter()
    .rposition(|l| l.contains("STATIC_PLUGINS.set("))
    .or_else(|| shapes.iter().position(|l| l.contains("const STATIC_PLUGINS")));

  for plugin in plugins {
    let import_line = format!("import {} from '{}';", plugin.class_name, plugin.identifier);
    let reg_line = format!(
      "STATIC_PLUGINS.set('{}', new {}());",
      plugin.name, plugin.class_name
    );

    if !collect_import_statements(&lines)
      .iter()
      .any(|stmt| stmt.module.as_deref() == Some(plugin.identifier.as_str()))
    {
      log::info!(
        "Adding EntryAbility import for plugin '{}': {}",
        plugin.name,
        import_line
      );
      lines.insert(import_anchor + 1, import_line);
      // The registration anchor shifted by one line.
      if let Some(anchor) = reg_anchor.as_mut() {
        *anchor += 1;
      }
    }

    let has_reg = comment_free_lines(&lines)
      .iter()
      .any(|code| line_has_static_plugin_reg(code, &plugin.name));
    if !has_reg {
      if let Some(anchor) = reg_anchor {
        log::info!(
          "Adding STATIC_PLUGINS entry for plugin '{}': {}",
          plugin.name,
          reg_line
        );
        lines.insert(anchor + 1, reg_line);
        // Anchor still points at a valid `.set(` line for the next plugin.
        if let Some(a) = reg_anchor.as_mut() {
          *a += 1;
        }
      } else {
        log::warn!(
          "{entry_module}/EntryAbility.ets has no STATIC_PLUGINS anchor; cannot register plugin '{}'",
          plugin.name
        );
      }
    }
  }

  sync_bridge_plugin_factories(&mut lines, entry_module);

  let mut updated = lines.join("\n");
  if !updated.ends_with('\n') {
    updated.push('\n');
  }
  fs::write(&ability_path, updated)
    .with_context(|| format!("failed to write {}", ability_path.display()))?;

  Ok(())
}

/// Fails when a generated entry host predates the current tauri OHOS
/// template: the synchronous `NativeAbility.onCreate` /
/// `onWindowStageCreate` handshake (an old `await super.onCreate(...)` does
/// not wait for session initialization; pre-#145 hosts also lack the
/// plugin-registry poll fallback), the per-session plugin initialization (the
/// PR base template still guarded it with a process-level
/// `pluginsInitialized` flag), and on desktop the `WindowAbility`
/// host (`windowability/WindowAbility.ets`, its `module.json5` multiton entry
/// and `independentWindowAbility` on `EntryAbility`; without them independent
/// windows silently degrade to sub-windows). Rewriting those hosts line by
/// line is unreliable, so fail with a clear regeneration hint instead of
/// leaving a half-migrated project.
fn ensure_current_entry_ability_template(
  project_dir: &Path,
  entry_module: &str,
  content: &str,
) -> Result<()> {
  let mut stale: Vec<&str> = Vec::new();
  if content.contains("await super.onCreate(")
    || (content.contains("onCreate(want: Want")
      && !content.contains("tauri-plugin-init-barrier"))
  {
    stale.push("synchronous onCreate lifecycle barrier");
  }
  if content.contains("await super.onWindowStageCreate(")
    || (content.contains("onWindowStageCreate(windowStage: window.WindowStage")
      && !content.contains("tauri-window-stage-barrier"))
  {
    stale.push("synchronous onWindowStageCreate lifecycle barrier");
  }
  if content.contains("tauri_init_plugins") && !content.contains("attempts < 12") {
    stale.push("plugin-registry poll fallback");
  }
  if content.contains("pluginsInitialized") {
    stale.push("per-session plugin init (remove the process-level pluginsInitialized guard)");
  }
  if entry_module == "entry_desktop" {
    if !content.contains("independentWindowAbility") {
      stale.push("independentWindowAbility = WindowAbility");
    }
    let window_ability = project_dir
      .join(entry_module)
      .join("src/main/ets/windowability/WindowAbility.ets");
    if !window_ability.exists() {
      stale.push("windowability/WindowAbility.ets");
    }
    let module_json = project_dir.join(entry_module).join("src/main/module.json5");
    let has_window_ability_decl = fs::read_to_string(&module_json)
      .map(|decl| {
        decl.contains("\"WindowAbility\"") && decl.contains("\"launchType\": \"multiton\"")
      })
      .unwrap_or(false);
    if !has_window_ability_decl {
      stale.push("module.json5 WindowAbility (launchType multiton)");
    }
  }
  if !stale.is_empty() {
    bail!(
      "{entry_module} uses an older tauri OHOS template (missing: {}); re-run `tauri ohos init` to regenerate the generated project, then rebuild",
      stale.join(", ")
    );
  }
  Ok(())
}

/// ArkTS bridge plugin factories shipped by the split
/// `@ohos-rs/ability-plugin-*` packages (openharmony-ability #145) and
/// registered in the generated EntryAbility's `bridgePlugins` array. Each
/// entry is `(import binding, factory name, package suffix)`; the import is
/// emitted as `import { <binding> } from '@ohos-rs/ability-plugin-<suffix>'`.
/// Keep this table and the entry `oh-package.json5` dependency keys in sync
/// with `ABILITY_PLUGIN_HARS` in `project.rs`.
///
/// The coverage equals the former aggregate `allBridgePlugins` array minus the
/// plugins #145 removed upstream (`GlobalShortcutPlugin`, now bound natively by
/// tauri's global-shortcut plugin; `WebviewUrlPlugin`/`WebviewCookiePlugin`,
/// replaced by the single `WebviewSyncPlugin`) and minus the former
/// `AudioPlugin`, `NavigationPlugin`, `NotificationPlugin` and
/// `SystemStatePlugin`, which this host does not register (not part of the
/// CLI's `ABILITY_PLUGIN_HARS` set), plus `FaultInjectionPlugin`.
/// Entries are wrapped in `LazyPlugin`, but `BridgeHost.configurePlugins` still
/// calls every listed factory's `create()` to read its id and validate it, so
/// the list may only contain factories whose packages are installed and
/// resolvable (a listed factory for a missing package fails configuration).
const BRIDGE_PLUGIN_FACTORIES: &[(&str, &str, &str)] = &[
  (
    "AccessibilityPlugin",
    "AccessibilityPlugin",
    "accessibility",
  ),
  ("PermissionPlugin", "PermissionPlugin", "permission"),
  ("AppControlPlugin", "AppControlPlugin", "app-control"),
  ("FilesPlugin", "FilesPlugin", "files"),
  ("ResourcePlugin", "ResourcePlugin", "resource"),
  ("WindowPlugin", "WindowPlugin", "window"),
  ("WebviewPlugin", "WebviewPlugin", "webview"),
  ("WebviewSyncPlugin", "WebviewSyncPlugin", "webview"),
  ("UrlPlugin", "UrlPlugin", "url"),
  ("ClipboardPlugin", "ClipboardPlugin", "clipboard"),
  ("DeepLinkPlugin", "DeepLinkPlugin", "deep-link"),
  (
    "FaultInjectionPlugin",
    "FaultInjectionPlugin",
    "fault-injection",
  ),
  ("AutostartPlugin", "AutostartPlugin", "autostart"),
  ("MenuPlugin", "MenuPlugin", "menu"),
  ("StatusbarPlugin", "StatusbarPlugin", "statusbar"),
  ("AccountPlugin", "AccountPlugin", "account"),
  ("UpdaterPlugin", "UpdaterPlugin", "updater"),
];

/// Import bindings / factory names that the pre-#145 aggregate
/// `allBridgePlugins` exported but #145 removed upstream:
/// `GlobalShortcutPlugin` (now bound natively by tauri's global-shortcut
/// plugin) and the `WebviewUrlPlugin`/`WebviewCookiePlugin` pair (replaced by
/// the single `WebviewSyncPlugin`). Older generated EntryAbility files still
/// list them; their packages no longer exist, so leaving them in place fails
/// the ArkTS compile with "Cannot find name". Only the aliased binding
/// (`GlobalShortcutBridgePlugin`) is listed — a bare `GlobalShortcutPlugin` is
/// also the name of the JS-layer plugin from `@tauri/plugin-global-shortcut`,
/// which must stay.
const REMOVED_BRIDGE_PLUGIN_FACTORIES: &[&str] = &[
  "GlobalShortcutBridgePlugin",
  "WebviewUrlPlugin",
  "WebviewCookiePlugin",
];

/// Backfills the per-package `@ohos-rs/ability-plugin-*` imports and the
/// `bridgePlugins` array of a generated EntryAbility.ets with the canonical
/// bridge plugin factory list. Also migrates older generated files:
/// factories #145 removed upstream are pruned, and the pre-#145 aggregate
/// `bridgePlugins = allBridgePlugins` expression is expanded to explicit
/// `LazyPlugin` factories. Existing split-package imports are preserved; only
/// the core `@ohos-rs/ability` import is normalized down to its own exports
/// (factory bindings move to their split packages, keeping any `as` alias).
fn sync_bridge_plugin_factories(lines: &mut Vec<String>, entry_module: &str) {
  let initial_imports = collect_import_statements(lines);

  // The fork's aggregate `@ylong-rs/ohrs-ability` HAR ships `allBridgePlugins`
  // covering every bridge plugin it contains; the generated EntryAbility
  // imports it and assigns `bridgePlugins = allBridgePlugins`, so there is no
  // per-package factory list to backfill or migrate.
  let aggregate_stmts: Vec<ImportStatement> = initial_imports
    .iter()
    .filter(|stmt| stmt.module.as_deref() == Some("@ylong-rs/ohrs-ability"))
    .cloned()
    .collect();
  if !aggregate_stmts.is_empty() {
    let imports_all_bridge_plugins = aggregate_stmts.iter().any(|stmt| {
      stmt.named_specs.iter().any(|spec| {
        let (imported, local) = spec_names(spec);
        imported == "allBridgePlugins" || local == "allBridgePlugins"
      })
    });
    let uses_aggregate = code_shapes(lines)
      .iter()
      .any(|code| is_legacy_aggregate_code(code));
    if imports_all_bridge_plugins && uses_aggregate {
      return;
    }
    log::warn!(
      "{entry_module}/EntryAbility.ets imports '@ylong-rs/ohrs-ability' but does not assign `bridgePlugins = allBridgePlugins`; skipping bridge plugin sync — re-run `tauri ohos init` to regenerate"
    );
    return;
  }

  let core_stmts: Vec<ImportStatement> = initial_imports
    .iter()
    .filter(|stmt| stmt.module.as_deref() == Some("@ohos-rs/ability"))
    .cloned()
    .collect();
  if core_stmts.is_empty() {
    log::warn!(
      "{entry_module}/EntryAbility.ets has no '@ohos-rs/ability' import; it predates the bridge plugin architecture — re-run `tauri ohos init` to regenerate"
    );
    return;
  }

  let initial_shapes = code_shapes(lines);
  let has_legacy_aggregate = initial_shapes
    .iter()
    .any(|code| is_legacy_aggregate_code(code));
  let array_open = initial_shapes
    .iter()
    .position(|code| is_bridge_array_open_code(code));
  if !has_legacy_aggregate && array_open.is_none() {
    log::warn!(
      "{entry_module}/EntryAbility.ets has no `bridgePlugins` array; it predates the bridge plugin architecture — re-run `tauri ohos init` to regenerate"
    );
    return;
  }
  // Validate the array shape before mutating anything. A single-line array
  // (`public bridgePlugins = [];`) is not an open line, and an open line with
  // no matching closing `]` at the same indentation is left untouched rather
  // than partially rewriting imports and giving up.
  if let Some(open) = array_open {
    if bridge_array_close(lines, open).is_none() {
      log::warn!(
        "{entry_module}/EntryAbility.ets has a malformed `bridgePlugins` array; skipping bridge plugin sync"
      );
      return;
    }
  }

  // Only named `{ ... }` imports can be normalized safely; leave namespace,
  // default and side-effect core imports untouched.
  let named_core: Vec<ImportStatement> = core_stmts
    .iter()
    .filter(|stmt| stmt.named_specs.is_empty() == false)
    .cloned()
    .collect();
  if named_core.is_empty() {
    log::warn!(
      "{entry_module}/EntryAbility.ets has no named `{{ ... }}` '@ohos-rs/ability' import; skipping bridge plugin sync"
    );
    return;
  }

  // (factory binding, local alias, split package module)
  let mut factory_aliases: Vec<(String, String, String)> = Vec::new();
  let mut removed_locals: Vec<String> = Vec::new();
  let mut specs: Vec<String> = Vec::new();
  for stmt in &named_core {
    for spec in &stmt.named_specs {
      let (imported, local) = spec_names(spec);
      if imported == "allBridgePlugins" || local == "allBridgePlugins" {
        continue;
      }
      if REMOVED_BRIDGE_PLUGIN_FACTORIES.contains(&imported)
        || REMOVED_BRIDGE_PLUGIN_FACTORIES.contains(&local)
      {
        if local != imported {
          removed_locals.push(local.to_string());
        }
        continue;
      }
      if let Some((binding, _factory, package)) = BRIDGE_PLUGIN_FACTORIES
        .iter()
        .find(|(binding, _, _)| *binding == imported)
      {
        let module = format!("@ohos-rs/ability-plugin-{package}");
        factory_aliases.push(((*binding).to_string(), local.to_string(), module));
        continue;
      }
      let type_only = stmt.type_only || spec_is_type_only(spec);
      let mut kept = if local == imported {
        imported.to_string()
      } else {
        format!("{imported} as {local}")
      };
      if type_only {
        kept = format!("type {kept}");
      }
      if !specs.contains(&kept) {
        specs.push(kept);
      }
    }
  }
  // The generated factories wrap each plugin in LazyPlugin from the core.
  // Drop a type-only binding for the canonical local name, then ensure the
  // value binding is present once, so the normalized import block never has
  // both `LazyPlugin` and `type LazyPlugin`.
  let has_value_lazy_plugin = specs.iter().any(|spec| {
    let (imported, local) = spec_names(spec);
    imported == "LazyPlugin" && local == "LazyPlugin" && !spec_is_type_only(spec)
  });
  specs.retain(|spec| {
    let (_, local) = spec_names(spec);
    !(spec_is_type_only(spec) && local == "LazyPlugin")
  });
  if !has_value_lazy_plugin {
    specs.push("LazyPlugin".to_string());
  }

  // Default bindings carried by a mixed `import Default, { ... }` core
  // statement must survive the rewrite (the default export stays available).
  // Statement-level `import type` is preserved alongside the binding.
  let mut defaults: Vec<(String, bool)> = Vec::new();
  for stmt in &named_core {
    let text = lines[stmt.start..=stmt.end].join("\n");
    let code = strip_comments(&text);
    if let Some(default) = import_default_binding(&code) {
      if !defaults.iter().any(|(existing, _)| existing == &default) {
        defaults.push((default, stmt.type_only));
      }
    }
  }

  // Replace all named core imports with one normalized statement at the first
  // position (older files can carry more than one core import line). Drain
  // the later ranges first so earlier indices stay valid.
  let rendered = render_ability_import(&specs, &defaults);
  let first = &named_core[0];
  for stmt in named_core[1..].iter().rev() {
    lines.drain(stmt.start..=stmt.end);
  }
  lines.splice(first.start..=first.end, rendered.iter().cloned());

  // Obsolete factory bindings can also linger in per-plugin imports from
  // intermediate generations; drop them there too and remember their local
  // bindings so any factory entries referencing them are pruned as well.
  removed_locals.extend(prune_obsolete_split_imports(
    lines,
    REMOVED_BRIDGE_PLUGIN_FACTORIES,
  ));

  // Expand the pre-#145 aggregate into explicit lazy factories in place.
  if has_legacy_aggregate {
    let shapes = code_shapes(lines);
    if let Some(idx) = shapes
      .iter()
      .position(|code| is_legacy_aggregate_code(code))
    {
      let line = lines[idx].clone();
      let indent: String = line.chars().take_while(|c| c.is_whitespace()).collect();
      let marker = "bridgePlugins = allBridgePlugins";
      let code = shapes[idx].trim_start();
      let prefix = match code.trim_end().rfind(marker) {
        Some(pos) => {
          let modifier = code[..pos].trim_end();
          if modifier.is_empty() {
            format!("{indent}bridgePlugins")
          } else {
            format!("{indent}{modifier} bridgePlugins")
          }
        }
        None => format!("{indent}public bridgePlugins"),
      };
      let trailing_semicolon = shapes[idx].trim_end().ends_with(';');
      let mut replacement = vec![format!("{prefix} = [")];
      replacement.extend(
        BRIDGE_PLUGIN_FACTORIES
          .iter()
          .map(|(binding, _, _)| format!("{indent}  new LazyPlugin(() => new {binding}()),")),
      );
      replacement.push(if trailing_semicolon {
        format!("{indent}];")
      } else {
        format!("{indent}]")
      });
      lines.splice(idx..=idx, replacement);
    }
  }

  let mut shapes = code_shapes(lines);
  let Some(array_open) = shapes
    .iter()
    .position(|code| is_bridge_array_open_code(code))
  else {
    log::warn!(
      "{entry_module}/EntryAbility.ets has a malformed `bridgePlugins` array; skipping bridge plugin sync"
    );
    return;
  };
  let Some(mut array_close) = bridge_array_close_in_shapes(lines, &shapes, array_open) else {
    log::warn!(
      "{entry_module}/EntryAbility.ets has a malformed `bridgePlugins` array; skipping bridge plugin sync"
    );
    return;
  };

  // Prune obsolete factory entries inside the array (live code only; multi-line
  // block comments and strings are left alone). Entries may wrap across lines
  // or share a line with a healthy entry, so removal works on entry spans.
  let mut obsolete_names: Vec<String> = REMOVED_BRIDGE_PLUGIN_FACTORIES
    .iter()
    .map(|factory| (*factory).to_string())
    .collect();
  for local in &removed_locals {
    if !obsolete_names.iter().any(|existing| existing == local) {
      obsolete_names.push(local.clone());
    }
  }
  let mut body: Vec<String> = lines[array_open + 1..array_close].to_vec();
  let removed = prune_obsolete_array_entries(&mut body, &obsolete_names);
  if !removed.is_empty() {
    for entry in &removed {
      log::info!("Removing obsolete EntryAbility bridgePlugins entry: {entry}");
    }
    lines.splice(array_open + 1..array_close, body);
    shapes = code_shapes(lines);
    if let Some(close) = bridge_array_close_in_shapes(lines, &shapes, array_open) {
      array_close = close;
    }
  }

  // Alias bindings already present in split-package imports also satisfy a
  // factory (e.g. `import { PermissionPlugin as P } from '...permission'`).
  for stmt in collect_import_statements(lines) {
    let Some(module) = stmt.module.as_deref() else {
      continue;
    };
    if !module.starts_with("@ohos-rs/ability-plugin-") {
      continue;
    }
    for spec in &stmt.named_specs {
      let (imported, local) = spec_names(spec);
      if imported != local
        && BRIDGE_PLUGIN_FACTORIES
          .iter()
          .any(|(binding, _, _)| *binding == imported)
      {
        factory_aliases.push((imported.to_string(), local.to_string(), module.to_string()));
      }
    }
  }

  let array_body_shapes = &shapes[array_open + 1..array_close];
  let mut present_factories: Vec<&str> = Vec::new();
  for (binding, factory, _package) in BRIDGE_PLUGIN_FACTORIES {
    let mut locals = vec![(*binding).to_string()];
    for (alias_binding, local, _module) in &factory_aliases {
      if alias_binding == binding && !locals.contains(local) {
        locals.push(local.clone());
      }
    }
    if locals.iter().any(|local| {
      array_body_shapes
        .iter()
        .any(|code| code_contains_new_call_in_code(code, local))
    }) {
      present_factories.push(factory);
    }
  }

  let entry_indent = (array_open + 1..array_close)
    .find(|&idx| !shapes[idx].trim().is_empty())
    .map(|idx| {
      lines[idx]
        .chars()
        .take_while(|c| c.is_whitespace())
        .collect::<String>()
    })
    .unwrap_or_else(|| {
      let open_indent: String = lines[array_open]
        .chars()
        .take_while(|c| c.is_whitespace())
        .collect();
      format!("{open_indent}  ")
    });
  let mut additions = Vec::new();
  for (binding, factory, _package) in BRIDGE_PLUGIN_FACTORIES {
    if present_factories.contains(factory) {
      continue;
    }
    log::info!("Adding EntryAbility bridgePlugins entry for '{factory}'");
    additions.push(format!(
      "{entry_indent}new LazyPlugin(() => new {binding}()),"
    ));
  }
  lines.splice(array_close..array_close, additions);

  // Ensure the split-package imports for every factory referenced by the
  // array (canonical binding or preserved alias). Never add an import whose
  // local name is already bound elsewhere in the file: that would be a
  // duplicate identifier for the ArkTS compiler.
  let shapes = code_shapes(lines);
  let Some(array_open) = shapes
    .iter()
    .position(|code| is_bridge_array_open_code(code))
  else {
    return;
  };
  let Some(array_close) = bridge_array_close_in_shapes(lines, &shapes, array_open) else {
    return;
  };
  let array_body_shapes = &shapes[array_open + 1..array_close];
  let all_imports = collect_import_statements(lines);
  let mut bound_locals: Vec<(String, Option<String>)> = all_imports
    .iter()
    .flat_map(|stmt| {
      stmt
        .local_names
        .iter()
        .map(|local| (local.clone(), stmt.module.clone()))
    })
    .collect();
  let mut new_imports: Vec<String> = Vec::new();
  for (binding, _factory, package) in BRIDGE_PLUGIN_FACTORIES {
    let module = format!("@ohos-rs/ability-plugin-{package}");
    let mut candidates: Vec<(String, String)> = vec![((*binding).to_string(), module.clone())];
    for (alias_binding, local, alias_module) in &factory_aliases {
      if alias_binding == binding && !candidates.iter().any(|(existing, _)| existing == local) {
        candidates.push((local.clone(), alias_module.clone()));
      }
    }
    for (local, candidate_module) in candidates {
      if !array_body_shapes
        .iter()
        .any(|code| code_contains_new_call_in_code(code, &local))
      {
        continue;
      }
      match existing_binding(&bound_locals, &local, &candidate_module) {
        ExistingBinding::SameModule => continue,
        ExistingBinding::OtherModule => {
          log::warn!(
            "{entry_module}/EntryAbility.ets already binds '{local}' outside '{candidate_module}'; skipping bridge import"
          );
          continue;
        }
        ExistingBinding::None => {}
      }
      let spec = if local == *binding {
        (*binding).to_string()
      } else {
        format!("{binding} as {local}")
      };
      bound_locals.push((local, Some(candidate_module.clone())));
      new_imports.push(format!("import {{ {spec} }} from '{candidate_module}'"));
    }
  }

  if !new_imports.is_empty() {
    let core_insert_after = collect_import_statements(lines)
      .iter()
      .filter(|stmt| stmt.module.as_deref() == Some("@ohos-rs/ability"))
      .map(|stmt| stmt.end)
      .min();
    if let Some(core_end) = core_insert_after {
      lines.splice(core_end + 1..core_end + 1, new_imports);
    }
  }
}

#[derive(Clone)]
struct ImportStatement {
  start: usize,
  end: usize,
  module: Option<String>,
  named_specs: Vec<String>,
  local_names: Vec<String>,
  type_only: bool,
}

#[derive(Debug, PartialEq, Eq)]
enum ExistingBinding {
  None,
  SameModule,
  OtherModule,
}

fn existing_binding(
  bound: &[(String, Option<String>)],
  local: &str,
  module: &str,
) -> ExistingBinding {
  let mut found_other = false;
  for (name, bound_module) in bound {
    if name == local {
      if bound_module.as_deref() == Some(module) {
        return ExistingBinding::SameModule;
      }
      found_other = true;
    }
  }
  if found_other {
    ExistingBinding::OtherModule
  } else {
    ExistingBinding::None
  }
}

/// Scans code while removing comments. When `blank_strings` is true,
/// string/template literal contents are replaced by spaces (the quote
/// characters stay) so identifier-shaped checks cannot match string data; when
/// false, literal contents are preserved so quoted values such as plugin names
/// can still be matched. `in_block` carries multi-line `/* ... */` comment
/// state across line-by-line calls.
fn scan_code(text: &str, in_block: &mut bool, blank_strings: bool) -> String {
  let mut out = String::with_capacity(text.len());
  let mut chars = text.chars().peekable();
  let mut quote: Option<char> = None;
  while let Some(c) = chars.next() {
    if *in_block {
      if c == '*' && chars.peek() == Some(&'/') {
        chars.next();
        *in_block = false;
        out.push(' ');
      } else if c == '\n' {
        out.push('\n');
      }
      continue;
    }
    if let Some(q) = quote {
      if blank_strings {
        if c == '\\' {
          out.push(' ');
          if chars.peek().is_some() {
            chars.next();
            out.push(' ');
          }
          continue;
        }
        if c == q {
          quote = None;
          out.push(c);
        } else {
          out.push(' ');
        }
      } else {
        out.push(c);
        if c == '\\' {
          if let Some(&next) = chars.peek() {
            out.push(next);
            chars.next();
          }
          continue;
        }
        if c == q {
          quote = None;
        }
      }
      continue;
    }
    if c == '\'' || c == '"' || c == '`' {
      quote = Some(c);
      out.push(c);
      continue;
    }
    if c == '/' && chars.peek() == Some(&'/') {
      while let Some(&next) = chars.peek() {
        if next == '\n' {
          break;
        }
        chars.next();
      }
    } else if c == '/' && chars.peek() == Some(&'*') {
      chars.next();
      *in_block = true;
      out.push(' ');
    } else {
      out.push(c);
    }
  }
  out
}

/// Comment- and string-free code shapes for every line, carrying block-comment
/// state across line boundaries.
fn code_shapes(lines: &[String]) -> Vec<String> {
  let mut in_block = false;
  lines
    .iter()
    .map(|line| scan_code(line, &mut in_block, true))
    .collect()
}

/// Comment-free lines that keep string literals intact (for matching quoted
/// values such as `STATIC_PLUGINS.set('name', ...)`), with block-comment state
/// carried across lines.
fn comment_free_lines(lines: &[String]) -> Vec<String> {
  let mut in_block = false;
  lines
    .iter()
    .map(|line| scan_code(line, &mut in_block, false))
    .collect()
}

fn is_bridge_array_open_code(code: &str) -> bool {
  const MARKER: &str = "bridgePlugins = [";
  let trimmed = code.trim_end();
  let Some(idx) = trimmed.rfind(MARKER) else {
    return false;
  };
  let before_ok = trimmed[..idx]
    .chars()
    .next_back()
    .map_or(true, |c| !is_ident_char(c) && c != '.');
  before_ok && idx + MARKER.len() == trimmed.len()
}

fn is_legacy_aggregate_code(code: &str) -> bool {
  const MARKER: &str = "bridgePlugins = allBridgePlugins";
  let trimmed = code.trim().trim_end_matches(';').trim_end();
  let Some(idx) = trimmed.rfind(MARKER) else {
    return false;
  };
  let before_ok = trimmed[..idx]
    .chars()
    .next_back()
    .map_or(true, |c| !is_ident_char(c) && c != '.');
  before_ok && idx + MARKER.len() == trimmed.len()
}

/// Inclusive line index of the closing `]` matching the array opened at
/// `open`: a line whose code shape is `]` (optionally followed by `;`) at the
/// opener's indentation or less.
fn bridge_array_close_in_shapes(lines: &[String], shapes: &[String], open: usize) -> Option<usize> {
  let open_indent = lines[open]
    .chars()
    .take_while(|c| c.is_whitespace())
    .count();
  let mut i = open + 1;
  while i < lines.len() {
    let code = &shapes[i];
    if code.trim().trim_end_matches(';').trim() == "]" {
      let indent = lines[i].chars().take_while(|c| c.is_whitespace()).count();
      if indent <= open_indent {
        return Some(i);
      }
    }
    i += 1;
  }
  None
}

fn bridge_array_close(lines: &[String], open: usize) -> Option<usize> {
  let shapes = code_shapes(lines);
  bridge_array_close_in_shapes(lines, &shapes, open)
}

/// Byte-length-preserving code mask: comment and string contents become
/// spaces of the same UTF-8 byte width (newlines kept) so byte offsets line up
/// with the source text, including non-ASCII comments and string literals.
fn mask_code_text(text: &str) -> String {
  fn push_masked(out: &mut String, c: char) {
    if c == '\n' {
      out.push('\n');
    } else {
      out.extend(std::iter::repeat(' ').take(c.len_utf8()));
    }
  }

  let mut out = String::with_capacity(text.len());
  let mut in_block = false;
  let mut quote: Option<char> = None;
  let mut chars = text.chars().peekable();
  while let Some(c) = chars.next() {
    if in_block {
      if c == '*' && chars.peek() == Some(&'/') {
        chars.next();
        in_block = false;
        out.push_str("  ");
      } else {
        push_masked(&mut out, c);
      }
      continue;
    }
    if let Some(q) = quote {
      if c == '\\' {
        push_masked(&mut out, c);
        if let Some(next) = chars.next() {
          push_masked(&mut out, next);
        }
        continue;
      }
      if c == q {
        quote = None;
        out.push(c);
      } else {
        push_masked(&mut out, c);
      }
      continue;
    }
    if c == '\'' || c == '"' || c == '`' {
      quote = Some(c);
      out.push(c);
    } else if c == '/' && chars.peek() == Some(&'/') {
      chars.next();
      out.push_str("  ");
      for next in chars.by_ref() {
        if next == '\n' {
          out.push('\n');
          break;
        }
        push_masked(&mut out, next);
      }
    } else if c == '/' && chars.peek() == Some(&'*') {
      chars.next();
      in_block = true;
      out.push_str("  ");
    } else {
      out.push(c);
    }
  }
  out
}

/// Byte ranges of `new <local> (` calls in `code` (already comment/string-free
/// for the caller's needs), tolerating whitespace/newlines between the keyword,
/// the identifier, and the opening parenthesis.
fn find_new_call_spans(code: &str, local: &str) -> Vec<(usize, usize)> {
  let mut spans = Vec::new();
  if local.is_empty() {
    return spans;
  }
  for (idx, _) in code.match_indices("new") {
    if code[..idx].chars().next_back().is_some_and(is_ident_char) {
      continue;
    }
    let after_new = idx + "new".len();
    let rest = &code[after_new..];
    let Some(first) = rest.chars().next() else {
      continue;
    };
    if !first.is_whitespace() {
      continue;
    }
    let trimmed = rest.trim_start();
    let name_start = after_new + (rest.len() - trimmed.len());
    let Some(after_name) = trimmed.strip_prefix(local) else {
      continue;
    };
    if after_name.chars().next().is_some_and(is_ident_char) {
      continue;
    }
    let tail = &code[name_start + local.len()..];
    let tail_trimmed = tail.trim_start();
    if tail_trimmed.starts_with('(') {
      let open = name_start + local.len() + (tail.len() - tail_trimmed.len());
      spans.push((idx, open + 1));
    }
  }
  spans
}

/// Removes obsolete `new <name>(` entries from the bridgePlugins array body.
/// Handles entries wrapped across lines, whitespace around the call tokens,
/// and arrays with several entries on one line, leaving healthy entries intact.
/// Returns the removed entries' trimmed text (the caller logs it through the
/// returned list).
fn prune_obsolete_array_entries(
  body: &mut Vec<String>,
  obsolete: &[String],
) -> Vec<String> {
  let text = body.join("\n");
  let mask = mask_code_text(&text);
  let mut matches: Vec<(usize, usize)> = Vec::new();
  for name in obsolete {
    if name.is_empty() {
      continue;
    }
    for (idx, end) in find_new_call_spans(&mask, name) {
      if !matches.iter().any(|(s, e)| idx >= *s && end <= *e) {
        matches.push((idx, end));
      }
    }
  }
  if matches.is_empty() {
    return Vec::new();
  }

  // Split the array body into top-level comma-separated entry segments.
  let mut segments: Vec<(usize, usize, usize)> = Vec::new(); // (start, end_excl_comma, after_comma)
  let mut depth = 0i32;
  let mut seg_start = 0usize;
  let mut chars = mask.char_indices().peekable();
  while let Some((idx, c)) = chars.next() {
    match c {
      '(' | '[' | '{' => depth += 1,
      ')' | ']' | '}' => depth -= 1,
      ',' if depth == 0 => {
        let after = idx + 1;
        segments.push((seg_start, idx, after));
        seg_start = after;
      }
      _ => {}
    }
  }
  if seg_start < text.len() {
    segments.push((seg_start, text.len(), text.len()));
  }

  let mut ranges: Vec<(usize, usize)> = Vec::new();
  let mut removed = Vec::new();
  for (s, e, after) in segments {
    if !matches.iter().any(|(ms, me)| *ms >= s && *me <= e) {
      continue;
    }
    if text[s..e].trim().is_empty() {
      continue;
    }
    removed.push(text[s..e].trim().to_string());
    let line_start = text[..s].rfind('\n').map_or(0, |pos| pos + 1);
    let tail_end = text[after..].find('\n').map_or(text.len(), |pos| after + pos + 1);
    if text[line_start..s].trim().is_empty() && text[after..tail_end].trim().is_empty() {
      ranges.push((line_start, tail_end));
    } else {
      // Keep the segment's leading whitespace (the line indentation when the
      // removed entry opens the line) and delete from its first non-space.
      let mut fs = s;
      while fs < e && text.as_bytes()[fs].is_ascii_whitespace() {
        fs += 1;
      }
      let mut re = after;
      while re < text.len() && (text.as_bytes()[re] == b' ' || text.as_bytes()[re] == b'\t') {
        re += 1;
      }
      ranges.push((fs, re));
    }
  }
  ranges.sort_by(|a, b| b.0.cmp(&a.0));
  let mut updated = text.clone();
  for (s, e) in ranges {
    if e <= updated.len() {
      updated.replace_range(s..e, "");
    }
  }
  *body = updated.split('\n').map(|l| l.to_string()).collect();
  removed
}

/// True when a comment-free line contains a `STATIC_PLUGINS.set('<name>',`
/// registration in code (outside string literals, with an identifier boundary
/// before the receiver) anywhere on it — lines can hold more than one
/// registration.
fn line_has_static_plugin_reg(code: &str, name: &str) -> bool {
  const MARKER: &str = "STATIC_PLUGINS.set(";
  let mut quote: Option<char> = None;
  let mut escaped = false;
  for (pos, c) in code.char_indices() {
    if let Some(q) = quote {
      if escaped {
        escaped = false;
      } else if c == '\\' {
        escaped = true;
      } else if c == q {
        quote = None;
      }
      continue;
    }
    if c == '\'' || c == '"' || c == '`' {
      quote = Some(c);
      continue;
    }
    if !code[pos..].starts_with(MARKER) {
      continue;
    }
    let prev_ok = code[..pos]
      .chars()
      .next_back()
      .map_or(true, |prev| !is_ident_char(prev) && prev != '.');
    if !prev_ok {
      continue;
    }
    let rest = code[pos + MARKER.len()..].trim_start();
    if rest.starts_with(&format!("'{name}'")) || rest.starts_with(&format!("\"{name}\"")) {
      return true;
    }
  }
  false
}

/// True when `code` (already comment/string-free for the line) contains a
/// `new <local> (` call token, tolerating whitespace/newlines around the
/// keyword, identifier, and parenthesis.
fn code_contains_new_call_in_code(code: &str, local: &str) -> bool {
  !find_new_call_spans(code, local).is_empty()
}

fn import_default_binding(code: &str) -> Option<String> {
  let before_from = match find_from_keyword(code) {
    Some(idx) => &code[..idx],
    None => return None,
  };
  let rest = before_from
    .trim_start()
    .strip_prefix("import")?
    .trim_start();
  let rest = match rest.strip_prefix("type") {
    Some(after)
      if after
        .chars()
        .next()
        .map_or(false, |c| c.is_whitespace() || c == '{') =>
    {
      after.trim_start()
    }
    _ => rest,
  };
  let head = rest.split(|c| c == '{' || c == '*').next()?.trim();
  let head = head.trim_end_matches(',').trim();
  if head.is_empty() || !head.chars().all(is_ident_char) {
    return None;
  }
  let first = head.chars().next()?;
  if first.is_alphabetic() || first == '_' || first == '$' {
    Some(head.to_string())
  } else {
    None
  }
}

fn is_import_line(line: &str) -> bool {
  let trimmed = line.trim_start();
  let Some(rest) = trimmed.strip_prefix("import") else {
    return false;
  };
  match rest.chars().next() {
    Some(c) => c.is_whitespace() || matches!(c, '{' | '*' | '\'' | '"'),
    None => false,
  }
}

fn is_ident_char(c: char) -> bool {
  c.is_alphanumeric() || c == '_' || c == '$'
}

fn is_side_effect_import(trimmed: &str) -> bool {
  let Some(rest) = trimmed.strip_prefix("import") else {
    return false;
  };
  let rest = rest.trim_start();
  rest.starts_with('\'') || rest.starts_with('"')
}

/// Returns the inclusive last line index of the `import` statement starting
/// at `start`, handling single-line and multi-line statements and both quote
/// styles. `None` when the line is not a complete import statement.
fn import_statement_end(lines: &[String], start: usize) -> Option<usize> {
  if !is_import_line(lines.get(start)?) {
    return None;
  }
  let mut end = start;
  let mut in_block = false;
  loop {
    let code = scan_code(&lines[end], &mut in_block, false);
    let trimmed = code.trim();
    if find_from_keyword(&code).is_some() || (end == start && is_side_effect_import(trimmed)) {
      return Some(end);
    }
    if end + 1 >= lines.len() || is_import_line(&lines[end + 1]) || trimmed.ends_with(';') {
      return None;
    }
    end += 1;
  }
}

fn quoted_module(rest: &str) -> Option<String> {
  let rest = rest.trim_start();
  if !(rest.starts_with('\'') || rest.starts_with('"')) {
    return None;
  }
  let quote = rest.as_bytes()[0] as char;
  let inner = &rest[1..];
  inner.find(quote).map(|end| inner[..end].to_string())
}

/// Finds the `from` keyword followed by a quoted module specifier, ignoring
/// comments and identifiers that merely contain `from`. Allows `from` to be
/// glued to a preceding `}` or following quote (`}from'x'`).
fn find_from_keyword(code: &str) -> Option<usize> {
  for (idx, _) in code.match_indices("from") {
    let prev_ok = code[..idx]
      .chars()
      .next_back()
      .map_or(true, |c| !is_ident_char(c));
    if !prev_ok {
      continue;
    }
    let after = idx + 4;
    let next_ok = code[after..]
      .chars()
      .next()
      .map_or(false, |c| !is_ident_char(c));
    if !next_ok {
      continue;
    }
    if quoted_module(&code[after..]).is_some() {
      return Some(idx);
    }
  }
  None
}

/// Extracts the module specifier from an import statement text.
fn import_module(text: &str) -> Option<String> {
  let code = strip_comments(text);
  if let Some(idx) = find_from_keyword(&code) {
    if let Some(module) = quoted_module(&code[idx + 4..]) {
      return Some(module);
    }
  }
  let trimmed = code.trim_start();
  let rest = trimmed.strip_prefix("import")?.trim_start();
  if rest.starts_with('\'') || rest.starts_with('"') {
    quoted_module(rest)
  } else {
    None
  }
}

/// Removes line (`//`) and block (`/* */`) comments from import text while
/// leaving quoted string contents intact, so commented-out bindings are not
/// parsed as imports and comments are not re-emitted in normalized output.
fn strip_comments(text: &str) -> String {
  let mut in_block = false;
  scan_code(text, &mut in_block, false)
}

fn parse_import_specs(code: &str) -> Vec<String> {
  let Some(open) = code.find('{') else {
    return Vec::new();
  };
  let Some(close) = code.rfind('}') else {
    return Vec::new();
  };
  if close <= open {
    return Vec::new();
  }
  code[open + 1..close]
    .split(',')
    .map(|part| part.split_whitespace().collect::<Vec<_>>().join(" "))
    .filter(|part| !part.is_empty())
    .collect()
}

fn import_has_named_specifiers(code: &str) -> bool {
  let Some(open) = code.find('{') else {
    return false;
  };
  match find_from_keyword(code) {
    Some(from) => open < from && code[open..].contains('}'),
    None => code.contains('}'),
  }
}

/// Splits a named import specifier into `(imported name, local binding)`.
fn spec_names(spec: &str) -> (&str, &str) {
  let mut parts = spec.split_whitespace();
  let mut first = parts.next().unwrap_or("");
  if first == "type" {
    first = parts.next().unwrap_or("");
  }
  let mut expect_as = false;
  let mut local = first;
  for part in parts {
    if part == "as" {
      expect_as = true;
      continue;
    }
    if expect_as {
      local = part;
      expect_as = false;
    }
  }
  (first, local)
}

fn spec_is_type_only(spec: &str) -> bool {
  spec.split_whitespace().next() == Some("type")
}

fn strip_type_keyword(spec: &str) -> &str {
  spec
    .trim_start()
    .strip_prefix("type")
    .map(str::trim_start)
    .unwrap_or(spec)
}

fn import_statement_is_type_only(code: &str) -> bool {
  let Some(before_from) = find_from_keyword(code).map(|idx| &code[..idx]) else {
    return false;
  };
  let Some(rest) = before_from.trim_start().strip_prefix("import") else {
    return false;
  };
  rest.trim_start().strip_prefix("type").is_some_and(|after| {
    after
      .chars()
      .next()
      .map_or(false, |c| c.is_whitespace() || c == '{')
  })
}

fn import_binding_locals(code: &str) -> Vec<String> {
  let mut locals: Vec<String> = parse_import_specs(code)
    .iter()
    .map(|spec| spec_names(spec).1.to_string())
    .filter(|name| !name.is_empty())
    .collect();
  let before_from = match find_from_keyword(code) {
    Some(idx) => &code[..idx],
    None => return locals,
  };
  let rest = before_from
    .trim_start()
    .strip_prefix("import")
    .unwrap_or(before_from)
    .trim_start();
  let rest = match rest.strip_prefix("type") {
    Some(after)
      if after
        .chars()
        .next()
        .map_or(false, |c| c.is_whitespace() || c == '{') =>
    {
      after.trim_start()
    }
    _ => rest,
  };
  if let Some(star) = rest.find('*') {
    let default = rest[..star].trim().trim_end_matches(',').trim();
    if !default.is_empty()
      && default.chars().all(is_ident_char)
      && !locals.iter().any(|existing| existing == default)
    {
      locals.push(default.to_string());
    }
    let after = rest[star + 1..].trim_start();
    if let Some(after_as) = after.strip_prefix("as") {
      if let Some(name) = after_as.split_whitespace().next() {
        if !locals.iter().any(|existing| existing == name) {
          locals.push(name.to_string());
        }
      }
    }
  } else if let Some(head) = rest.split('{').next() {
    let default = head.trim().trim_end_matches(',').trim();
    if !default.is_empty()
      && default.chars().all(is_ident_char)
      && !locals.iter().any(|existing| existing == default)
    {
      locals.push(default.to_string());
    }
  }
  locals
}

fn collect_import_statements(lines: &[String]) -> Vec<ImportStatement> {
  let mut statements = Vec::new();
  let mut i = 0;
  let mut in_block = false;
  while i < lines.len() {
    let was_in_block = in_block;
    let _ = scan_code(&lines[i], &mut in_block, false);
    if was_in_block || !is_import_line(&lines[i]) {
      i += 1;
      continue;
    }
    if let Some(end) = import_statement_end(lines, i) {
      let text = lines[i..=end].join("\n");
      let code = strip_comments(&text);
      let named_specs = if import_has_named_specifiers(&code) {
        parse_import_specs(&code)
      } else {
        Vec::new()
      };
      statements.push(ImportStatement {
        start: i,
        end,
        module: import_module(&text),
        named_specs,
        local_names: import_binding_locals(&code),
        type_only: import_statement_is_type_only(&code),
      });
      // Carry the outer block-comment state across the skipped continuation
      // lines so a comment opening on line `i` closes before the next import.
      for skipped in &lines[i + 1..=end] {
        let _ = scan_code(skipped, &mut in_block, false);
      }
      i = end + 1;
    } else {
      i += 1;
    }
  }
  statements
}

/// Drops obsolete factory bindings from `@ohos-rs/ability-plugin-*` import
/// statements, removing the statement when no binding remains. Returns the
/// local binding names that were removed so factory array entries referencing
/// them can be pruned too.
fn prune_obsolete_split_imports(lines: &mut Vec<String>, obsolete: &[&str]) -> Vec<String> {
  let statements = collect_import_statements(lines);
  let mut removed_locals: Vec<String> = Vec::new();
  for stmt in statements.into_iter().rev() {
    let Some(module) = stmt.module.clone() else {
      continue;
    };
    if !module.starts_with("@ohos-rs/ability-plugin-") {
      continue;
    }
    let kept: Vec<String> = stmt
      .named_specs
      .iter()
      .filter(|spec| {
        let (imported, local) = spec_names(spec);
        !obsolete.contains(&imported) && !obsolete.contains(&local)
      })
      .cloned()
      .collect();
    let statement_text = lines[stmt.start..=stmt.end].join("\n");
    let statement_code = strip_comments(&statement_text);
    let default_binding = import_default_binding(&statement_code);
    let removed_default = default_binding
      .as_deref()
      .filter(|name| obsolete.contains(name));
    let kept_default = default_binding
      .as_deref()
      .filter(|name| !obsolete.contains(name));
    if kept.len() == stmt.named_specs.len() && removed_default.is_none() {
      continue;
    }
    for spec in &stmt.named_specs {
      let (imported, local) = spec_names(spec);
      if (obsolete.contains(&imported) || obsolete.contains(&local))
        && !removed_locals.iter().any(|existing| existing == local)
      {
        removed_locals.push(local.to_string());
      }
    }
    if let Some(name) = removed_default {
      if !removed_locals.iter().any(|existing| existing == name) {
        removed_locals.push(name.to_string());
      }
    }
    let removed_specs: Vec<String> = stmt
      .named_specs
      .iter()
      .filter(|spec| {
        let (imported, local) = spec_names(spec);
        obsolete.contains(&imported) || obsolete.contains(&local)
      })
      .cloned()
      .collect();
    log::info!(
      "Removing obsolete EntryAbility import binding(s) from '{module}': {}",
      removed_specs.join(", ")
    );
    let type_keyword = if stmt.type_only { "type " } else { "" };
    let rendered: Vec<String> = match (kept_default, kept.is_empty()) {
      (Some(default), true) => {
        vec![format!("import {type_keyword}{default} from '{module}'")]
      }
      (Some(default), false) => {
        vec![format!(
          "import {type_keyword}{default}, {{ {} }} from '{module}'",
          kept.join(", ")
        )]
      }
      (None, false) => {
        vec![format!(
          "import {type_keyword}{{ {} }} from '{module}'",
          kept.join(", ")
        )]
      }
      (None, true) => Vec::new(),
    };
    lines.splice(stmt.start..=stmt.end, rendered);
  }
  removed_locals
}

fn render_ability_import(specs: &[String], defaults: &[(String, bool)]) -> Vec<String> {
  let mut out = Vec::new();
  let value_specs: Vec<&str> = specs
    .iter()
    .filter(|spec| !spec_is_type_only(spec))
    .map(String::as_str)
    .collect();
  let type_specs: Vec<&str> = specs
    .iter()
    .filter(|spec| spec_is_type_only(spec))
    .map(String::as_str)
    .collect();
  let value_defaults: Vec<&str> = defaults
    .iter()
    .filter(|(_, type_only)| !type_only)
    .map(|(name, _)| name.as_str())
    .collect();
  let type_defaults: Vec<&str> = defaults
    .iter()
    .filter(|(_, type_only)| *type_only)
    .map(|(name, _)| name.as_str())
    .collect();

  if !value_specs.is_empty() {
    let (first_default, extra_defaults) = match value_defaults.split_first() {
      Some((first, extra)) => (Some(*first), extra),
      None => (None, &[][..]),
    };
    out.push(match first_default {
      Some(default) => format!("import {default}, {{"),
      None => "import {".to_string(),
    });
    out.extend(value_specs.iter().map(|spec| format!("  {spec},")));
    out.push("} from '@ohos-rs/ability'".to_string());
    for extra in extra_defaults {
      out.push(format!("import {extra} from '@ohos-rs/ability'"));
    }
  } else {
    for default in &value_defaults {
      out.push(format!("import {default} from '@ohos-rs/ability'"));
    }
  }
  if !type_specs.is_empty() {
    out.push("import type {".to_string());
    out.extend(
      type_specs
        .iter()
        .map(|spec| format!("  {},", strip_type_keyword(spec))),
    );
    out.push("} from '@ohos-rs/ability'".to_string());
  }
  for extra in type_defaults {
    out.push(format!("import type {extra} from '@ohos-rs/ability'"));
  }
  out
}

/// Serializes `value` into JSON5-ish text.
///
/// Lossy round-trip: this pretty-prints with serde_json and re-adds trailing
/// commas line by line. Any comments in the original file are lost on rewrite
/// (the file was parsed into a `serde_json::Value` beforehand), and key order
/// follows the parsed object's insertion order (`tauri-cli` enables
/// serde_json's `preserve_order` feature, so the source file's key order is
/// retained).
fn serialize_json5(value: &Value) -> Result<String> {
  let json = serde_json::to_string_pretty(value).context("failed to serialize JSON5")?;

  let lines: Vec<&str> = json.lines().collect();

  let formatted = lines
    .iter()
    .enumerate()
    .map(|(idx, line)| {
      let trimmed = line.trim();
      let next_trimmed = lines.get(idx + 1).map(|l| l.trim()).unwrap_or("");

      // Lines that already end with a separator, open a nested block, or are
      // immediately followed by a closing bracket must not gain a comma.
      if trimmed.is_empty()
        || trimmed.starts_with("//")
        || next_trimmed.starts_with("}")
        || next_trimmed.starts_with("]")
        || trimmed.ends_with('{')
        || trimmed.ends_with('[')
        || trimmed.ends_with(',')
        || trimmed.ends_with('}')
        || trimmed.ends_with(']')
      {
        line.to_string()
      } else {
        format!("{line},")
      }
    })
    .collect::<Vec<_>>()
    .join("\n");

  Ok(formatted)
}

pub fn verify_plugin_before_update(plugin: &PluginMeta, project_dir: &Path) -> Result<()> {
  let plugin_dir = project_dir.join(&plugin.name);

  if !plugin_dir.exists() {
    bail!(
      "Plugin HAR directory '{}' does not exist at {}",
      plugin.name,
      plugin_dir.display()
    )
  }

  let oh_package_path = plugin_dir.join("oh-package.json5");
  if !oh_package_path.exists() {
    bail!(
      "Required oh-package.json5 missing in plugin '{}'",
      plugin.name
    )
  }

  let oh_package = parse_oh_package(&plugin_dir)?;
  if oh_package.name != plugin.identifier {
    bail!(
      "Plugin identifier mismatch: expected '{}', found '{}' in oh-package.json5",
      plugin.identifier,
      oh_package.name
    )
  }

  Ok(())
}

pub fn verify_all_plugins_before_update(plugins: &[PluginMeta], project_dir: &Path) -> Result<()> {
  for plugin in plugins {
    verify_plugin_before_update(plugin, project_dir)
      .with_context(|| format!("Plugin '{}' verification failed", plugin.name))?;
  }
  Ok(())
}

pub fn update_plugin_configs(project_dir: &Path, plugins: &[PluginMeta]) -> Result<()> {
  log::info!("Updating configurations for {} plugins", plugins.len());

  verify_all_plugins_before_update(plugins, project_dir)?;

  update_build_profile(project_dir, plugins)?;

  update_entry_package(project_dir, plugins)?;

  log::info!("All plugin configurations updated successfully");
  Ok(())
}

pub fn validate_plugin_configs(project_dir: &Path, plugins: &[PluginMeta]) -> Result<()> {
  let build_profile_path = project_dir.join("build-profile.json5");
  let content = fs::read_to_string(&build_profile_path)
    .with_context(|| "failed to read build-profile.json5 for validation")?;
  for plugin in plugins {
    let module_name = plugin.name.replace('-', "");
    if !content.contains(&format!("\"name\": \"{}\"", module_name)) {
      bail!(
        "Plugin '{}' (module '{}') not found in build-profile.json5 modules",
        plugin.name,
        module_name
      )
    }
  }

  let oh_package_path =
    project_dir.join(format!("{}/oh-package.json5", super::active_entry_module()));
  let content = fs::read_to_string(&oh_package_path)
    .with_context(|| "failed to read entry oh-package.json5 for validation")?;
  for plugin in plugins {
    if !content.contains(&plugin.identifier) {
      bail!(
        "Plugin '{}' not found in entry oh-package.json5 dependencies",
        plugin.identifier
      )
    }
  }

  Ok(())
}

/// Full plugin injection pipeline shared by `ohos build` and `ohos dev`:
/// backfill split ability dependencies/overrides into pre-#145 generated
/// projects, detect the app's Tauri plugins, parse and validate their HAR
/// metadata, copy each HAR into the generated project, and wire the
/// build-profile / oh-package / EntryAbility registrations.
///
/// Returns the plugin metadata so callers can re-run the per-rebuild steps
/// (`copy_plugin_har` + `update_plugin_configs`) in dev's watch loop.
pub fn inject_plugins(tauri_dir: &Path, project_dir: &Path) -> Result<Vec<PluginMeta>> {
  log::info!("Starting OpenHarmony dynamic plugin injection");

  migrate_ability_split_dependencies(project_dir)
    .context("Failed to migrate split ability dependencies")?;

  let detected_plugins = detect_all_plugins(tauri_dir).context("Plugin detection failed")?;

  // An empty plugin set must still run the config/EntryAbility sync below:
  // projects with only Rust-only plugins still carry generated hosts that may
  // predate the current template, and migrate_ability_split_dependencies has
  // already switched their packages to the split HARs.
  if detected_plugins.is_empty() {
    log::info!("No OpenHarmony-compatible plugins detected, continuing to host sync");
  } else {
    log::info!(
      "Detected {} OpenHarmony plugins: {:?}",
      detected_plugins.len(),
      detected_plugins.iter().map(|p| &p.name).collect::<Vec<_>>()
    );
  }

  let metadata: Vec<PluginMeta> = detected_plugins
    .iter()
    .map(|d| parse_plugin_meta(&d.har_path, &d.name))
    .collect::<Result<Vec<_>>>()
    .context("Plugin metadata parsing failed")?;

  for plugin in &metadata {
    validate_plugin_meta(plugin)
      .context(format!("Invalid metadata for plugin '{}'", plugin.name))?;
  }

  for plugin in &metadata {
    copy_plugin_har(plugin, project_dir)
      .context(format!("Failed to copy plugin '{}' HAR", plugin.name))?;
  }

  update_plugin_configs(project_dir, &metadata)
    .context("Failed to update plugin configurations")?;

  validate_plugin_configs(project_dir, &metadata)
    .context("Plugin configuration validation failed")?;

  log::info!("Plugin injection completed with {} plugins", metadata.len());
  Ok(metadata)
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn validate_identifier_accepts_official_and_local_ohpm_names() {
    assert!(validate_identifier("@tauri/plugin-dialog").is_ok());
    assert!(validate_identifier("my-local-plugin").is_ok());
    assert!(validate_identifier("@my-scope/plugin").is_ok());
    assert!(validate_identifier("plugin.name.2").is_ok());
  }

  #[test]
  fn validate_identifier_rejects_malformed_names() {
    // empty / empty parts
    assert!(validate_identifier("").is_err());
    assert!(validate_identifier("@scope").is_err());
    assert!(validate_identifier("@scope/").is_err());
    // characters that cannot appear in a package name or import path
    assert!(validate_identifier("has space").is_err());
    assert!(validate_identifier("../escape").is_err());
    assert!(validate_identifier("a'b").is_err());
    // ohpm forbids parts starting/ending with '.' or '_'
    assert!(validate_identifier(".leading").is_err());
    assert!(validate_identifier("trailing.").is_err());
    assert!(validate_identifier("_under").is_err());
    assert!(validate_identifier("under_").is_err());
  }

  /// Bridge-era EntryAbility.ets skeleton around the two anchors
  /// [`sync_bridge_plugin_factories`] patches: the multi-line
  /// `@ohos-rs/ability` import block and the `bridgePlugins` array.
  fn entry_ability(import_names: &[&str], factories: &[&str]) -> Vec<String> {
    let mut lines = vec![
      "import {".to_string(),
      "  NativeAbility,".to_string(),
      "  LazyPlugin,".to_string(),
    ];
    lines.extend(import_names.iter().map(|n| format!("  {n},")));
    lines.extend([
      "} from '@ohos-rs/ability'".to_string(),
      String::new(),
      "export default class EntryAbility extends NativeAbility {".to_string(),
      "  public bridgePlugins = [".to_string(),
    ]);
    lines.extend(
      factories
        .iter()
        .map(|n| format!("    new LazyPlugin(() => new {n}()),")),
    );
    lines.extend(["  ]".to_string(), "}".to_string()]);
    lines
  }

  #[test]
  fn aggregate_ylong_import_is_left_untouched() {
    let mut lines = vec![
      "import {".to_string(),
      "  NativeAbility,".to_string(),
      "  allBridgePlugins,".to_string(),
      "} from '@ylong-rs/ohrs-ability'".to_string(),
      String::new(),
      "export default class EntryAbility extends NativeAbility {".to_string(),
      "  public bridgePlugins = allBridgePlugins".to_string(),
      "}".to_string(),
    ];
    let before = lines.clone();
    sync_bridge_plugin_factories(&mut lines, "entry_mobile");
    assert_eq!(lines, before);
  }

  #[test]
  fn backfills_missing_bridge_factories_and_imports() {
    // An older generated file that only knows PermissionPlugin.
    let mut lines = entry_ability(&["PermissionPlugin"], &["PermissionPlugin"]);
    sync_bridge_plugin_factories(&mut lines, "entry_mobile");

    let content = lines.join("\n");
    // Split packages: the import comes from the plugin's own package, not the
    // core `@ohos-rs/ability` package (openharmony-ability #145).
    assert!(content
      .contains("import { AccessibilityPlugin } from '@ohos-rs/ability-plugin-accessibility'"));
    assert!(content.contains("    new LazyPlugin(() => new AccessibilityPlugin()),"));
    // Two factories from the same package each get their own import line.
    assert!(content.contains("import { WebviewPlugin } from '@ohos-rs/ability-plugin-webview'"));
    assert!(content.contains("import { WebviewSyncPlugin } from '@ohos-rs/ability-plugin-webview'"));
    assert!(content.contains("    new LazyPlugin(() => new WebviewSyncPlugin()),"));
    // Plugins removed upstream are not backfilled in.
    assert!(!content.contains("GlobalShortcutBridgePlugin"));
    assert!(!content.contains("WebviewUrlPlugin"));
    assert!(!content.contains("WebviewCookiePlugin"));
    // Existing entries are left untouched.
    assert_eq!(
      content
        .matches("new LazyPlugin(() => new PermissionPlugin()),")
        .count(),
      1
    );
  }

  #[test]
  fn backfill_is_idempotent() {
    let mut lines = entry_ability(&["PermissionPlugin"], &["PermissionPlugin"]);
    sync_bridge_plugin_factories(&mut lines, "entry_mobile");
    let once = lines.clone();
    sync_bridge_plugin_factories(&mut lines, "entry_mobile");
    assert_eq!(once, lines);
  }

  #[test]
  fn orphaned_import_is_not_duplicated() {
    // MenuPlugin factory line was hand-removed while an old core import kept
    // the binding - the factory is restored from its split package without
    // duplicating any import binding.
    let mut lines = entry_ability(&["MenuPlugin"], &[]);
    sync_bridge_plugin_factories(&mut lines, "entry_mobile");

    let content = lines.join("\n");
    assert_eq!(
      content
        .matches("import { MenuPlugin } from '@ohos-rs/ability-plugin-menu'")
        .count(),
      1
    );
    assert!(content.contains("new LazyPlugin(() => new MenuPlugin()),"));
    // Core package no longer exports plugin factories.
    assert!(!content.contains("  MenuPlugin,"));
  }

  #[test]
  fn embedded_core_imports_migrate_to_split_packages() {
    // Files generated while factories were still imported from the core
    // package must move those bindings to the per-plugin packages or the
    // ArkTS compile fails ("has no exported member").
    let mut lines = entry_ability(&["PermissionPlugin"], &["PermissionPlugin"]);
    sync_bridge_plugin_factories(&mut lines, "entry_mobile");

    let content = lines.join("\n");
    assert!(
      content.contains("import { PermissionPlugin } from '@ohos-rs/ability-plugin-permission'")
    );
    assert_eq!(
      content
        .matches("new LazyPlugin(() => new PermissionPlugin()),")
        .count(),
      1
    );
    // Core import keeps only the core exports.
    assert!(content.contains("  NativeAbility,"));
    assert!(content.contains("  LazyPlugin,"));
    assert!(!content.contains("  PermissionPlugin,"));
  }

  #[test]
  fn legacy_all_bridge_plugins_aggregate_is_migrated() {
    // Pre-#145 generated files imported the aggregate array from the core
    // package; #145 removed it, so the stale import/reference fails to
    // compile until migrated to explicit lazy factories.
    let mut lines: Vec<String> = vec![
      "import {".to_string(),
      "  NativeAbility,".to_string(),
      "  allBridgePlugins,".to_string(),
      "} from '@ohos-rs/ability'".to_string(),
      String::new(),
      "export default class EntryAbility extends NativeAbility {".to_string(),
      "  public bridgePlugins = allBridgePlugins".to_string(),
      "}".to_string(),
    ];
    sync_bridge_plugin_factories(&mut lines, "entry_mobile");

    let content = lines.join("\n");
    assert!(!content.contains("allBridgePlugins"));
    assert!(content.contains("  public bridgePlugins = ["));
    assert!(content.contains("    new LazyPlugin(() => new PermissionPlugin()),"));
    assert!(content.contains("  LazyPlugin,"));
    assert!(
      content.contains("import { PermissionPlugin } from '@ohos-rs/ability-plugin-permission'")
    );
    assert!(content.contains("  ]"));
    // Idempotent after migration.
    let once = lines.clone();
    sync_bridge_plugin_factories(&mut lines, "entry_mobile");
    assert_eq!(once, lines);
  }

  #[test]
  fn obsolete_bridge_factories_are_removed_with_their_imports() {
    // A file generated before #145 still lists the three plugins removed
    // upstream, including the aliased core import.
    let mut lines = entry_ability(
      &[
        "GlobalShortcutPlugin as GlobalShortcutBridgePlugin",
        "PermissionPlugin",
        "WebviewUrlPlugin",
        "WebviewCookiePlugin",
      ],
      &[
        "PermissionPlugin",
        "WebviewUrlPlugin",
        "GlobalShortcutBridgePlugin",
        "WebviewCookiePlugin",
      ],
    );
    sync_bridge_plugin_factories(&mut lines, "entry_desktop");

    let content = lines.join("\n");
    assert!(!content.contains("GlobalShortcutBridgePlugin"));
    assert!(!content.contains("GlobalShortcutPlugin"));
    assert!(!content.contains("WebviewUrlPlugin"));
    assert!(!content.contains("WebviewCookiePlugin"));
    // Kept factories survive, and the new WebviewSync replacement is added.
    assert!(content.contains("new LazyPlugin(() => new PermissionPlugin()),"));
    assert!(content.contains("new LazyPlugin(() => new WebviewSyncPlugin()),"));
    assert!(
      content.contains("import { PermissionPlugin } from '@ohos-rs/ability-plugin-permission'")
    );
  }

  #[test]
  fn multiple_core_imports_are_merged_into_one() {
    let mut lines: Vec<String> = vec![
      "import {".to_string(),
      "  NativeAbility,".to_string(),
      "  allBridgePlugins,".to_string(),
      "} from '@ohos-rs/ability'".to_string(),
      "import {".to_string(),
      "  LazyPlugin,".to_string(),
      "  PermissionPlugin,".to_string(),
      "  WebviewUrlPlugin,".to_string(),
      "  WebviewCookiePlugin,".to_string(),
      "} from '@ohos-rs/ability'".to_string(),
      String::new(),
      "export default class EntryAbility extends NativeAbility {".to_string(),
      "  public bridgePlugins = [".to_string(),
      "    new LazyPlugin(() => new PermissionPlugin()),".to_string(),
      "  ]".to_string(),
      "}".to_string(),
    ];
    sync_bridge_plugin_factories(&mut lines, "entry_mobile");
    let content = lines.join("\n");
    assert_eq!(content.matches("from '@ohos-rs/ability'").count(), 1);
    assert!(content.contains("  NativeAbility,"));
    assert!(content.contains("  LazyPlugin,"));
    assert!(!content.contains("allBridgePlugins"));
    assert!(!content.contains("WebviewUrlPlugin"));
    assert!(!content.contains("WebviewCookiePlugin"));
    assert!(
      content.contains("import { PermissionPlugin } from '@ohos-rs/ability-plugin-permission'")
    );
    let once = lines.clone();
    sync_bridge_plugin_factories(&mut lines, "entry_mobile");
    assert_eq!(once, lines);
  }

  #[test]
  fn formatted_split_imports_are_not_duplicated() {
    let mut lines: Vec<String> = vec![
      "import {".to_string(),
      "  NativeAbility,".to_string(),
      "  LazyPlugin,".to_string(),
      "} from '@ohos-rs/ability'".to_string(),
      "import {".to_string(),
      "  PermissionPlugin,".to_string(),
      "} from '@ohos-rs/ability-plugin-permission'".to_string(),
      "import { WebviewPlugin } from \"@ohos-rs/ability-plugin-webview\"".to_string(),
      String::new(),
      "export default class EntryAbility extends NativeAbility {".to_string(),
      "  public bridgePlugins = [".to_string(),
      "    new LazyPlugin(() => new PermissionPlugin()),".to_string(),
      "    new LazyPlugin(() => new WebviewPlugin()),".to_string(),
      "  ]".to_string(),
      "}".to_string(),
    ];
    sync_bridge_plugin_factories(&mut lines, "entry_mobile");
    let content = lines.join("\n");
    let permission_imports = lines
      .iter()
      .filter(|line| line.contains("@ohos-rs/ability-plugin-permission"))
      .count();
    assert_eq!(permission_imports, 1);
    let webview_plugin_imports = lines
      .iter()
      .filter(|line| {
        line.contains("@ohos-rs/ability-plugin-webview") && line.contains("WebviewPlugin")
      })
      .count();
    assert_eq!(webview_plugin_imports, 1);
    assert!(content.contains("import { WebviewSyncPlugin } from '@ohos-rs/ability-plugin-webview'"));
  }

  #[test]
  fn core_import_comments_are_not_reemitted() {
    let mut lines: Vec<String> = vec![
      "import {".to_string(),
      "  NativeAbility, // base".to_string(),
      "  /* lazy */ LazyPlugin,".to_string(),
      "  // PermissionPlugin,".to_string(),
      "  PermissionPlugin,".to_string(),
      "} from '@ohos-rs/ability'".to_string(),
      String::new(),
      "export default class EntryAbility extends NativeAbility {".to_string(),
      "  public bridgePlugins = [".to_string(),
      "    new LazyPlugin(() => new PermissionPlugin()),".to_string(),
      "  ]".to_string(),
      "}".to_string(),
    ];
    sync_bridge_plugin_factories(&mut lines, "entry_mobile");
    let content = lines.join("\n");
    assert!(!content.contains("// base"));
    assert!(!content.contains("/* lazy */"));
    assert!(!content.contains("// PermissionPlugin"));
    assert!(content.contains("  NativeAbility,"));
    assert!(content.contains("  LazyPlugin,"));
    assert!(!content.contains("  PermissionPlugin,"));
    assert!(
      content.contains("import { PermissionPlugin } from '@ohos-rs/ability-plugin-permission'")
    );
  }

  #[test]
  fn obsolete_split_package_imports_are_pruned() {
    let mut lines: Vec<String> = vec![
      "import {".to_string(),
      "  NativeAbility,".to_string(),
      "  LazyPlugin,".to_string(),
      "} from '@ohos-rs/ability'".to_string(),
      "import {".to_string(),
      "  WebviewUrlPlugin,".to_string(),
      "  WebviewSyncPlugin,".to_string(),
      "} from '@ohos-rs/ability-plugin-webview'".to_string(),
      "import { WebviewCookiePlugin } from '@ohos-rs/ability-plugin-webview'".to_string(),
      String::new(),
      "export default class EntryAbility extends NativeAbility {".to_string(),
      "  public bridgePlugins = [".to_string(),
      "    new LazyPlugin(() => new WebviewUrlPlugin()),".to_string(),
      "    new LazyPlugin(() => new WebviewSyncPlugin()),".to_string(),
      "  ]".to_string(),
      "}".to_string(),
    ];
    sync_bridge_plugin_factories(&mut lines, "entry_mobile");
    let content = lines.join("\n");
    assert!(!content.contains("WebviewUrlPlugin"));
    assert!(!content.contains("WebviewCookiePlugin"));
    assert!(content.contains("import { WebviewSyncPlugin } from '@ohos-rs/ability-plugin-webview'"));
    assert!(content.contains("import { WebviewPlugin } from '@ohos-rs/ability-plugin-webview'"));
    assert_eq!(
      content
        .matches("new LazyPlugin(() => new WebviewSyncPlugin()),")
        .count(),
      1
    );
    assert_eq!(
      content
        .matches("new LazyPlugin(() => new WebviewPlugin()),")
        .count(),
      1
    );
  }

  #[test]
  fn malformed_single_line_bridge_array_is_left_untouched() {
    let mut lines: Vec<String> = vec![
      "import {".to_string(),
      "  NativeAbility,".to_string(),
      "  PermissionPlugin,".to_string(),
      "} from '@ohos-rs/ability'".to_string(),
      "export default class EntryAbility extends NativeAbility {".to_string(),
      "  public bridgePlugins = [];".to_string(),
      "}".to_string(),
    ];
    let before = lines.clone();
    sync_bridge_plugin_factories(&mut lines, "entry_mobile");
    assert_eq!(before, lines);
  }

  #[test]
  fn core_factory_alias_migrates_to_split_package_and_keeps_alias() {
    let mut lines: Vec<String> = vec![
      "import {".to_string(),
      "  NativeAbility,".to_string(),
      "  LazyPlugin,".to_string(),
      "  PermissionPlugin as P,".to_string(),
      "} from '@ohos-rs/ability'".to_string(),
      String::new(),
      "export default class EntryAbility extends NativeAbility {".to_string(),
      "  public bridgePlugins = [".to_string(),
      "    new LazyPlugin(() => new P()),".to_string(),
      "  ]".to_string(),
      "}".to_string(),
    ];
    sync_bridge_plugin_factories(&mut lines, "entry_mobile");
    let content = lines.join("\n");
    assert!(content
      .contains("import { PermissionPlugin as P } from '@ohos-rs/ability-plugin-permission'"));
    assert!(!content.contains("  PermissionPlugin"));
    assert_eq!(content.matches("new LazyPlugin(() => new P()),").count(), 1);
    // The aliased factory counts as present, so no canonical duplicate entry
    // is added.
    assert!(!content.contains("new LazyPlugin(() => new PermissionPlugin()),"));
  }

  #[test]
  fn glued_and_non_named_imports_are_parsed_without_rewriting_them() {
    let mut lines: Vec<String> = vec![
      "import * as Ability from '@ohos-rs/ability'".to_string(),
      "import '@ohos-rs/ability/register'".to_string(),
      "import { NativeAbility, LazyPlugin, PermissionPlugin }from'@ohos-rs/ability'".to_string(),
      String::new(),
      "export default class EntryAbility extends NativeAbility {".to_string(),
      "  public bridgePlugins = [".to_string(),
      "    new LazyPlugin(() => new PermissionPlugin()),".to_string(),
      "  ]".to_string(),
      "}".to_string(),
    ];
    sync_bridge_plugin_factories(&mut lines, "entry_mobile");
    let content = lines.join("\n");
    assert!(content.contains("import * as Ability from '@ohos-rs/ability'"));
    assert!(content.contains("import '@ohos-rs/ability/register'"));
    assert!(
      content.contains("import { PermissionPlugin } from '@ohos-rs/ability-plugin-permission'")
    );
    assert!(!content.contains("  PermissionPlugin,"));
  }

  #[test]
  fn bridge_import_is_skipped_when_local_name_is_already_bound_elsewhere() {
    let mut lines: Vec<String> = vec![
      "import { PermissionPlugin } from './local-permission'".to_string(),
      "import {".to_string(),
      "  NativeAbility,".to_string(),
      "  LazyPlugin,".to_string(),
      "  PermissionPlugin,".to_string(),
      "} from '@ohos-rs/ability'".to_string(),
      String::new(),
      "export default class EntryAbility extends NativeAbility {".to_string(),
      "  public bridgePlugins = [".to_string(),
      "    new LazyPlugin(() => new PermissionPlugin()),".to_string(),
      "  ]".to_string(),
      "}".to_string(),
    ];
    sync_bridge_plugin_factories(&mut lines, "entry_mobile");
    let content = lines.join("\n");
    assert_eq!(
      content
        .matches("import { PermissionPlugin } from './local-permission'")
        .count(),
      1
    );
    assert!(
      !content.contains("import { PermissionPlugin } from '@ohos-rs/ability-plugin-permission'")
    );
    assert!(!content.contains("  PermissionPlugin,"));
  }

  #[test]
  fn pre_bridge_file_is_left_untouched() {
    let mut lines: Vec<String> = "export default class EntryAbility extends NativeAbility {"
      .lines()
      .map(String::from)
      .collect();
    let before = lines.clone();
    sync_bridge_plugin_factories(&mut lines, "entry_mobile");
    assert_eq!(before, lines);
  }

  // Issue Eulogizethesun/tauri#220: requestPermissions validation and the
  // module.json5 rewrite.

  use tauri_utils::config::{
    OhosRequestPermission as Permission, OhosRequestPermissionDetail,
    OhosRequestPermissionUsedScene,
  };

  fn sample_permissions() -> Vec<Permission> {
    vec![
      Permission::Name("ohos.permission.INTERNET".into()),
      Permission::Detailed(OhosRequestPermissionDetail {
        name: "ohos.permission.READ_PASTEBOARD".into(),
        reason: "$string:reason_clipboard".into(),
        used_scene: OhosRequestPermissionUsedScene {
          abilities: vec!["EntryAbility".into()],
          when: "inuse".into(),
        },
      }),
    ]
  }

  #[test]
  fn request_permissions_validation_accepts_ohos_names() {
    assert!(validate_request_permissions(&sample_permissions()).is_ok());
    assert!(validate_request_permissions(&[]).is_ok());
  }

  #[test]
  fn request_permissions_validation_names_the_offending_value() {
    let bad = vec![Permission::Name("android.permission.INTERNET".into())];
    let err = validate_request_permissions(&bad).unwrap_err().to_string();
    assert!(
      err.contains("android.permission.INTERNET"),
      "error must name the offending value: {err}"
    );
    // the object form is validated through the same name accessor
    let mut bad_detail = sample_permissions();
    bad_detail[1] = Permission::Detailed(OhosRequestPermissionDetail {
      name: "not-a-permission".into(),
      reason: "$string:reason_clipboard".into(),
      used_scene: OhosRequestPermissionUsedScene {
        abilities: vec!["EntryAbility".into()],
        when: "inuse".into(),
      },
    });
    assert!(validate_request_permissions(&bad_detail).is_err());
  }

  #[test]
  fn request_permissions_validation_rejects_duplicate_names() {
    let dup = vec![
      Permission::Name("ohos.permission.INTERNET".into()),
      Permission::Name("ohos.permission.INTERNET".into()),
    ];
    let err = validate_request_permissions(&dup).unwrap_err().to_string();
    assert!(
      err.contains("duplicate"),
      "must state the duplication: {err}"
    );
    // the same name in two different config forms is still a duplicate
    let mixed = vec![
      Permission::Name("ohos.permission.INTERNET".into()),
      Permission::Detailed(OhosRequestPermissionDetail {
        name: "ohos.permission.INTERNET".into(),
        reason: "$string:reason_x".into(),
        used_scene: OhosRequestPermissionUsedScene {
          abilities: vec!["EntryAbility".into()],
          when: "inuse".into(),
        },
      }),
    ];
    assert!(validate_request_permissions(&mixed).is_err());
  }

  #[test]
  fn request_permissions_validation_rejects_empty_reason_and_bogus_when() {
    let empty_reason = vec![Permission::Detailed(OhosRequestPermissionDetail {
      name: "ohos.permission.READ_PASTEBOARD".into(),
      reason: "   ".into(),
      used_scene: OhosRequestPermissionUsedScene {
        abilities: vec!["EntryAbility".into()],
        when: "inuse".into(),
      },
    })];
    let err = validate_request_permissions(&empty_reason)
      .unwrap_err()
      .to_string();
    assert!(
      err.contains("non-empty `reason`"),
      "must state the empty reason: {err}"
    );

    let bogus_when = vec![Permission::Detailed(OhosRequestPermissionDetail {
      name: "ohos.permission.READ_PASTEBOARD".into(),
      reason: "$string:reason_clipboard".into(),
      used_scene: OhosRequestPermissionUsedScene {
        abilities: vec!["EntryAbility".into()],
        when: "bogus".into(),
      },
    })];
    let err = validate_request_permissions(&bogus_when)
      .unwrap_err()
      .to_string();
    assert!(
      err.contains("`inuse` or `always`") && err.contains("bogus"),
      "must name the enum and the offending value: {err}"
    );
  }

  /// A minimal generated project tree around the
  /// `entry_mobile/src/main/module.json5` anchor [`write_entry_request_permissions`]
  /// rewrites.
  fn scaffold_module_json5() -> String {
    format!(
      r#"{{
  "module": {{
    "name": "entry_mobile",
    "requestPermissions": [
      {{ "name": "ohos.permission.INTERNET" }},
      {{ "name": "ohos.permission.SET_WINDOW_TRANSPARENT" }},
      {{ "name": "ohos.permission.PUBLISH_AGENT_REMINDER" }}
    ]
  }}
}}"#
    )
  }

  #[test]
  fn write_entry_request_permissions_replaces_the_baseline_wholesale() {
    let dir = std::env::temp_dir().join(format!("tauri-cli-req-perm-test-{}", std::process::id()));
    let module_dir = dir.join("entry_mobile/src/main");
    fs::create_dir_all(&module_dir).unwrap();
    fs::write(module_dir.join("module.json5"), scaffold_module_json5()).unwrap();

    // Unset config: a no-op - the baseline survives untouched.
    write_entry_request_permissions(&dir, "mobile", None).unwrap();
    assert_eq!(
      fs::read_to_string(module_dir.join("module.json5")).unwrap(),
      scaffold_module_json5()
    );

    // Configured: the whole block is replaced (no baseline entry leaks).
    write_entry_request_permissions(&dir, "mobile", Some(&sample_permissions())).unwrap();
    let rewritten = fs::read_to_string(module_dir.join("module.json5")).unwrap();
    let doc: Value = json5::from_str(&rewritten).unwrap();
    let list = doc["module"]["requestPermissions"].as_array().unwrap();
    assert_eq!(
      list.len(),
      2,
      "baseline must be replaced wholesale: {rewritten}"
    );
    assert_eq!(list[0]["name"], "ohos.permission.INTERNET");
    // the object form keeps the OS element field names
    assert_eq!(list[1]["name"], "ohos.permission.READ_PASTEBOARD");
    assert_eq!(list[1]["reason"], "$string:reason_clipboard");
    assert_eq!(list[1]["usedScene"]["abilities"][0], "EntryAbility");
    assert_eq!(list[1]["usedScene"]["when"], "inuse");
    assert!(
      !rewritten.contains("PUBLISH_AGENT_REMINDER"),
      "baseline entries must not survive the rewrite: {rewritten}"
    );

    fs::remove_dir_all(&dir).ok();
  }

  #[test]
  fn existing_binding_distinguishes_same_module_from_other_module() {
    let bound = vec![
      (
        "PermissionPlugin".to_string(),
        Some("@ohos-rs/ability-plugin-permission".to_string()),
      ),
      (
        "DialogPlugin".to_string(),
        Some("@tauri/plugin-dialog".to_string()),
      ),
      ("LocalThing".to_string(), None),
    ];
    assert_eq!(
      existing_binding(
        &bound,
        "PermissionPlugin",
        "@ohos-rs/ability-plugin-permission"
      ),
      ExistingBinding::SameModule
    );
    assert_eq!(
      existing_binding(&bound, "DialogPlugin", "@ohos-rs/ability-plugin-permission"),
      ExistingBinding::OtherModule
    );
    assert_eq!(
      existing_binding(&bound, "LocalThing", "@ohos-rs/ability-plugin-permission"),
      ExistingBinding::OtherModule
    );
    assert_eq!(
      existing_binding(&bound, "MenuPlugin", "@ohos-rs/ability-plugin-menu"),
      ExistingBinding::None
    );
  }

  #[test]
  fn single_line_bridge_array_with_later_closing_bracket_is_left_untouched() {
    let mut lines: Vec<String> = vec![
      "import {".to_string(),
      "  NativeAbility,".to_string(),
      "  PermissionPlugin,".to_string(),
      "} from '@ohos-rs/ability'".to_string(),
      "export default class EntryAbility extends NativeAbility {".to_string(),
      "  public bridgePlugins = [];".to_string(),
      "  private other: string[] = [".to_string(),
      "  ]".to_string(),
      "}".to_string(),
    ];
    let before = lines.clone();
    sync_bridge_plugin_factories(&mut lines, "entry_mobile");
    assert_eq!(before, lines);
  }

  #[test]
  fn mixed_default_and_named_core_import_keeps_default_binding() {
    let mut lines: Vec<String> = vec![
      "import Ability, {".to_string(),
      "  NativeAbility,".to_string(),
      "  LazyPlugin,".to_string(),
      "  PermissionPlugin,".to_string(),
      "} from '@ohos-rs/ability'".to_string(),
      String::new(),
      "export default class EntryAbility extends NativeAbility {".to_string(),
      "  public bridgePlugins = [".to_string(),
      "    new LazyPlugin(() => new PermissionPlugin()),".to_string(),
      "  ]".to_string(),
      "}".to_string(),
    ];
    sync_bridge_plugin_factories(&mut lines, "entry_mobile");
    let content = lines.join("\n");
    assert!(content.contains("import Ability, {"), "{content}");
    assert!(content.contains("} from '@ohos-rs/ability'"));
    assert!(content.contains("  NativeAbility,"));
    assert!(content.contains("  LazyPlugin,"));
    assert!(!content.contains("  PermissionPlugin,"));
    assert_eq!(content.matches("import Ability,").count(), 1);
    assert!(
      content.contains("import { PermissionPlugin } from '@ohos-rs/ability-plugin-permission'")
    );
    let once = lines.clone();
    sync_bridge_plugin_factories(&mut lines, "entry_mobile");
    assert_eq!(once, lines);
  }

  #[test]
  fn commented_and_string_factory_text_is_not_treated_as_live_code() {
    let mut lines: Vec<String> = vec![
      "import {".to_string(),
      "  NativeAbility,".to_string(),
      "  LazyPlugin,".to_string(),
      "  PermissionPlugin,".to_string(),
      "} from '@ohos-rs/ability'".to_string(),
      "const fake = \"new LazyPlugin(() => new PermissionPlugin())\"".to_string(),
      "// public bridgePlugins = allBridgePlugins".to_string(),
      "export default class EntryAbility extends NativeAbility {".to_string(),
      "  // new LazyPlugin(() => new PermissionPlugin()),".to_string(),
      "  public bridgePlugins = [".to_string(),
      "    // new LazyPlugin(() => new WebviewUrlPlugin()),".to_string(),
      "  ]".to_string(),
      "}".to_string(),
    ];
    sync_bridge_plugin_factories(&mut lines, "entry_mobile");
    let content = lines.join("\n");
    // The commented/string fake does not suppress the real canonical entry.
    assert_eq!(
      content
        .matches("    new LazyPlugin(() => new PermissionPlugin()),")
        .count(),
      1,
      "{content}"
    );
    // Commented-out obsolete entries are preserved and never rewritten.
    assert!(content.contains("// new LazyPlugin(() => new WebviewUrlPlugin()),"));
    assert!(content.contains("// public bridgePlugins = allBridgePlugins"));
    assert!(content.contains("const fake = \"new LazyPlugin(() => new PermissionPlugin())\""));
    // The comment line for the factory is still a comment, not a duplicate
    // generated line.
    assert!(content.contains("  // new LazyPlugin(() => new PermissionPlugin()),"));
  }

  #[test]
  fn aliased_obsolete_split_import_and_its_factory_entry_are_both_pruned() {
    let mut lines: Vec<String> = vec![
      "import {".to_string(),
      "  NativeAbility,".to_string(),
      "  LazyPlugin,".to_string(),
      "} from '@ohos-rs/ability'".to_string(),
      "import { GlobalShortcutBridgePlugin as GS } from '@ohos-rs/ability-plugin-global-shortcut'"
        .to_string(),
      String::new(),
      "export default class EntryAbility extends NativeAbility {".to_string(),
      "  public bridgePlugins = [".to_string(),
      "    new LazyPlugin(() => new GS()),".to_string(),
      "  ]".to_string(),
      "}".to_string(),
    ];
    sync_bridge_plugin_factories(&mut lines, "entry_mobile");
    let content = lines.join("\n");
    assert!(!content.contains("GS"), "{content}");
    assert!(content.contains("new LazyPlugin(() => new PermissionPlugin()),"));
    assert!(
      content.contains("import { PermissionPlugin } from '@ohos-rs/ability-plugin-permission'")
    );
    let once = lines.clone();
    sync_bridge_plugin_factories(&mut lines, "entry_mobile");
    assert_eq!(once, lines);
  }

  #[test]
  fn legacy_project_package_files_gain_split_ability_dependencies_and_overrides() {
    let dir = std::env::temp_dir().join(format!(
      "tauri-cli-ability-split-migration-{}",
      std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("entry_mobile")).unwrap();
    fs::create_dir_all(dir.join("dist")).unwrap();
    for name in ABILITY_PLUGIN_HARS_FOR_TEST {
      fs::write(
        dir
          .join("dist")
          .join(format!("ohos-rs-ability-plugin-{name}-1.0.0.har")),
        b"har",
      )
      .unwrap();
    }
    // A newer version of one plugin HAR wins over the core HAR's version.
    fs::write(
      dir.join("dist/ohos-rs-ability-plugin-webview-1.0.1.har"),
      b"har",
    )
    .unwrap();
    fs::write(dir.join("dist/ohos-rs-ability-1.0.0.har"), b"har").unwrap();
    fs::write(
      dir.join("entry_mobile/oh-package.json5"),
      r#"{
  "name": "entry_mobile",
  "dependencies": {
    "@ohos-rs/ability": "file:../dist/ohos-rs-ability-1.0.0.har",
    "@tauri/app": "file:../tauri"
  }
}"#,
    )
    .unwrap();
    fs::write(
      dir.join("oh-package.json5"),
      r#"{
  "modelVersion": "5.0.3",
  "dependencies": {
  }
}"#,
    )
    .unwrap();

    migrate_ability_split_dependencies(&dir).unwrap();

    let entry: Value =
      parse_json5(&fs::read_to_string(dir.join("entry_mobile/oh-package.json5")).unwrap()).unwrap();
    let deps = entry["dependencies"].as_object().unwrap();
    assert_eq!(
      deps["@ohos-rs/ability"].as_str().unwrap(),
      "file:../dist/ohos-rs-ability-1.0.0.har"
    );
    for name in ABILITY_PLUGIN_HARS_FOR_TEST {
      assert!(
        deps.contains_key(&format!("@ohos-rs/ability-plugin-{name}")),
        "missing entry dependency for {name}"
      );
    }
    assert_eq!(
      deps["@ohos-rs/ability-plugin-webview"].as_str().unwrap(),
      "file:../dist/ohos-rs-ability-plugin-webview-1.0.1.har"
    );
    assert_eq!(
      deps["@ohos-rs/ability-plugin-menu"].as_str().unwrap(),
      "file:../dist/ohos-rs-ability-plugin-menu-1.0.0.har"
    );

    let root: Value =
      parse_json5(&fs::read_to_string(dir.join("oh-package.json5")).unwrap()).unwrap();
    let overrides = root["overrides"].as_object().unwrap();
    assert_eq!(
      overrides["@ohos-rs/ability"].as_str().unwrap(),
      "file:dist/ohos-rs-ability-1.0.0.har"
    );
    assert_eq!(
      overrides["@ohos-rs/ability-plugin-webview"]
        .as_str()
        .unwrap(),
      "file:dist/ohos-rs-ability-plugin-webview-1.0.1.har"
    );
    assert_eq!(
      overrides["@ohos-rs/ability-plugin-menu"].as_str().unwrap(),
      "file:dist/ohos-rs-ability-plugin-menu-1.0.0.har"
    );
    for name in ABILITY_PLUGIN_HARS_FOR_TEST {
      assert!(
        overrides.contains_key(&format!("@ohos-rs/ability-plugin-{name}")),
        "missing root override for {name}"
      );
    }

    // Re-running is a no-op.
    let entry_before = fs::read_to_string(dir.join("entry_mobile/oh-package.json5")).unwrap();
    let root_before = fs::read_to_string(dir.join("oh-package.json5")).unwrap();
    migrate_ability_split_dependencies(&dir).unwrap();
    assert_eq!(
      entry_before,
      fs::read_to_string(dir.join("entry_mobile/oh-package.json5")).unwrap()
    );
    assert_eq!(
      root_before,
      fs::read_to_string(dir.join("oh-package.json5")).unwrap()
    );
    fs::remove_dir_all(&dir).ok();
  }

  #[test]
  fn legacy_root_ability_har_migrates_to_existing_packed_artifacts_only() {
    let dir = std::env::temp_dir().join(format!(
      "tauri-cli-legacy-core-migration-{}",
      std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("entry_mobile")).unwrap();
    fs::create_dir_all(dir.join("dist")).unwrap();
    fs::write(dir.join("ability.har"), b"legacy").unwrap();
    fs::write(dir.join("dist/ohos-rs-ability-1.0.0.har"), b"har").unwrap();
    fs::write(
      dir.join("dist/ohos-rs-ability-plugin-permission-1.0.0.har"),
      b"har",
    )
    .unwrap();
    fs::write(
      dir.join("dist/ohos-rs-ability-plugin-menu-1.0.1.har"),
      b"har",
    )
    .unwrap();
    fs::write(
      dir.join("entry_mobile/oh-package.json5"),
      r#"{
  "name": "entry_mobile",
  "dependencies": {
    "@ohos-rs/ability": "file:../ability.har"
  }
}"#,
    )
    .unwrap();
    fs::write(
      dir.join("oh-package.json5"),
      r#"{
  "overrides": {
    "@ohos-rs/ability": "file:entry_mobile/../ability.har"
  }
}"#,
    )
    .unwrap();

    migrate_ability_split_dependencies(&dir).unwrap();

    let entry: Value =
      parse_json5(&fs::read_to_string(dir.join("entry_mobile/oh-package.json5")).unwrap()).unwrap();
    let deps = entry["dependencies"].as_object().unwrap();
    assert_eq!(
      deps["@ohos-rs/ability"].as_str().unwrap(),
      "file:../dist/ohos-rs-ability-1.0.0.har"
    );
    assert_eq!(
      deps["@ohos-rs/ability-plugin-permission"].as_str().unwrap(),
      "file:../dist/ohos-rs-ability-plugin-permission-1.0.0.har"
    );
    assert_eq!(
      deps["@ohos-rs/ability-plugin-menu"].as_str().unwrap(),
      "file:../dist/ohos-rs-ability-plugin-menu-1.0.1.har"
    );
    assert_eq!(
      deps.len(),
      3,
      "only existing packed HARs may be added: {deps:?}"
    );
    for (key, value) in deps {
      if let Some(rel) = value.as_str().and_then(|v| v.strip_prefix("file:")) {
        assert!(
          dir.join("entry_mobile").join(rel).exists(),
          "entry dependency {key} points at missing file {rel}"
        );
      }
    }

    let root: Value =
      parse_json5(&fs::read_to_string(dir.join("oh-package.json5")).unwrap()).unwrap();
    let overrides = root["overrides"].as_object().unwrap();
    assert_eq!(
      overrides["@ohos-rs/ability"].as_str().unwrap(),
      "file:dist/ohos-rs-ability-1.0.0.har"
    );
    assert_eq!(
      overrides["@ohos-rs/ability-plugin-permission"]
        .as_str()
        .unwrap(),
      "file:dist/ohos-rs-ability-plugin-permission-1.0.0.har"
    );
    assert_eq!(
      overrides["@ohos-rs/ability-plugin-menu"].as_str().unwrap(),
      "file:dist/ohos-rs-ability-plugin-menu-1.0.1.har"
    );
    assert_eq!(
      overrides.len(),
      3,
      "only existing packed HARs may be overridden: {overrides:?}"
    );
    for (key, value) in overrides {
      if let Some(rel) = value.as_str().and_then(|v| v.strip_prefix("file:")) {
        assert!(
          dir.join(rel).exists(),
          "root override {key} points at missing file {rel}"
        );
      }
    }

    let entry_before = fs::read_to_string(dir.join("entry_mobile/oh-package.json5")).unwrap();
    let root_before = fs::read_to_string(dir.join("oh-package.json5")).unwrap();
    migrate_ability_split_dependencies(&dir).unwrap();
    assert_eq!(
      entry_before,
      fs::read_to_string(dir.join("entry_mobile/oh-package.json5")).unwrap()
    );
    assert_eq!(
      root_before,
      fs::read_to_string(dir.join("oh-package.json5")).unwrap()
    );
    fs::remove_dir_all(&dir).ok();
  }

  #[test]
  fn unversioned_dist_core_migrates_to_packed_version_in_same_dist() {
    let dir = std::env::temp_dir().join(format!(
      "tauri-cli-unversioned-dist-core-{}",
      std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("entry_mobile")).unwrap();
    fs::create_dir_all(dir.join("dist")).unwrap();
    fs::write(dir.join("dist/ohos-rs-ability.har"), b"placeholder").unwrap();
    fs::write(dir.join("dist/ohos-rs-ability-1.2.3.har"), b"har").unwrap();
    fs::write(
      dir.join("dist/ohos-rs-ability-plugin-permission-1.2.3.har"),
      b"har",
    )
    .unwrap();
    fs::write(
      dir.join("entry_mobile/oh-package.json5"),
      r#"{
  "name": "entry_mobile",
  "dependencies": {
    "@ohos-rs/ability": "file:../dist/ohos-rs-ability.har"
  }
}"#,
    )
    .unwrap();
    fs::write(
      dir.join("oh-package.json5"),
      r#"{
  "overrides": {
    "@ohos-rs/ability": "file:entry_mobile/../dist/ohos-rs-ability.har"
  }
}"#,
    )
    .unwrap();

    migrate_ability_split_dependencies(&dir).unwrap();

    let entry: Value =
      parse_json5(&fs::read_to_string(dir.join("entry_mobile/oh-package.json5")).unwrap()).unwrap();
    let deps = entry["dependencies"].as_object().unwrap();
    assert_eq!(
      deps["@ohos-rs/ability"].as_str().unwrap(),
      "file:../dist/ohos-rs-ability-1.2.3.har"
    );
    assert_eq!(
      deps["@ohos-rs/ability-plugin-permission"].as_str().unwrap(),
      "file:../dist/ohos-rs-ability-plugin-permission-1.2.3.har"
    );
    assert_eq!(deps.len(), 2, "only packed HARs may be added: {deps:?}");

    let root: Value =
      parse_json5(&fs::read_to_string(dir.join("oh-package.json5")).unwrap()).unwrap();
    let overrides = root["overrides"].as_object().unwrap();
    assert_eq!(
      overrides["@ohos-rs/ability"].as_str().unwrap(),
      "file:dist/ohos-rs-ability-1.2.3.har"
    );
    assert_eq!(
      overrides["@ohos-rs/ability-plugin-permission"]
        .as_str()
        .unwrap(),
      "file:dist/ohos-rs-ability-plugin-permission-1.2.3.har"
    );
    fs::remove_dir_all(&dir).ok();
  }

  #[test]
  fn legacy_root_ability_har_without_packed_artifacts_is_left_untouched() {
    let dir = std::env::temp_dir().join(format!(
      "tauri-cli-legacy-core-no-dist-{}",
      std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("entry_mobile")).unwrap();
    fs::write(dir.join("ability.har"), b"legacy").unwrap();
    let entry = r#"{
  "name": "entry_mobile",
  "dependencies": {
    "@ohos-rs/ability": "file:../ability.har"
  }
}"#;
    let root = r#"{
  "overrides": {
    "@ohos-rs/ability": "file:entry_mobile/../ability.har"
  }
}"#;
    fs::write(dir.join("entry_mobile/oh-package.json5"), entry).unwrap();
    fs::write(dir.join("oh-package.json5"), root).unwrap();

    migrate_ability_split_dependencies(&dir).unwrap();

    assert_eq!(
      fs::read_to_string(dir.join("entry_mobile/oh-package.json5")).unwrap(),
      entry
    );
    assert_eq!(
      fs::read_to_string(dir.join("oh-package.json5")).unwrap(),
      root
    );
    fs::remove_dir_all(&dir).ok();
  }

  #[test]
  fn unversioned_plugin_fallback_paths_are_repaired_by_migration() {
    let dir = std::env::temp_dir().join(format!(
      "tauri-cli-unversioned-plugin-fallback-{}",
      std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("entry_mobile")).unwrap();
    fs::create_dir_all(dir.join("dist")).unwrap();
    fs::write(dir.join("dist/ohos-rs-ability-1.0.0.har"), b"har").unwrap();
    fs::write(
      dir.join("dist/ohos-rs-ability-plugin-permission-1.0.0.har"),
      b"har",
    )
    .unwrap();
    fs::write(
      dir.join("dist/ohos-rs-ability-plugin-menu-1.0.0.har"),
      b"har",
    )
    .unwrap();
    fs::write(
      dir.join("entry_mobile/oh-package.json5"),
      r#"{
  "name": "entry_mobile",
  "dependencies": {
    "@ohos-rs/ability": "file:../dist/ohos-rs-ability-1.0.0.har",
    "@ohos-rs/ability-plugin-permission": "file:../dist/ohos-rs-ability-plugin-permission.har",
    "@ohos-rs/ability-plugin-menu": "file:../dist/ohos-rs-ability-plugin-menu-<version>.har"
  }
}"#,
    )
    .unwrap();
    fs::write(
      dir.join("oh-package.json5"),
      r#"{
  "overrides": {
    "@ohos-rs/ability-plugin-permission": "file:dist/ohos-rs-ability-plugin-permission.har",
    "@ohos-rs/ability-plugin-menu": "file:dist/ohos-rs-ability-plugin-menu-<version>.har"
  }
}"#,
    )
    .unwrap();

    migrate_ability_split_dependencies(&dir).unwrap();

    let entry: Value =
      parse_json5(&fs::read_to_string(dir.join("entry_mobile/oh-package.json5")).unwrap()).unwrap();
    let deps = entry["dependencies"].as_object().unwrap();
    assert_eq!(
      deps["@ohos-rs/ability-plugin-permission"].as_str().unwrap(),
      "file:../dist/ohos-rs-ability-plugin-permission-1.0.0.har"
    );
    assert_eq!(
      deps["@ohos-rs/ability-plugin-menu"].as_str().unwrap(),
      "file:../dist/ohos-rs-ability-plugin-menu-1.0.0.har"
    );
    let root: Value =
      parse_json5(&fs::read_to_string(dir.join("oh-package.json5")).unwrap()).unwrap();
    let overrides = root["overrides"].as_object().unwrap();
    assert_eq!(
      overrides["@ohos-rs/ability-plugin-permission"]
        .as_str()
        .unwrap(),
      "file:dist/ohos-rs-ability-plugin-permission-1.0.0.har"
    );
    assert_eq!(
      overrides["@ohos-rs/ability-plugin-menu"].as_str().unwrap(),
      "file:dist/ohos-rs-ability-plugin-menu-1.0.0.har"
    );
    fs::remove_dir_all(&dir).ok();
  }

  #[test]
  fn update_entry_ability_is_idempotent_with_quoted_static_plugins() {
    let dir =
      std::env::temp_dir().join(format!("tauri-cli-entry-idempotent-{}", std::process::id()));
    let ability_dir = dir.join("entry_mobile/src/main/ets/entryability");
    fs::create_dir_all(&ability_dir).unwrap();
    fs::write(
      ability_dir.join("EntryAbility.ets"),
      r#"import { invoke } from '@tauri/app';
import { NativeAbility, LazyPlugin } from '@ohos-rs/ability';

const STATIC_PLUGINS = new Map<string, () => unknown>();
// STATIC_PLUGINS.set('commented', new CommentedPlugin());
STATIC_PLUGINS.set("dialog", new DialogPlugin());

export default class EntryAbility extends NativeAbility {
  public bridgePlugins = [
    new LazyPlugin(() => new PermissionPlugin()),
  ];
}
"#,
    )
    .unwrap();
    let plugins = vec![
      PluginMeta {
        name: "dialog".to_string(),
        identifier: "@tauri/plugin-dialog".to_string(),
        class_name: "DialogPlugin".to_string(),
        har_path: std::path::PathBuf::new(),
      },
      PluginMeta {
        name: "commented".to_string(),
        identifier: "@tauri/plugin-commented".to_string(),
        class_name: "CommentedPlugin".to_string(),
        har_path: std::path::PathBuf::new(),
      },
    ];

    update_entry_ability(&dir, "entry_mobile", &plugins).unwrap();
    let once = fs::read_to_string(ability_dir.join("EntryAbility.ets")).unwrap();
    assert_eq!(
      once.matches("STATIC_PLUGINS.set(\"dialog\"").count(),
      1,
      "existing quoted registration must not be duplicated:\n{once}"
    );
    assert!(
      once
        .lines()
        .any(|line| line == "STATIC_PLUGINS.set('commented', new CommentedPlugin());"),
      "commented-out registration must not count as present:\n{once}"
    );
    assert!(once.contains("import DialogPlugin from '@tauri/plugin-dialog';"));
    assert!(once.contains("import CommentedPlugin from '@tauri/plugin-commented';"));

    update_entry_ability(&dir, "entry_mobile", &plugins).unwrap();
    assert_eq!(
      once,
      fs::read_to_string(ability_dir.join("EntryAbility.ets")).unwrap()
    );
    fs::remove_dir_all(&dir).ok();
  }

  #[test]
  fn sync_ignores_multiline_comments_outside_factories_and_closing_semicolon() {
    let mut lines: Vec<String> = vec![
      "import {".to_string(),
      "  NativeAbility,".to_string(),
      "  LazyPlugin,".to_string(),
      "  WebviewUrlPlugin,".to_string(),
      "} from '@ohos-rs/ability'".to_string(),
      String::new(),
      "export default class EntryAbility extends NativeAbility {".to_string(),
      "  protected   bridgePlugins = [ // array".to_string(),
      "    /*".to_string(),
      "    new LazyPlugin(() => new WebviewUrlPlugin()),".to_string(),
      "    */".to_string(),
      "    new LazyPlugin(() => new PermissionPlugin()),".to_string(),
      "  ];".to_string(),
      "  // new LazyPlugin(() => new AccessibilityPlugin()),".to_string(),
      "}".to_string(),
    ];
    sync_bridge_plugin_factories(&mut lines, "entry_mobile");
    let content = lines.join("\n");
    assert!(
      content.contains("    /*\n    new LazyPlugin(() => new WebviewUrlPlugin()),\n    */"),
      "commented-out obsolete entry must not be pruned:\n{content}"
    );
    assert!(
      content.contains("    new LazyPlugin(() => new AccessibilityPlugin()),"),
      "commented-out factory outside the array must not suppress the live entry:\n{content}"
    );
    assert!(
      content.contains("\n  ];\n"),
      "closing `];` must still be recognized:\n{content}"
    );
    assert_eq!(
      content
        .matches("new LazyPlugin(() => new WebviewUrlPlugin()),")
        .count(),
      1,
      "only the commented occurrence may remain:\n{content}"
    );
    let once = lines.clone();
    sync_bridge_plugin_factories(&mut lines, "entry_mobile");
    assert_eq!(once, lines);
  }

  #[test]
  fn legacy_aggregate_expansion_preserves_modifier_semicolon_and_ignores_block_comment() {
    let mut lines: Vec<String> = vec![
      "import {".to_string(),
      "  NativeAbility,".to_string(),
      "  allBridgePlugins,".to_string(),
      "} from '@ohos-rs/ability'".to_string(),
      String::new(),
      "export default class EntryAbility extends NativeAbility {".to_string(),
      "  /*".to_string(),
      "  public bridgePlugins = allBridgePlugins;".to_string(),
      "  */".to_string(),
      "  protected   bridgePlugins = allBridgePlugins; // legacy".to_string(),
      "}".to_string(),
    ];
    sync_bridge_plugin_factories(&mut lines, "entry_mobile");
    let content = lines.join("\n");
    assert!(
      content.contains("  /*\n  public bridgePlugins = allBridgePlugins;\n  */"),
      "block comment must stay untouched:\n{content}"
    );
    assert!(
      content.contains("  protected bridgePlugins = ["),
      "modifier and indentation must be preserved:\n{content}"
    );
    assert!(
      content.contains("\n  ];"),
      "trailing semicolon before a comment must be preserved:\n{content}"
    );
    assert!(
      !lines
        .iter()
        .any(|line| line.contains("protected   bridgePlugins = allBridgePlugins")),
      "the live aggregate line must be expanded:\n{content}"
    );
    let once = lines.clone();
    sync_bridge_plugin_factories(&mut lines, "entry_mobile");
    assert_eq!(once, lines);
  }

  #[test]
  fn type_only_core_imports_are_preserved() {
    let mut lines: Vec<String> = vec![
      "import type { NativeAbility, SomeType } from '@ohos-rs/ability'".to_string(),
      "import { LazyPlugin, PermissionPlugin, type Foo } from '@ohos-rs/ability'".to_string(),
      String::new(),
      "export default class EntryAbility extends NativeAbility {".to_string(),
      "  public bridgePlugins = [".to_string(),
      "    new LazyPlugin(() => new PermissionPlugin()),".to_string(),
      "  ]".to_string(),
      "}".to_string(),
    ];
    sync_bridge_plugin_factories(&mut lines, "entry_mobile");
    let content = lines.join("\n");
    assert_eq!(content.matches("import type {").count(), 1, "{content}");
    assert!(content.contains("  NativeAbility,"), "{content}");
    assert!(content.contains("  SomeType,"), "{content}");
    assert!(content.contains("  Foo,"), "{content}");
    assert!(!content.contains("type Foo"), "{content}");
    assert!(
      content.contains("import { PermissionPlugin } from '@ohos-rs/ability-plugin-permission'"),
      "{content}"
    );
  }

  const ABILITY_PLUGIN_HARS_FOR_TEST: [&str; 16] = [
    "accessibility",
    "account",
    "app-control",
    "autostart",
    "clipboard",
    "deep-link",
    "fault-injection",
    "files",
    "menu",
    "permission",
    "resource",
    "statusbar",
    "updater",
    "url",
    "webview",
    "window",
  ];

  #[test]
  fn core_har_version_rejects_placeholder_and_empty_version() {
    assert_eq!(core_har_version("ohos-rs-ability-1.0.0-beta.8.har"), Some("1.0.0-beta.8"));
    assert_eq!(core_har_version("ohos-rs-ability-<version>.har"), None);
    assert_eq!(core_har_version("ohos-rs-ability-.har"), None);
    assert_eq!(core_har_version("ohos-rs-ability.har"), None);
  }

  #[test]
  fn static_plugin_registration_detection_checks_every_occurrence_on_line() {
    let code = "STATIC_PLUGINS.set('a', new A()); STATIC_PLUGINS.set('b', new B());";
    assert!(line_has_static_plugin_reg(code, "a"));
    assert!(line_has_static_plugin_reg(code, "b"));
    assert!(!line_has_static_plugin_reg(code, "c"));
  }

  #[test]
  fn block_commented_import_lines_are_not_collected() {
    let lines: Vec<String> = vec![
      "/*".to_string(),
      "import { Fake } from '@ohos-rs/ability'".to_string(),
      "*/".to_string(),
      "import { Real } from '@ohos-rs/ability'".to_string(),
    ];
    let stmts = collect_import_statements(&lines);
    assert_eq!(stmts.len(), 1);
    assert_eq!(stmts[0].named_specs, vec!["Real".to_string()]);
  }

  #[test]
  fn prune_obsolete_array_entries_handles_wrapped_and_shared_line() {
    let mut body: Vec<String> = vec![
      "    new LazyPlugin(() => new KeptPlugin()),".to_string(),
      "    new LazyPlugin(() =>".to_string(),
      "      new OldPlugin()),".to_string(),
      "    new LazyPlugin(() => new Kept2Plugin()), new LazyPlugin(() => new Old2Plugin()),".to_string(),
    ];
    let removed = prune_obsolete_array_entries(
      &mut body,
      &["OldPlugin".to_string(), "Old2Plugin".to_string()],
    );
    assert_eq!(removed.len(), 2);
    let text = body.join("\n");
    assert!(text.contains("new KeptPlugin()"), "{text}");
    assert!(text.contains("new Kept2Plugin()"), "{text}");
    assert!(!text.contains("OldPlugin"), "{text}");
    assert!(!text.contains("Old2Plugin"), "{text}");
  }

  #[test]
  fn mask_code_text_preserves_byte_offsets_with_non_ascii() {
    let text = "// 中文注释\nconst s = '字符串值'; STATIC_PLUGINS.set('a', new A());";
    let masked = mask_code_text(text);
    assert_eq!(masked.len(), text.len(), "mask must preserve byte length");
    let marker = "STATIC_PLUGINS.set(";
    assert_eq!(
      masked.find(marker),
      text.find(marker),
      "code after non-ASCII masked content must keep its byte offset"
    );
    assert!(!masked.contains("中文注释"), "{masked}");
    assert!(!masked.contains("字符串值"), "{masked}");
    assert_eq!(
      masked.matches('\n').count(),
      text.matches('\n').count(),
      "newlines are preserved"
    );
  }

  #[test]
  fn static_plugin_registration_detection_ignores_strings_and_receiver_prefixes() {
    // The marker inside a string literal is data, not a registration.
    assert!(!line_has_static_plugin_reg(
      "const s = \"STATIC_PLUGINS.set('a', new A())\";",
      "a"
    ));
    assert!(!line_has_static_plugin_reg(
      "const s = 'x STATIC_PLUGINS.set(\\'a\\', 1)';",
      "a"
    ));
    // The receiver must be the bare identifier.
    assert!(!line_has_static_plugin_reg(
      "foo.STATIC_PLUGINS.set('a', new A());",
      "a"
    ));
    assert!(!line_has_static_plugin_reg(
      "MY_STATIC_PLUGINS.set('a', new A());",
      "a"
    ));
    // Double-quoted names match, and names must match exactly.
    assert!(line_has_static_plugin_reg(
      "  STATIC_PLUGINS.set(\"a\", new A());",
      "a"
    ));
    assert!(!line_has_static_plugin_reg(
      "STATIC_PLUGINS.set('ab', new A());",
      "a"
    ));
  }

  #[test]
  fn collect_import_statements_tracks_block_comment_across_continuation_lines() {
    let lines: Vec<String> = vec![
      "import Foo /* comment".to_string(),
      "*/ from '@ohos-rs/ability'".to_string(),
      "import { Real } from '@ohos-rs/ability'".to_string(),
    ];
    let stmts = collect_import_statements(&lines);
    let spans: Vec<(usize, usize)> = stmts.iter().map(|stmt| (stmt.start, stmt.end)).collect();
    assert_eq!(spans.len(), 2, "{spans:?}");
    assert_eq!(spans[0], (0, 1));
    assert_eq!(spans[1], (2, 2));
    assert_eq!(stmts[1].named_specs, vec!["Real".to_string()]);
  }

  #[test]
  fn prune_split_imports_preserves_type_only_and_kept_default_bindings() {
    let mut lines: Vec<String> = vec![
      "import OldDefault, { OldNamed, KeptNamed } from '@ohos-rs/ability-plugin-menu'"
        .to_string(),
      "import KeepDefault, { DropNamed } from '@ohos-rs/ability-plugin-webview'".to_string(),
      "import type { DropType, KeepType } from '@ohos-rs/ability-plugin-window'".to_string(),
      "import OtherDefault from '@tauri/app'".to_string(),
    ];
    let removed = prune_obsolete_split_imports(
      &mut lines,
      &[
        "OldDefault",
        "OldNamed",
        "DropNamed",
        "DropType",
        "OtherDefault",
      ],
    );
    assert!(removed.contains(&"OldDefault".to_string()), "{removed:?}");
    assert!(removed.contains(&"OldNamed".to_string()), "{removed:?}");
    assert!(removed.contains(&"DropNamed".to_string()), "{removed:?}");
    assert!(removed.contains(&"DropType".to_string()), "{removed:?}");
    let text = lines.join("\n");
    assert!(
      text.contains("import { KeptNamed } from '@ohos-rs/ability-plugin-menu'"),
      "{text}"
    );
    assert!(
      text.contains("import KeepDefault from '@ohos-rs/ability-plugin-webview'"),
      "{text}"
    );
    assert!(
      text.contains("import type { KeepType } from '@ohos-rs/ability-plugin-window'"),
      "{text}"
    );
    // A non-plugin module is untouched even when it imports an obsolete name.
    assert!(
      text.contains("import OtherDefault from '@tauri/app'"),
      "{text}"
    );
    assert!(text.contains("KeptNamed"), "{text}");
  }

  #[test]
  fn new_call_spans_tolerate_whitespace_and_keep_indentation() {
    let code = "    new  OldPlugin (); new\n  KeptPlugin()";
    let spans = find_new_call_spans(&code, "OldPlugin");
    assert_eq!(spans.len(), 1, "{spans:?}");
    assert_eq!(find_new_call_spans(&code, "KeptPlugin").len(), 1);
    assert!(find_new_call_spans("renew OldPlugin()", "OldPlugin").is_empty());
    assert!(find_new_call_spans("new OldPluginX()", "OldPlugin").is_empty());

    let mut body: Vec<String> = vec!["    new OldPlugin(), new KeptPlugin(),".to_string()];
    let removed = prune_obsolete_array_entries(&mut body, &["OldPlugin".to_string()]);
    assert_eq!(removed, vec!["new OldPlugin()".to_string()]);
    let updated = body.join("\n");
    assert!(
      updated.starts_with("    new KeptPlugin(),"),
      "leading indentation must survive: {updated:?}"
    );
  }

  #[test]
  fn import_binding_locals_includes_default_with_namespace() {
    let locals = import_binding_locals(
      "import PermissionPlugin, * as NS from '@ohos-rs/ability-plugin-permission'",
    );
    assert!(locals.contains(&"PermissionPlugin".to_string()), "{locals:?}");
    assert!(locals.contains(&"NS".to_string()), "{locals:?}");
  }

  #[test]
  fn render_ability_import_default_only_has_no_empty_named_block() {
    let rendered = render_ability_import(&[], &[("Ability".to_string(), false)]);
    assert_eq!(rendered, vec!["import Ability from '@ohos-rs/ability'".to_string()]);
  }

  #[test]
  fn type_only_lazy_plugin_is_dropped_when_value_import_exists() {
    let mut lines = vec![
      "import { LazyPlugin } from '@ohos-rs/ability'".to_string(),
      "import type { LazyPlugin } from '@ohos-rs/ability'".to_string(),
      String::new(),
      "export default class EntryAbility {".to_string(),
      "  public bridgePlugins = [".to_string(),
      "    new LazyPlugin(() => new PermissionPlugin()),".to_string(),
      "  ]".to_string(),
      "}".to_string(),
    ];
    sync_bridge_plugin_factories(&mut lines, "entry_mobile");
    let content = lines.join("\n");
    assert!(!content.contains("type LazyPlugin"), "{content}");
    assert_eq!(content.matches("  LazyPlugin,").count(), 1, "{content}");
  }

  #[test]
  fn aliased_lazy_plugin_does_not_suppress_canonical_import() {
    let mut lines = vec![
      "import { LazyPlugin as LP, PermissionPlugin } from '@ohos-rs/ability'".to_string(),
      String::new(),
      "export default class EntryAbility {".to_string(),
      "  public bridgePlugins = [".to_string(),
      "    new LP(() => new PermissionPlugin()),".to_string(),
      "  ]".to_string(),
      "}".to_string(),
    ];
    sync_bridge_plugin_factories(&mut lines, "entry_mobile");
    let content = lines.join("\n");
    assert!(content.contains("  LazyPlugin,"), "{content}");
  }

  #[test]
  fn ensure_current_entry_ability_template_accepts_current_templates() {
    let desktop = include_str!(
      "../../../templates/mobile/open-harmony/entry_desktop/src/main/ets/entryability/EntryAbility.ets.hbs"
    );
    let mobile = include_str!(
      "../../../templates/mobile/open-harmony/entry_mobile/src/main/ets/entryability/EntryAbility.ets.hbs"
    );
    let window_ability = include_str!(
      "../../../templates/mobile/open-harmony/entry_desktop/src/main/ets/windowability/WindowAbility.ets"
    );
    let module_json5 = include_str!(
      "../../../templates/mobile/open-harmony/entry_desktop/src/main/module.json5"
    );

    assert!(ensure_current_entry_ability_template(Path::new("."), "entry_mobile", mobile).is_ok());

    let project_dir = std::env::temp_dir().join(format!(
      "tauri-cli-entry-template-ok-{}",
      std::process::id()
    ));
    let _ = fs::remove_dir_all(&project_dir);
    let window_ability_path = project_dir
      .join("entry_desktop/src/main/ets/windowability/WindowAbility.ets");
    fs::create_dir_all(window_ability_path.parent().unwrap()).unwrap();
    fs::write(&window_ability_path, window_ability).unwrap();
    fs::write(
      project_dir.join("entry_desktop/src/main/module.json5"),
      module_json5,
    )
    .unwrap();
    assert!(
      ensure_current_entry_ability_template(&project_dir, "entry_desktop", desktop).is_ok()
    );
    let _ = fs::remove_dir_all(&project_dir);
  }

  #[test]
  fn ensure_current_entry_ability_template_rejects_old_hosts() {
    let old = "  async onCreate(want: Want, launchParam: AbilityConstant.LaunchParam): Promise<void> {\n    await super.onCreate(want, launchParam);\n  }\n";
    let err = ensure_current_entry_ability_template(Path::new("."), "entry_mobile", old)
      .unwrap_err()
      .to_string();
    assert!(err.contains("synchronous onCreate lifecycle barrier"), "{err}");
    assert!(err.contains("re-run `tauri ohos init`"), "{err}");

    let missing_barrier =
      "  onCreate(want: Want, launchParam: AbilityConstant.LaunchParam): void {\n  }\n";
    let err = ensure_current_entry_ability_template(Path::new("."), "entry_mobile", missing_barrier)
      .unwrap_err()
      .to_string();
    assert!(err.contains("synchronous onCreate lifecycle barrier"), "{err}");

    let poll_fallback = "  onCreate(want: Want): void {\n    // tauri-plugin-init-barrier\n    tauri_init_plugins();\n  }\n";
    let err =
      ensure_current_entry_ability_template(Path::new("."), "entry_mobile", poll_fallback)
        .unwrap_err()
        .to_string();
    assert!(err.contains("plugin-registry poll fallback"), "{err}");

    // A host generated from the pre-per-session template (commit 19a89568c):
    // barriers and poll fallback are current, but the process-level
    // `pluginsInitialized` guard would skip initialization for a new Ability
    // session.
    let per_session_old = "  private static pluginsInitialized: boolean = false;\n  onCreate(want: Want): void {\n    // tauri-plugin-init-barrier\n    while (plugins.length === 0 && attempts < 12) {\n    }\n    if (!EntryAbility.pluginsInitialized) {\n      tauri_init_plugins();\n      EntryAbility.pluginsInitialized = true;\n    }\n  }\n";
    let err =
      ensure_current_entry_ability_template(Path::new("."), "entry_mobile", per_session_old)
        .unwrap_err()
        .to_string();
    assert!(err.contains("per-session plugin init"), "{err}");
  }

  #[test]
  fn ensure_current_entry_ability_template_rejects_incomplete_desktop_host() {
    let desktop = include_str!(
      "../../../templates/mobile/open-harmony/entry_desktop/src/main/ets/entryability/EntryAbility.ets.hbs"
    );
    let project_dir = std::env::temp_dir().join(format!(
      "tauri-cli-entry-template-missing-{}",
      std::process::id()
    ));
    let _ = fs::remove_dir_all(&project_dir);
    fs::create_dir_all(&project_dir).unwrap();
    let err = ensure_current_entry_ability_template(&project_dir, "entry_desktop", desktop)
      .unwrap_err()
      .to_string();
    assert!(err.contains("windowability/WindowAbility.ets"), "{err}");
    assert!(
      err.contains("module.json5 WindowAbility (launchType multiton)"),
      "{err}"
    );
    assert!(!err.contains("independentWindowAbility"), "{err}");
    let _ = fs::remove_dir_all(&project_dir);
  }
}
