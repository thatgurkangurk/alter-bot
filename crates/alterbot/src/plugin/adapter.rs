use std::{path::PathBuf, sync::Arc};

use abi_stable::library::RawLibrary;
use abi_stable::std_types::RResult;
use alterbot_ext::{
    abi::{FfiBytes, FfiJson, PluginModuleRef},
    plugin::types::{BotEvent, FfiCommandScope},
};
use anyhow::{Context, Result, anyhow};
use twilight_http::Client as HttpClient;
use twilight_model::{
    application::{
        command::Command,
        interaction::{InteractionData, application_command::CommandData},
    },
    gateway::payload::incoming::InteractionCreate,
    id::Id,
};

use crate::module::{CommandFn, CommandScope, ModuleCommand};

pub(super) struct LoadedLibrary {
    pub raw: Option<RawLibrary>,
    pub temp_path: PathBuf,
}

impl Drop for LoadedLibrary {
    fn drop(&mut self) {
        // Drop RawLibrary (dlclose) BEFORE removing the staged .so file
        self.raw.take();
        let _ = std::fs::remove_file(&self.temp_path);
    }
}

pub struct NativeModule {
    name: Arc<str>,
    file_name: String,
    depends_on: Vec<Arc<str>>,
    http: &'static HttpClient,
    module: PluginModuleRef,
    commands: Vec<ModuleCommand>,
    _lib: Arc<LoadedLibrary>,
}

impl NativeModule {
    pub async fn handle_http(&self, payload: FfiBytes) -> Result<FfiBytes> {
        match (self.module.handle_http())(payload).await {
            RResult::ROk(bytes) => Ok(bytes),
            RResult::RErr(err) => Err(anyhow!("{err}")),
        }
    }

    pub(super) fn from_raw(
        module: PluginModuleRef,
        file_name: String,
        lib: LoadedLibrary,
        http: &'static HttpClient,
    ) -> Result<Self> {
        let lib = Arc::new(lib);
        let name: Arc<str> = Arc::from((module.name())().into_string());

        let depends_on: Vec<Arc<str>> = (module.depends_on())()
            .into_iter()
            .map(|d| Arc::from(d.into_string()))
            .collect();

        let raw_commands = (module.commands())();
        let mut commands = Vec::with_capacity(raw_commands.len());

        for def in raw_commands {
            let cmd_name: Arc<str> = Arc::from(def.name.into_string());
            let scope = match def.scope {
                FfiCommandScope::Global => CommandScope::Global,
                FfiCommandScope::Guild(id) => CommandScope::Guild(Id::new(id)),
            };

            let cmd_model: Command = FfiJson::from(def.command)
                .decode()
                .with_context(|| format!("Failed to decode command '{cmd_name}' from '{name}'"))?;

            let run: CommandFn = {
                let plugin_name = Arc::clone(&name);
                let cmd_name = Arc::clone(&cmd_name);
                let lib = Arc::clone(&lib);
                Arc::new(move |interaction, data| {
                    let keep_alive = Arc::clone(&lib);
                    let plugin_name = Arc::clone(&plugin_name);
                    let cmd_name = Arc::clone(&cmd_name);
                    Box::pin(async move {
                        let res = dispatch_command(
                            module,
                            &plugin_name,
                            &cmd_name,
                            interaction,
                            data,
                            false,
                        )
                        .await;
                        drop(keep_alive);
                        res
                    })
                })
            };

            let autocomplete: Option<CommandFn> = def.has_autocomplete.then(|| {
                let plugin_name = Arc::clone(&name);
                let cmd_name = Arc::clone(&cmd_name);
                let lib = Arc::clone(&lib);
                let f: CommandFn = Arc::new(move |interaction, data| {
                    let keep_alive = Arc::clone(&lib);
                    let plugin_name = Arc::clone(&plugin_name);
                    let cmd_name = Arc::clone(&cmd_name);
                    Box::pin(async move {
                        let res = dispatch_command(
                            module,
                            &plugin_name,
                            &cmd_name,
                            interaction,
                            data,
                            true,
                        )
                        .await;
                        drop(keep_alive);
                        res
                    })
                });
                f
            });

            commands.push(ModuleCommand {
                name: cmd_name,
                scope,
                builder: Arc::new(move || cmd_model.clone()),
                run,
                autocomplete,
            });
        }

        Ok(Self {
            name,
            file_name,
            depends_on,
            http,
            module,
            commands,
            _lib: lib,
        })
    }

    pub fn plugin_name(&self) -> &str {
        &self.name
    }

    pub fn file_name(&self) -> &str {
        &self.file_name
    }

    pub fn depends_on(&self) -> &[Arc<str>] {
        &self.depends_on
    }

    pub fn commands(&self) -> Vec<ModuleCommand> {
        self.commands.clone()
    }

    pub async fn init(&self) -> Result<()> {
        #[allow(clippy::expect_used)]
        let app_id = *crate::context::CTX
            .application_id
            .get()
            .expect("application_id not initialised");

        let ctx = crate::plugin::host::make_host_context(self.http, app_id, &self.name);

        (self.module.init())(ctx)
            .await
            .into_result()
            .map_err(|err| anyhow!("Native plugin '{}' init failed: {err}", self.name))
    }

    pub async fn unload(&self) -> Result<()> {
        (self.module.unload())()
            .await
            .into_result()
            .map_err(|err| anyhow!("Native plugin '{}' unload failed: {err}", self.name))
    }

    pub async fn handle_bot_event(&self, bot_event: BotEvent) -> Result<()> {
        (self.module.handle_event())(bot_event)
            .await
            .into_result()
            .map_err(|err| anyhow!("Native plugin '{}' handle_event failed: {err}", self.name))
    }
}

async fn dispatch_command(
    module: PluginModuleRef,
    plugin_name: &str,
    cmd_name: &str,
    mut interaction: Box<InteractionCreate>,
    data: Box<CommandData>,
    is_autocomplete: bool,
) -> Result<()> {
    let data_bytes = FfiJson::new(&*data)
        .map(FfiJson::into_bytes)
        .map_err(|e| anyhow!("Failed to encode CommandData: {e}"))?;

    interaction.data = Some(InteractionData::ApplicationCommand(data));

    let interaction_bytes = FfiJson::new(&*interaction)
        .map(FfiJson::into_bytes)
        .map_err(|e| anyhow!("Failed to encode InteractionCreate: {e}"))?;

    let fut = if is_autocomplete {
        (module.autocomplete())(cmd_name.into(), interaction_bytes, data_bytes)
    } else {
        (module.run_command())(cmd_name.into(), interaction_bytes, data_bytes)
    };

    fut.await
        .into_result()
        .map_err(|err| anyhow!("Native plugin '{plugin_name}' command '{cmd_name}' failed: {err}"))
}
