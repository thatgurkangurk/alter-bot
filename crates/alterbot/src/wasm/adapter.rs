use std::path::Path;

use anyhow::{Result, anyhow};
use async_trait::async_trait;
use tokio::sync::Mutex;
use twilight_http::Client as HttpClient;
use twilight_model::gateway::event::Event;
use wasmtime::{
    Engine, Store,
    component::{Component, Linker},
};

use super::{
    convert::to_wit_event,
    host::{Alterbot, HostState},
};
use crate::module::{Module, ModuleCommand};

struct InstanceState {
    store: Store<HostState>,
    bindings: Alterbot,
}

pub struct WasmModule {
    name: &'static str,
    depends_on: &'static [&'static str],
    inner: Mutex<InstanceState>,
}

impl WasmModule {
    pub async fn load(
        engine: &Engine,
        linker: &Linker<HostState>,
        path: &Path,
        http: &'static HttpClient,
    ) -> Result<Self> {
        let component = Component::from_file(engine, path)
            .map_err(|e| anyhow!("failed to compile WASM component {}: {e:?}", path.display()))?;

        let fallback_name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("wasm_module")
            .to_string();

        let mut store = Store::new(engine, HostState::new(fallback_name, http));

        let bindings = Alterbot::instantiate_async(&mut store, &component, linker)
            .await
            .map_err(|e| anyhow!("failed to instantiate {}: {e:?}", path.display()))?;

        let raw_name = bindings
            .call_name(&mut store)
            .await
            .map_err(|e| anyhow!("failed to call name: {e:?}"))?;
        store.data_mut().module_name = raw_name.clone();
        let name: &'static str = Box::leak(raw_name.into_boxed_str());

        let raw_deps = bindings
            .call_depends_on(&mut store)
            .await
            .map_err(|e| anyhow!("failed to call depends-on: {e:?}"))?;
        let leaked_deps: Vec<&'static str> = raw_deps
            .into_iter()
            .map(|d| -> &'static str { Box::leak(d.into_boxed_str()) })
            .collect();
        let depends_on: &'static [&'static str] = Box::leak(leaked_deps.into_boxed_slice());

        Ok(Self {
            name,
            depends_on,
            inner: Mutex::new(InstanceState { store, bindings }),
        })
    }
}

#[async_trait]
impl Module for WasmModule {
    fn name(&self) -> &'static str {
        self.name
    }

    fn depends_on(&self) -> &'static [&'static str] {
        self.depends_on
    }

    fn commands(&self) -> Vec<ModuleCommand> {
        Vec::new()
    }

    async fn init(&self) -> Result<()> {
        let mut guard = self.inner.lock().await;
        let InstanceState { store, bindings } = &mut *guard;

        bindings
            .call_init(store)
            .await
            .map_err(|e| anyhow!("WASM trap in '{}' init: {e:?}", self.name))?
            .map_err(|err| anyhow!("WASM module '{}' init failed: {err}", self.name))
    }

    async fn handle_event(&self, event: &Event) -> Result<()> {
        let wit_event = to_wit_event(event);

        let mut guard = self.inner.lock().await;
        let InstanceState { store, bindings } = &mut *guard;

        bindings
            .call_handle_event(store, &wit_event)
            .await
            .map_err(|e| anyhow!("WASM trap in '{}' handle_event: {e:?}", self.name))?
            .map_err(|err| anyhow!("WASM module '{}' handle_event failed: {err}", self.name))
    }
}
