mod commands;
mod plugins;
mod topo;

use std::{
    collections::HashMap,
    sync::{Arc, LazyLock},
};

use anyhow::{Context, Result};
use tokio::sync::RwLock;
use tracing::{info, warn};
use twilight_model::{
    application::interaction::{InteractionData, InteractionType},
    gateway::{event::Event, payload::incoming::InteractionCreate},
};

use crate::{
    module::{CommandScope, Module, ModuleEntry},
    plugin::{NativeModule, to_bot_event},
};
use alterbot_ext::plugin::types::{BotEvent, BotEventPayload};
use commands::{GlobalCommandMap, GuildCommandMap};

pub static MANAGER: LazyLock<ModuleManager> = LazyLock::new(ModuleManager::new);

pub(super) struct DynamicState {
    pub plugins: Vec<Arc<NativeModule>>,
    pub global_commands: GlobalCommandMap,
    pub guild_commands: GuildCommandMap,
}

pub struct ModuleManager {
    pub(super) builtins: Vec<&'static (dyn Module + 'static)>,
    pub(super) builtin_global_commands: GlobalCommandMap,
    pub(super) builtin_guild_commands: GuildCommandMap,
    pub(super) dynamic: RwLock<DynamicState>,
}

impl ModuleManager {
    pub fn new() -> Self {
        let builtins: Vec<&'static dyn Module> = inventory::iter::<ModuleEntry>()
            .map(|entry| entry.module)
            .collect();

        let mut builtin_global_commands = HashMap::new();
        let mut builtin_guild_commands: GuildCommandMap = HashMap::new();

        for &module in &builtins {
            info!(module = %module.name(), "registered");

            for cmd in module.commands() {
                match cmd.scope {
                    CommandScope::Global => {
                        builtin_global_commands.insert(Arc::clone(&cmd.name), cmd);
                    }
                    CommandScope::Guild(guild_id) => {
                        builtin_guild_commands
                            .entry(guild_id)
                            .or_default()
                            .insert(Arc::clone(&cmd.name), cmd);
                    }
                }
            }
        }

        info!(count = builtins.len(), "total built-in modules loaded");

        Self {
            builtins,
            builtin_global_commands,
            builtin_guild_commands,
            dynamic: RwLock::new(DynamicState {
                plugins: Vec::new(),
                global_commands: HashMap::new(),
                guild_commands: HashMap::new(),
            }),
        }
    }

    pub async fn init(&self) -> Result<()> {
        let sorted_builtins = topo::sort_builtins(&self.builtins)?;

        for module in sorted_builtins {
            info!(module = %module.name(), "initialising module");
            module
                .init()
                .await
                .with_context(|| format!("failed to initialise module '{}'", module.name()))?;
        }

        let plugins = self.dynamic.read().await.plugins.clone();
        for plugin in plugins {
            info!(module = %plugin.plugin_name(), "initialising plugin");
            plugin.init().await.with_context(|| {
                format!("failed to initialise plugin '{}'", plugin.plugin_name())
            })?;
        }

        Ok(())
    }

    pub async fn dispatch_stdin(&self, line: String) {
        match BotEvent::new(&BotEventPayload::Stdin(line)) {
            Ok(bot_event) => self.dispatch_bot_event(bot_event).await,
            Err(err) => warn!(error = %err, "failed to encode stdin event for plugins"),
        }
    }

    async fn dispatch_bot_event(&self, bot_event: BotEvent) {
        let plugins = self.dynamic.read().await.plugins.clone();
        if plugins.is_empty() {
            return;
        }

        for plugin in plugins {
            if let Err(err) = plugin.handle_bot_event(bot_event.clone()).await {
                warn!(
                    plugin = %plugin.plugin_name(),
                    error = %err,
                    "plugin event handler failed"
                );
            }
        }
    }

    pub async fn handle_interaction(&self, mut interaction: Box<InteractionCreate>) -> Result<()> {
        let Some(InteractionData::ApplicationCommand(command_data)) = interaction.data.take()
        else {
            return Ok(());
        };

        let name = command_data.name.as_str();

        let builtin_handler = interaction
            .guild_id
            .and_then(|g_id| self.builtin_guild_commands.get(&g_id))
            .and_then(|g_map| g_map.get(name))
            .or_else(|| self.builtin_global_commands.get(name))
            .cloned();

        let handler = if let Some(cmd) = builtin_handler {
            Some(cmd)
        } else {
            let dyn_guard = self.dynamic.read().await;
            let cmd = interaction
                .guild_id
                .and_then(|g_id| dyn_guard.guild_commands.get(&g_id))
                .and_then(|g_map| g_map.get(name))
                .or_else(|| dyn_guard.global_commands.get(name))
                .cloned();
            drop(dyn_guard);
            cmd
        };

        if let Some(cmd) = handler {
            match interaction.kind {
                InteractionType::ApplicationCommand => (cmd.run)(interaction, command_data).await?,
                InteractionType::ApplicationCommandAutocomplete => {
                    if let Some(auto_fn) = &cmd.autocomplete {
                        auto_fn(interaction, command_data).await?;
                    }
                }
                _ => {}
            }
        }

        Ok(())
    }

    pub async fn handle_event(&self, event: &Event) {
        for module in &self.builtins {
            if let Err(err) = module.handle_event(event).await {
                warn!(module = %module.name(), error = %err, "module event handler failed");
            }
        }

        if let Some(bot_event) = to_bot_event(event) {
            self.dispatch_bot_event(bot_event).await;
        }
    }
}
