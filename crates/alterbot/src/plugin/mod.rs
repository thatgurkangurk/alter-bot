mod adapter;
mod convert;
pub mod host;

use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

use abi_stable::library::{RawLibrary, lib_header_from_raw_library};
use alterbot_ext::abi::PluginModuleRef;
use anyhow::{Context, Result, bail};
use twilight_http::Client as HttpClient;

use adapter::LoadedLibrary;
pub use adapter::NativeModule;
pub use convert::to_bot_event;

static LOAD_COUNTER: AtomicU64 = AtomicU64::new(0);

#[allow(clippy::undocumented_unsafe_blocks, unsafe_code)]
fn load_root_module(raw: &RawLibrary, path: &Path) -> Result<PluginModuleRef> {
    // raw was just loaded so its safe to read the header here
    let header = unsafe { lib_header_from_raw_library(raw) }
        .with_context(|| format!("Failed to read ABI header from {}", path.display()))?;

    header
        .init_root_module::<PluginModuleRef>()
        .with_context(|| format!("Failed to initialise plugin module from {}", path.display()))
}

fn load_plugin(path: &Path, staging_dir: &Path) -> Result<(PluginModuleRef, LoadedLibrary)> {
    std::fs::create_dir_all(staging_dir)?;

    let id = LOAD_COUNTER.fetch_add(1, Ordering::Relaxed);
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("plugin");
    let temp_path: PathBuf =
        staging_dir.join(format!("{stem}-{id}.{}", std::env::consts::DLL_EXTENSION));

    std::fs::copy(path, &temp_path).with_context(|| {
        format!(
            "Failed to stage plugin {} to {}",
            path.display(),
            temp_path.display()
        )
    })?;

    let raw = RawLibrary::load_at(&temp_path).with_context(|| {
        let _ = std::fs::remove_file(&temp_path);
        format!("Failed to open dynamic library at {}", temp_path.display())
    })?;

    let module = match load_root_module(&raw, path) {
        Ok(module) => module,
        Err(err) => {
            drop(raw);
            let _ = std::fs::remove_file(&temp_path);
            return Err(err);
        }
    };

    let lib = LoadedLibrary {
        raw: Some(raw),
        temp_path,
    };

    Ok((module, lib))
}

pub fn load_single_dynamic_plugin(
    path: &Path,
    staging_dir: &Path,
    http: &'static HttpClient,
    builtin_names: &HashSet<&'static str>,
) -> Result<NativeModule> {
    let file_name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_owned();

    let (raw, lib) = load_plugin(path, staging_dir)?;
    let module = NativeModule::from_raw(raw, file_name, lib, http)?;
    let name = module.plugin_name();

    if builtin_names.contains(name) {
        bail!("Dynamic plugin '{name}' conflicts with a built-in module");
    }

    Ok(module)
}

pub fn load_dynamic_plugins(
    dir: impl AsRef<Path>,
    http: &'static HttpClient,
    builtin_names: &HashSet<&'static str>,
) -> Result<Vec<NativeModule>> {
    let dir = dir.as_ref();
    let mut loaded = Vec::new();
    let mut seen = HashSet::new();

    if !dir.exists() {
        return Ok(loaded);
    }

    let staging_dir = dir.join(".staging");
    let _ = std::fs::remove_dir_all(&staging_dir);

    let mut entries = std::fs::read_dir(dir)?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            p.is_file()
                && p.extension()
                    .is_some_and(|ext| ext == std::env::consts::DLL_EXTENSION)
        })
        .collect::<Vec<_>>();

    entries.sort();

    for path in entries {
        let module = load_single_dynamic_plugin(&path, &staging_dir, http, builtin_names)?;
        let name = module.plugin_name().to_owned();

        if !seen.insert(name.clone()) {
            bail!(
                "Duplicate dynamic plugin '{name}' found at {}",
                path.display()
            );
        }

        tracing::info!(plugin = %name, path = %path.display(), "Loaded dynamic plugin");
        loaded.push(module);
    }

    Ok(loaded)
}
