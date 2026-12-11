use std::{path::PathBuf, sync::Arc};

use alterbot_ext::{
    abi::{FfiBytes, FfiJson, PluginModule},
    plugin::types::BotEvent,
};
use anyhow::{Context, Result, anyhow};
use libloading::Library;
use serde::Deserialize;
use stabby::string::String as StabbyString;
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

#[derive(Deserialize)]
struct WireCommandDef {
    name: String,
    scope: WireCommandScope,
    command: Vec<u8>,
    has_autocomplete: bool,
}

#[derive(Deserialize)]
enum WireCommandScope {
    Global,
    Guild(u64),
}

pub(super) struct LoadedLibrary {
    pub lib: Option<Library>,
    pub temp_path: PathBuf,
}

impl Drop for LoadedLibrary {
    fn drop(&mut self) {
        // Drop Library (dlclose) BEFORE removing the staged .so file
        self.lib.take();
        let _ = std::fs::remove_file(&self.temp_path);
    }
}

pub struct NativeModule {
    name: Arc<str>,
    file_name: String,
    depends_on: Vec<Arc<str>>,
    http: &'static HttpClient,
    module: PluginModule,
    commands: Vec<ModuleCommand>,
    _lib: Arc<LoadedLibrary>,
}

fn unpack_unit(res: alterbot_abi::FfiUnitResult) -> std::result::Result<(), String> {
    let std_res: std::result::Result<(), StabbyString> = res.into();
    std_res.map_err(String::from)
}

fn unpack_bytes(res: alterbot_abi::FfiBytesResult) -> std::result::Result<FfiBytes, String> {
    let std_res: std::result::Result<FfiBytes, StabbyString> = res.into();
    std_res.map_err(String::from)
}

impl NativeModule {
    pub async fn handle_http(&self, payload: FfiBytes) -> Result<FfiBytes> {
        let res = (self.module.handle_http)(payload).await;
        unpack_bytes(res).map_err(|err| anyhow!("{err}"))
    }

    pub(super) fn from_raw(
        module: PluginModule,
        file_name: String,
        lib: LoadedLibrary,
        http: &'static HttpClient,
    ) -> Result<Self> {
        let lib = Arc::new(lib);
        let name: Arc<str> = Arc::from(String::from((module.name)()));

        let depends_on: Vec<Arc<str>> = (module.depends_on)()
            .into_iter()
            .map(|d| Arc::from(String::from(d)))
            .collect();

        let raw_commands = (module.commands)();
        let mut commands = Vec::with_capacity(raw_commands.len());

        for cmd_bytes in raw_commands {
            // FfiCommandDef holds stabby types, so decode via a serde wire struct
            let def: WireCommandDef = FfiJson::<WireCommandDef>::from(cmd_bytes)
                .decode()
                .with_context(|| format!("Failed to decode command definition from '{name}'"))?;

            let cmd_name: Arc<str> = Arc::from(def.name);
            let scope = match def.scope {
                WireCommandScope::Global => CommandScope::Global,
                WireCommandScope::Guild(id) => CommandScope::Guild(Id::new(id)),
            };

            let cmd_model: Command = serde_json::from_slice(&def.command)
                .with_context(|| format!("Failed to decode command '{cmd_name}' from '{name}'"))?;

            let run: CommandFn = {
                let plugin_name = Arc::clone(&name);
                let cmd_name = Arc::clone(&cmd_name);
                let lib = Arc::clone(&lib);
                Arc::new(move |interaction, data| {
                    // keep plugin .so mapped while async command future is alive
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

        let res = (self.module.init)(ctx).await;
        unpack_unit(res).map_err(|err| anyhow!("Native plugin '{}' init failed: {err}", self.name))
    }

    pub async fn unload(&self) -> Result<()> {
        let res = (self.module.unload)().await;
        unpack_unit(res)
            .map_err(|err| anyhow!("Native plugin '{}' unload failed: {err}", self.name))
    }

    pub async fn handle_bot_event(&self, bot_event: BotEvent) -> Result<()> {
        let res = (self.module.handle_event)(bot_event.0).await;
        unpack_unit(res)
            .map_err(|err| anyhow!("Native plugin '{}' handle_event failed: {err}", self.name))
    }
}

async fn dispatch_command(
    module: PluginModule,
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

    let cmd_name_ffi = StabbyString::from(cmd_name);
    let res = if is_autocomplete {
        (module.autocomplete)(cmd_name_ffi, interaction_bytes, data_bytes).await
    } else {
        (module.run_command)(cmd_name_ffi, interaction_bytes, data_bytes).await
    };

    unpack_unit(res)
        .map_err(|err| anyhow!("Native plugin '{plugin_name}' command '{cmd_name}' failed: {err}"))
}
