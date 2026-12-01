// Copyright 2019-2024 Tauri Programme within The Commons Conservancy
// SPDX-License-Identifier: Apache-2.0
// SPDX-License-Identifier: MIT

use std::{error::Error, path::PathBuf};

use schemars::schema::Schema;
use serde::Deserialize;
use tauri_utils::{
  acl::{capability::Capability, Permission, Scopes},
  config::Config,
  write_if_changed,
};

macro_rules! schema {
  ($name:literal, $path:ty) => {
    (concat!($name, ".schema.json"), schemars::schema_for!($path))
  };
}

#[derive(Deserialize)]
pub struct VersionMetadata {
  tauri: String,
}

pub fn main() -> Result<(), Box<dyn Error>> {
  let schemas = [
    schema!("capability", Capability),
    schema!("permission", Permission),
    schema!("scope", Scopes),
  ];

  let out = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR")?);

  let schemas_dir = out.join("schemas");
  std::fs::create_dir_all(&schemas_dir)?;

  for (filename, schema) in schemas {
    let schema = serde_json::to_string_pretty(&schema)?;
    write_if_changed(schemas_dir.join(filename), &schema)?;
  }

  // write config schema file
  {
    let metadata = include_str!("../tauri-cli/metadata-v2.json");
    let tauri_ver = serde_json::from_str::<VersionMetadata>(metadata)?.tauri;

    // set id for generated schema
    let (filename, mut config_schema) = schema!("config", Config);
    let schema_metadata = config_schema.schema.metadata.as_mut().unwrap();
    schema_metadata.id = Some(format!("https://schema.tauri.app/config/{tauri_ver}"));

    // review tauri#262 (T262R-1): schemars 0.8 has no attribute that maps
    // to the `minProperties` keyword, so the derived schema for
    // `OpenHarmonyRequestPermissions` cannot express the handwritten
    // visitor's empty-object rejection on its own (`deny_unknown_fields`
    // covers the unknown-key half via the struct's serde attribute; this
    // step covers the empty-object half). Set it here so editor/IDE schema
    // validation rejects `{}` the same way `tauri ohos init/build` does,
    // instead of only failing at the CLI.
    if let Some(Schema::Object(definition)) = config_schema
      .definitions
      .get_mut("OpenHarmonyRequestPermissions")
    {
      definition
        .object
        .get_or_insert_with(Default::default)
        .min_properties = Some(1);
    }

    let config_schema = serde_json::to_string_pretty(&config_schema)?;
    write_if_changed(schemas_dir.join(filename), &config_schema)?;
    write_if_changed(out.join("../tauri-cli/config.schema.json"), config_schema)?;
  }

  Ok(())
}
