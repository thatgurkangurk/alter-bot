mod adapter;
mod convert;
mod host;
mod modules;

use std::path::Path;

use anyhow::{Result, anyhow};
use twilight_http::Client as HttpClient;
use wasmtime::{
    Config, Engine,
    component::{HasSelf, Linker},
};

use crate::module::{Module, ModuleEntry};
use adapter::WasmModule;
use host::{Alterbot, HostState};

pub struct WasmRuntime {
    engine: Engine,
    linker: Linker<HostState>,
}

impl WasmRuntime {
    pub fn new() -> Result<Self> {
        let mut config = Config::new();
        config.wasm_component_model(true);

        let engine =
            Engine::new(&config).map_err(|e| anyhow!("failed to create wasmtime engine: {e:?}"))?;
        let mut linker = Linker::<HostState>::new(&engine);

        wasmtime_wasi::p2::add_to_linker_async(&mut linker)
            .map_err(|e| anyhow!("failed to add WASI p2 to linker: {e:?}"))?;
        Alterbot::add_to_linker::<HostState, HasSelf<HostState>>(&mut linker, |state| state)
            .map_err(|e| anyhow!("failed to add alterbot:plugin/host to linker: {e:?}"))?;

        Ok(Self { engine, linker })
    }

    pub async fn load_dir(
        &self,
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
            .filter(|p| p.extension().is_some_and(|ext| ext == "wasm"))
            .collect::<Vec<_>>();

        entries.sort();

        for path in entries {
            let module = WasmModule::load(&self.engine, &self.linker, &path, http).await?;
            let static_ref: &'static dyn Module = Box::leak(Box::new(module));
            tracing::info!(plugin = static_ref.name(), path = %path.display(), "Loaded WASM module");
            loaded.push(static_ref);
        }

        Ok(loaded)
    }
}

/// Collects all compile-time Rust modules + startup WASM modules
pub async fn load_all_modules(
    plugins_dir: impl AsRef<Path>,
    http: &'static HttpClient,
) -> Result<Vec<&'static dyn Module>> {
    let mut modules: Vec<&'static dyn Module> = inventory::iter::<ModuleEntry>()
        .map(|entry| entry.module)
        .collect();

    let runtime = WasmRuntime::new()?;
    let wasm_modules = runtime.load_dir(plugins_dir, http).await?;
    modules.extend(wasm_modules);

    Ok(modules)
}
