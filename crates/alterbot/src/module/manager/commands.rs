use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

use anyhow::Result;
use tracing::info;
use twilight_model::{
    application::command::Command,
    id::{Id, marker::GuildMarker},
};

use super::{DynamicState, ModuleManager};
use crate::{
    module::{CommandScope, ModuleCommand},
    plugin::NativeModule,
};

pub type GlobalCommandMap = HashMap<Arc<str>, ModuleCommand>;
pub type GuildCommandMap = HashMap<Id<GuildMarker>, GlobalCommandMap>;

pub fn collect_plugin_commands(
    plugins: &[Arc<NativeModule>],
) -> (GlobalCommandMap, GuildCommandMap) {
    let mut global_commands = HashMap::new();
    let mut guild_commands: GuildCommandMap = HashMap::new();

    for plugin in plugins {
        for cmd in plugin.commands() {
            match cmd.scope {
                CommandScope::Global => {
                    global_commands.insert(Arc::clone(&cmd.name), cmd);
                }
                CommandScope::Guild(guild_id) => {
                    guild_commands
                        .entry(guild_id)
                        .or_default()
                        .insert(Arc::clone(&cmd.name), cmd);
                }
            }
        }
    }

    (global_commands, guild_commands)
}

pub fn build_sorted_commands(commands: &GlobalCommandMap) -> Vec<Command> {
    let mut built: Vec<Command> = commands.values().map(|c| (c.builder)()).collect();
    built.sort_by(|a, b| a.name.cmp(&b.name));
    built
}

pub fn build_sorted_guild_commands(
    guilds: &GuildCommandMap,
) -> Vec<(Id<GuildMarker>, Vec<Command>)> {
    let mut entries: Vec<_> = guilds
        .iter()
        .map(|(&id, cmds)| (id, build_sorted_commands(cmds)))
        .collect();
    entries.sort_by_key(|(id, _)| *id);
    entries
}

impl ModuleManager {
    pub(super) async fn commit_dynamic_state(
        &self,
        plugins: Vec<Arc<NativeModule>>,
        sync_commands: bool,
    ) -> Result<()> {
        let (global_commands, guild_commands) = collect_plugin_commands(&plugins);

        let new_globals = build_sorted_commands(&global_commands);
        let new_guilds = build_sorted_guild_commands(&guild_commands);

        let (commands_changed, removed_guilds) = {
            let mut guard = self.dynamic.write().await;

            let old_globals = build_sorted_commands(&guard.global_commands);
            let old_guilds = build_sorted_guild_commands(&guard.guild_commands);

            let changed = old_globals != new_globals || old_guilds != new_guilds;
            let removed: Vec<Id<GuildMarker>> = guard
                .guild_commands
                .keys()
                .filter(|id| !guild_commands.contains_key(id))
                .copied()
                .collect();

            *guard = DynamicState {
                plugins,
                global_commands,
                guild_commands,
            };
            drop(guard);

            (changed, removed)
        };

        if sync_commands {
            if commands_changed {
                info!("application commands changed, syncing...");
                self.register_commands_with_cleared(&removed_guilds).await?;
            } else {
                info!("application commands unchanged, skipping sync");
            }
        }

        Ok(())
    }

    pub async fn register_commands(&self) -> Result<()> {
        self.register_commands_with_cleared(&[]).await
    }

    pub(super) async fn register_commands_with_cleared(
        &self,
        cleared_guilds: &[Id<GuildMarker>],
    ) -> Result<()> {
        let interaction = crate::CTX.interaction();

        let (globals, guild_batches) = {
            let dyn_guard = self.dynamic.read().await;

            let mut globals: Vec<_> = self
                .builtin_global_commands
                .values()
                .map(|c| (c.builder)())
                .collect();
            globals.extend(dyn_guard.global_commands.values().map(|c| (c.builder)()));

            let mut all_guild_ids: HashSet<Id<GuildMarker>> =
                self.builtin_guild_commands.keys().copied().collect();
            all_guild_ids.extend(dyn_guard.guild_commands.keys().copied());
            all_guild_ids.extend(cleared_guilds.iter().copied());

            let guild_batches: Vec<_> = all_guild_ids
                .into_iter()
                .map(|guild_id| {
                    let mut guild_cmds = Vec::new();
                    if let Some(cmds) = self.builtin_guild_commands.get(&guild_id) {
                        guild_cmds.extend(cmds.values().map(|c| (c.builder)()));
                    }
                    if let Some(cmds) = dyn_guard.guild_commands.get(&guild_id) {
                        guild_cmds.extend(cmds.values().map(|c| (c.builder)()));
                    }
                    (guild_id, guild_cmds)
                })
                .collect();

            drop(dyn_guard);
            (globals, guild_batches)
        };

        interaction.set_global_commands(&globals).await?;

        for (guild_id, guild_cmds) in guild_batches {
            interaction
                .set_guild_commands(guild_id, &guild_cmds)
                .await?;
        }

        Ok(())
    }
}
