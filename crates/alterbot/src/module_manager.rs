use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::{Arc, LazyLock},
};

use anyhow::{Context, Result, anyhow};
use tokio::sync::RwLock;
use tracing::{info, warn};
use twilight_model::{
    application::{
        command::Command,
        interaction::{InteractionData, InteractionType},
    },
    gateway::{event::Event, payload::incoming::InteractionCreate},
    id::{Id, marker::GuildMarker},
};

use crate::{
    module::{CommandScope, Module, ModuleCommand, ModuleEntry},
    plugin::{NativeModule, load_dynamic_plugins, to_bot_event},
};
use alterbot_ext::plugin::types::{BotEvent, BotEventPayload};

pub static MANAGER: LazyLock<ModuleManager> = LazyLock::new(ModuleManager::new);

struct DynamicState {
    plugins: Vec<Arc<NativeModule>>,
    global_commands: HashMap<Arc<str>, ModuleCommand>,
    guild_commands: HashMap<Id<GuildMarker>, HashMap<Arc<str>, ModuleCommand>>,
}

pub struct ModuleManager {
    builtins: Vec<&'static (dyn Module + 'static)>,
    builtin_global_commands: HashMap<Arc<str>, ModuleCommand>,
    builtin_guild_commands: HashMap<Id<GuildMarker>, HashMap<Arc<str>, ModuleCommand>>,
    dynamic: RwLock<DynamicState>,
}

