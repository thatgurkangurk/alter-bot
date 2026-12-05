use std::{path::Path, sync::Arc};

use abi_stable::library::RootModule;
use alterbot_ext::{
    abi::{FfiJson, PluginModuleRef},
    plugin::types::FfiCommandScope,
};
use anyhow::{Context, Result, anyhow};
use async_trait::async_trait;
use twilight_http::Client as HttpClient;
use twilight_model::{
    application::{command::Command, interaction::application_command::CommandData},
    gateway::{event::Event, payload::incoming::InteractionCreate},
    id::Id,
};

use super::convert::to_bot_event;
use crate::module::{CommandFn, CommandScope, Module, ModuleCommand};

pub struct NativeModule {
    name: &'static str,
    depends_on: &'static [&'static str],
    http: &'static HttpClient,
    module: PluginModuleRef,
    commands: Vec<ModuleCommand>,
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

        let raw_commands = (module.commands())();
        let mut commands = Vec::with_capacity(raw_commands.len());

        for def in raw_commands {
            let cmd_name: &'static str = Box::leak(def.name.into_string().into_boxed_str());
            let scope = match def.scope {
                FfiCommandScope::Global => CommandScope::Global,
                FfiCommandScope::Guild(id) => CommandScope::Guild(Id::new(id)),
            };

            let cmd_model: Command = FfiJson::from(def.command)
                .decode()
                .with_context(|| format!("Failed to decode command '{cmd_name}' from '{name}'"))?;

            let run: CommandFn = Arc::new(move |interaction, data| {
                Box::pin(dispatch_command(
                    module,
                    name,
                    cmd_name,
                    interaction,
                    data,
                    false,
                ))
            });

            let autocomplete: Option<CommandFn> = def.has_autocomplete.then(|| {
                let f: CommandFn = Arc::new(move |interaction, data| {
                    Box::pin(dispatch_command(
                        module,
                        name,
                        cmd_name,
                        interaction,
                        data,
                        true,
                    ))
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
            depends_on,
            http,
            module,
            commands,
        })
    }
}

async fn dispatch_command(
    module: PluginModuleRef,
    plugin_name: &'static str,
    cmd_name: &'static str,
    mut interaction: Box<InteractionCreate>,
    data: Box<CommandData>,
    is_autocomplete: bool,
) -> Result<()> {
    let data_bytes = FfiJson::new(&*data)
        .map(FfiJson::into_bytes)
        .map_err(|e| anyhow!("Failed to encode CommandData: {e}"))?;

    interaction.data =
        Some(twilight_model::application::interaction::InteractionData::ApplicationCommand(data));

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

#[async_trait]
impl Module for NativeModule {
    fn name(&self) -> &'static str {
        self.name
    }

    fn depends_on(&self) -> &'static [&'static str] {
        self.depends_on
    }

    fn commands(&self) -> Vec<ModuleCommand> {
        self.commands.clone()
    }

    async fn init(&self) -> Result<()> {
        let app_id = *crate::context::CTX
            .application_id
            .get()
            .expect("application_id not initialised");

        let ctx = crate::plugin::host::make_host_context(self.http, app_id, self.name);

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
