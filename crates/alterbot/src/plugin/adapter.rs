use std::path::Path;

use abi_stable::library::RootModule;
use alterbot_ext::abi::PluginModuleRef;
use anyhow::{Result, anyhow};
use async_trait::async_trait;
use twilight_http::Client as HttpClient;
use twilight_model::gateway::event::Event;

use super::{convert::to_bot_event, host::make_host_context};
use crate::module::{Module, ModuleCommand};

pub struct NativeModule {
    name: &'static str,
    depends_on: &'static [&'static str],
    http: &'static HttpClient,
    module: PluginModuleRef,
}

impl NativeModule {
    pub fn load(path: &Path, http: &'static HttpClient) -> Result<Self> {
        let module = PluginModuleRef::load_from_file(path)
            .map_err(|e| anyhow!("failed to load native plugin {}: {e}", path.display()))?;

        let name: &'static str = Box::leak((module.name())().into_string().into_boxed_str());

        let leaked_deps: Vec<&'static str> = (module.depends_on())()
            .into_iter()
            .map(|d| -> &'static str { Box::leak(d.into_string().into_boxed_str()) })
            .collect();
        let depends_on: &'static [&'static str] = Box::leak(leaked_deps.into_boxed_slice());

        Ok(Self {
            name,
            depends_on,
            http,
            module,
        })
    }
}

#[async_trait]
impl Module for NativeModule {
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
        let ctx = make_host_context(self.http, self.name);

        (self.module.init())(ctx)
            .await
            .into_result()
            .map_err(|err| anyhow!("Native plugin '{}' init failed: {err}", self.name))
    }

    async fn handle_event(&self, event: &Event) -> Result<()> {
        let bot_event = to_bot_event(event);

        (self.module.handle_event())(bot_event)
            .await
            .into_result()
            .map_err(|err| anyhow!("Native plugin '{}' handle_event failed: {err}", self.name))
    }
}
