// src/plugin/host.rs
use std::path::{Path, PathBuf};

use abi_stable::std_types::{RResult, RStr, RString};
use alterbot_ext::plugin::{PluginHostApi, host::LogLevel};

use crate::consts::DATA_DIR;

pub struct PluginHost {
    pub plugin_name: String,
}

impl PluginHostApi for PluginHost {
    fn log(&self, level: LogLevel, msg: RStr<'_>) {
        let plugin = self.plugin_name.as_str();
        let message = msg.as_str();
        match level {
            LogLevel::Debug => tracing::debug!(target: "alterbot::plugin", %plugin, "{message}"),
            LogLevel::Info => tracing::info!(target: "alterbot::plugin", %plugin, "{message}"),
            LogLevel::Warn => tracing::warn!(target: "alterbot::plugin", %plugin, "{message}"),
            LogLevel::Error => tracing::error!(target: "alterbot::plugin", %plugin, "{message}"),
        }
    }

    fn get_plugin_data_dir(&self) -> RResult<RString, RString> {
        match resolve_plugin_data_dir(&self.plugin_name) {
            Ok(dir) => RResult::ROk(dir.to_string_lossy().into_owned().into()),
            Err(e) => RResult::RErr(e.into()),
        }
    }
}

fn sanitise_plugin_dir_name(name: &str) -> Result<String, String> {
    let sanitised: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();

    if sanitised.trim_matches('_').is_empty() {
        return Err(format!("Invalid plugin name for data directory: '{name}'"));
    }

    let is_windows_reserved = matches!(
        sanitised.to_ascii_uppercase().as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    );

    if is_windows_reserved {
        Ok(format!("_{sanitised}"))
    } else {
        Ok(sanitised)
    }
}

fn resolve_plugin_data_dir(plugin_name: &str) -> Result<PathBuf, String> {
    let safe_name = sanitise_plugin_dir_name(plugin_name)?;

    let base_dir = Path::new(DATA_DIR).join("plugins");
    std::fs::create_dir_all(&base_dir)
        .map_err(|e| format!("Failed to create plugins base directory: {e}"))?;

    let canonical_base = base_dir
        .canonicalize()
        .map_err(|e| format!("Failed to canonicalise plugins base directory: {e}"))?;

    let target_dir = canonical_base.join(&safe_name);
    if let Ok(meta) = std::fs::symlink_metadata(&target_dir)
        && meta.file_type().is_symlink()
    {
        return Err("Refusing to use symlinked plugin data directory".to_string());
    }

    std::fs::create_dir_all(&target_dir)
        .map_err(|e| format!("Failed to create plugin data directory: {e}"))?;

    let canonical_target = target_dir
        .canonicalize()
        .map_err(|e| format!("Failed to canonicalise plugin data directory: {e}"))?;

    if !canonical_target.starts_with(&canonical_base) || canonical_target == canonical_base {
        return Err("Plugin data directory escaped base directory".to_string());
    }

    Ok(canonical_target)
}
