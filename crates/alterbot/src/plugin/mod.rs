mod adapter;
mod convert;
mod host;

use std::path::Path;

use anyhow::Result;
use twilight_http::Client as HttpClient;

use crate::module::{Module, ModuleEntry};
use adapter::NativeModule;

pub fn load_dir(
    dir: impl AsRef<Path>,
    http: &'static HttpClient,
) -> Result<Vec<&'static dyn Module>> {
    let dir = dir.as_ref();
    let mut loaded = Vec::new();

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
        let module = NativeModule::load(&path, http)?;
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

    let native_modules = load_dir(plugins_dir, http)?;
    modules.extend(native_modules);

    Ok(modules)
}