impl ModuleManager {
    pub fn new() -> Self {
        let builtins: Vec<&'static dyn Module> = inventory::iter::<ModuleEntry>()
            .map(|entry| entry.module)
            .collect();

        let mut builtin_global_commands = HashMap::new();
        let mut builtin_guild_commands: HashMap<Id<GuildMarker>, HashMap<Arc<str>, ModuleCommand>> =
            HashMap::new();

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

    fn plugins_dir() -> PathBuf {
        PathBuf::from(crate::consts::DATA_DIR).join("plugins")
    }

    pub async fn load_plugins(&self) -> Result<()> {
        self.reload_plugins_inner(false, false).await
    }

    pub async fn plugin(&self, name: &str) -> Option<Arc<NativeModule>> {
        self.dynamic
            .read()
            .await
            .plugins
            .iter()
            .find(|p| p.plugin_name() == name)
            .cloned()
    }

    pub async fn dispatch_stdin(&self, line: String) {
        match BotEvent::new(&BotEventPayload::Stdin(line)) {
            Ok(bot_event) => self.dispatch_bot_event(bot_event).await,
            Err(err) => warn!(error = %err, "failed to encode stdin event for plugins"),
        }
    }

    async fn dispatch_bot_event(&self, bot_event: BotEvent) {
        let plugins: Vec<Arc<NativeModule>> = self.dynamic.read().await.plugins.clone();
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

    pub async fn init(&self) -> Result<()> {
        let sorted_builtins = sort_builtins_topologically(&self.builtins)?;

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

    pub async fn loaded_plugins(&self) -> Vec<(String, String)> {
        self.dynamic
            .read()
            .await
            .plugins
            .iter()
            .map(|p| (p.plugin_name().to_owned(), p.file_name().to_owned()))
            .collect()
    }

    pub async fn reload(&self) -> Result<Vec<String>> {
        self.reload_plugins_inner(true, true).await?;
        Ok(self
            .dynamic
            .read()
            .await
            .plugins
            .iter()
            .map(|p| p.file_name().to_owned())
            .collect())
    }

    async fn reload_plugins_inner(&self, run_init: bool, sync_commands: bool) -> Result<()> {
        let http = crate::CTX.http.get().expect("CTX.http not initialized");
        let builtin_names: HashSet<&'static str> = self.builtins.iter().map(|m| m.name()).collect();

        let raw_plugins = load_dynamic_plugins(Self::plugins_dir(), http, &builtin_names)?;
        if !raw_plugins.is_empty() {
            warn!("plugin support is experimental and breaking changes may happen");
        }

        let sorted = sort_dynamic_plugins(raw_plugins, &builtin_names)?;

        let mut loaded = Vec::with_capacity(sorted.len());
        let mut global_commands = HashMap::new();
        let mut guild_commands: HashMap<Id<GuildMarker>, HashMap<Arc<str>, ModuleCommand>> =
            HashMap::new();

        for plugin in sorted {
            if run_init {
                info!(module = %plugin.plugin_name(), "initialising plugin");
                plugin.init().await.with_context(|| {
                    format!("failed to initialise plugin '{}'", plugin.plugin_name())
                })?;
            }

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

            loaded.push(Arc::new(plugin));
        }

        let count = loaded.len();

        let (commands_changed, removed_guilds) = {
            let mut guard = self.dynamic.write().await;

            let old_globals = build_sorted_commands(&guard.global_commands);
            let new_globals = build_sorted_commands(&global_commands);

            let old_guilds = build_sorted_guild_commands(&guard.guild_commands);
            let new_guilds = build_sorted_guild_commands(&guild_commands);

            let changed = old_globals != new_globals || old_guilds != new_guilds;
            let removed: Vec<Id<GuildMarker>> = guard
                .guild_commands
                .keys()
                .filter(|id| !guild_commands.contains_key(id))
                .copied()
                .collect();

            *guard = DynamicState {
                plugins: loaded,
                global_commands,
                guild_commands,
            };

            (changed, removed)
        };

        info!(count, "total plugins loaded");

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

    async fn register_commands_with_cleared(
        &self,
        cleared_guilds: &[Id<GuildMarker>],
    ) -> Result<()> {
        let interaction = crate::CTX.interaction();
        let dyn_guard = self.dynamic.read().await;

        let mut globals: Vec<_> = self
            .builtin_global_commands
            .values()
            .map(|c| (c.builder)())
            .collect();
        globals.extend(dyn_guard.global_commands.values().map(|c| (c.builder)()));
        interaction.set_global_commands(&globals).await?;

        let mut all_guild_ids: HashSet<Id<GuildMarker>> =
            self.builtin_guild_commands.keys().copied().collect();
        all_guild_ids.extend(dyn_guard.guild_commands.keys().copied());
        all_guild_ids.extend(cleared_guilds.iter().copied());

        for guild_id in all_guild_ids {
            let mut guild_cmds = Vec::new();
            if let Some(cmds) = self.builtin_guild_commands.get(&guild_id) {
                guild_cmds.extend(cmds.values().map(|c| (c.builder)()));
            }
            if let Some(cmds) = dyn_guard.guild_commands.get(&guild_id) {
                guild_cmds.extend(cmds.values().map(|c| (c.builder)()));
            }
            interaction
                .set_guild_commands(guild_id, &guild_cmds)
                .await?;
        }

        Ok(())
    }

    pub async fn handle_interaction(&self, mut interaction: Box<InteractionCreate>) -> Result<()> {
        let command_data = match interaction.data.take() {
            Some(InteractionData::ApplicationCommand(data)) => data,
            _ => return Ok(()),
        };

        let name = command_data.name.as_str();

        let handler = interaction
            .guild_id
            .and_then(|g_id| self.builtin_guild_commands.get(&g_id))
            .and_then(|g_map| g_map.get(name))
            .or_else(|| self.builtin_global_commands.get(name))
            .cloned();

        let handler = match handler {
            Some(cmd) => Some(cmd),
            None => {
                let dyn_guard = self.dynamic.read().await;
                interaction
                    .guild_id
                    .and_then(|g_id| dyn_guard.guild_commands.get(&g_id))
                    .and_then(|g_map| g_map.get(name))
                    .or_else(|| dyn_guard.global_commands.get(name))
                    .cloned()
            }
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

fn build_sorted_commands(commands: &HashMap<Arc<str>, ModuleCommand>) -> Vec<Command> {
    let mut built: Vec<Command> = commands.values().map(|c| (c.builder)()).collect();
    built.sort_by(|a, b| a.name.cmp(&b.name));
    built
}

fn build_sorted_guild_commands(
    guilds: &HashMap<Id<GuildMarker>, HashMap<Arc<str>, ModuleCommand>>,
) -> Vec<(Id<GuildMarker>, Vec<Command>)> {
    let mut entries: Vec<_> = guilds
        .iter()
        .map(|(&id, cmds)| (id, build_sorted_commands(cmds)))
        .collect();
    entries.sort_by_key(|(id, _)| *id);
    entries
}

fn sort_builtins_topologically(
    modules: &[&'static dyn Module],
) -> Result<Vec<&'static dyn Module>> {
    let mut map: HashMap<&'static str, &'static dyn Module> = HashMap::new();
    for &module in modules {
        if map.insert(module.name(), module).is_some() {
            return Err(anyhow!("duplicate module name found: '{}'", module.name()));
        }
    }

    let mut sorted = Vec::with_capacity(modules.len());
    let mut visited = HashSet::new();
    let mut visiting = HashSet::new();

    fn visit<'a>(
        name: &'a str,
        map: &HashMap<&'static str, &'a dyn Module>,
        visited: &mut HashSet<&'a str>,
        visiting: &mut HashSet<&'a str>,
        sorted: &mut Vec<&'a dyn Module>,
    ) -> Result<()> {
        if visiting.contains(name) {
            return Err(anyhow!(
                "circular module dependency detected involving: '{name}'"
            ));
        }

        if !visited.contains(name) {
            visiting.insert(name);

            let module = map
                .get(name)
                .ok_or_else(|| anyhow!("missing module dependency: '{name}'"))?;

            for &dep in module.depends_on() {
                visit(dep, map, visited, visiting, sorted)?;
            }

            visiting.remove(name);
            visited.insert(name);
            sorted.push(*module);
        }

        Ok(())
    }

    for &name in map.keys() {
        if !visited.contains(name) {
            visit(name, &map, &mut visited, &mut visiting, &mut sorted)?;
        }
    }

    Ok(sorted)
}

fn sort_dynamic_plugins(
    plugins: Vec<NativeModule>,
    builtin_names: &HashSet<&'static str>,
) -> Result<Vec<NativeModule>> {
    let mut map: HashMap<String, NativeModule> = HashMap::with_capacity(plugins.len());
    for plugin in plugins {
        let name = plugin.plugin_name().to_owned();
        if map.insert(name.clone(), plugin).is_some() {
            return Err(anyhow!("duplicate plugin name found: '{name}'"));
        }
    }

    let mut order = Vec::with_capacity(map.len());
    let mut visited = HashSet::new();
    let mut visiting = HashSet::new();

    fn visit(
        name: &str,
        map: &HashMap<String, NativeModule>,
        builtin_names: &HashSet<&'static str>,
        visited: &mut HashSet<String>,
        visiting: &mut HashSet<String>,
        order: &mut Vec<String>,
    ) -> Result<()> {
        if builtin_names.contains(name) || visited.contains(name) {
            return Ok(());
        }

        if visiting.contains(name) {
            return Err(anyhow!(
                "circular plugin dependency detected involving: '{name}'"
            ));
        }

        let plugin = map
            .get(name)
            .ok_or_else(|| anyhow!("missing plugin dependency: '{name}'"))?;

        visiting.insert(name.to_owned());

        for dep in plugin.depends_on() {
            visit(dep, map, builtin_names, visited, visiting, order)?;
        }

        visiting.remove(name);
        visited.insert(name.to_owned());
        order.push(name.to_owned());

        Ok(())
    }

    let names: Vec<String> = map.keys().cloned().collect();
    for name in &names {
        visit(
            name,
            &map,
            builtin_names,
            &mut visited,
            &mut visiting,
            &mut order,
        )?;
    }

    Ok(order
        .into_iter()
        .filter_map(|name| map.remove(&name))
        .collect())
}
