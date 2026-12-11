mod adapter;
mod convert;
pub mod host;

use std::{
    collections::HashSet,
    ffi::CString,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

use alterbot_abi::{PluginModule, load_module_constructor};
use anyhow::{Context, Result, bail};
use libloading::Library;
use stabby::string::String as StabbyString;
use twilight_http::Client as HttpClient;

use adapter::LoadedLibrary;
pub use adapter::NativeModule;
pub use convert::to_bot_event;

static LOAD_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Exported symbol name inside dynamic plugin libraries that returns
/// `stabby::result::Result<PluginModule, StabbyString>`.
const PLUGIN_CONSTRUCTOR_SYMBOL: &[u8] = b"alterbot_plugin_constructor\0";

#[allow(clippy::undocumented_unsafe_blocks, unsafe_code)]
fn load_plugin_module(lib: &Library, path: &Path) -> Result<PluginModule> {
    let symbol = CString::from_vec_with_nul(PLUGIN_CONSTRUCTOR_SYMBOL.to_vec())
        .context("Invalid plugin constructor symbol name")?;

    let constructor = unsafe { load_module_constructor(lib, &symbol) }
        .map_err(|err| anyhow::anyhow!(err))
        .with_context(|| format!("Failed to load constructor symbol from {}", path.display()))?;

    let raw_res = constructor();
    let std_res: std::result::Result<PluginModule, StabbyString> = raw_res.into();
    std_res
        .map_err(|e| anyhow::anyhow!(String::from(e)))
        .with_context(|| format!("Failed to construct PluginModule from {}", path.display()))
}

fn load_plugin(path: &Path, staging_dir: &Path) -> Result<(PluginModule, LoadedLibrary)> {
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

    #[allow(clippy::undocumented_unsafe_blocks, unsafe_code)]
    let lib = unsafe { Library::new(&temp_path) }.with_context(|| {
        let _ = std::fs::remove_file(&temp_path);
        format!("Failed to open dynamic library at {}", temp_path.display())
    })?;

    let module = match load_plugin_module(&lib, path) {
        Ok(module) => module,
        Err(err) => {
            drop(lib);
            let _ = std::fs::remove_file(&temp_path);
            return Err(err);
        }
    };

    let loaded_lib = LoadedLibrary {
        lib: Some(lib),
        temp_path,
    };

    Ok((module, loaded_lib))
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

    let (raw_module, lib) = load_plugin(path, staging_dir)?;
    let module = NativeModule::from_raw(raw_module, file_name, lib, http)?;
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
