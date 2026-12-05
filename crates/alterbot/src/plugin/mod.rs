mod adapter;
mod convert;
mod host;

use std::{collections::HashSet, path::Path};

use abi_stable::library::{RawLibrary, lib_header_from_raw_library};
use alterbot_ext::abi::PluginModuleRef;
use anyhow::{Context, Result, bail};
use twilight_http::Client as HttpClient;

use crate::module::{Module, ModuleEntry};
use adapter::NativeModule;

fn load_plugin(path: &Path) -> Result<PluginModuleRef> {
    let lib = RawLibrary::load_at(path)
        .with_context(|| format!("Failed to open dynamic library at {}", path.display()))?;

    let header = unsafe { lib_header_from_raw_library(&lib) }
        .with_context(|| format!("Failed to read ABI header from {}", path.display()))?;

    let module = header
        .init_root_module::<PluginModuleRef>()
        .with_context(|| format!("Failed to initialise plugin module from {}", path.display()))?;

    std::mem::forget(lib);

    Ok(module)
}

pub fn load_dir(
    dir: impl AsRef<Path>,
    http: &'static HttpClient,
) -> Result<Vec<&'static dyn Module>> {
    let dir = dir.as_ref();
    let mut loaded = Vec::new();
    let mut seen = HashSet::new();

    if !dir.exists() {
        return Ok(loaded);
    }

    let mut entries = std::fs::read_dir(dir)?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            p.extension()
                .is_some_and(|ext| ext == std::env::consts::DLL_EXTENSION)
        })
        .collect::<Vec<_>>();

    entries.sort();

    for path in entries {
        let raw = load_plugin(&path)?;
        let module = NativeModule::from_raw(raw, http)?;

        if !seen.insert(module.name()) {
            bail!(
                "Duplicate native plugin '{}' found at {}",
                module.name(),
                path.display()
            );
        }

        let static_ref: &'static dyn Module = Box::leak(Box::new(module));
        tracing::info!(plugin = static_ref.name(), path = %path.display(), "Loaded native plugin");
        loaded.push(static_ref);
    }

    Ok(loaded)
}

pub fn load_all_modules(
    plugins_dir: impl AsRef<Path>,
    http: &'static HttpClient,
) -> Result<Vec<&'static dyn Module>> {
    let mut modules: Vec<&'static dyn Module> = inventory::iter::<ModuleEntry>()
        .map(|entry| entry.module)
        .collect();

    let mut seen: HashSet<&'static str> = modules.iter().map(|m| m.name()).collect();

    for module in load_dir(plugins_dir, http)? {
        if !seen.insert(module.name()) {
            bail!(
                "Native plugin '{}' conflicts with a built-in module",
                module.name()
            );
        }
        modules.push(module);
    }

    Ok(modules)
}
