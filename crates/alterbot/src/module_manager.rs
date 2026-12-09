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
        #[allow(clippy::expect_used)]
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
                plugins: loaded,
                global_commands,
                guild_commands,
            };
            drop(guard);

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

fn topological_sort<T, Dep, FName, FDeps>(
    items: impl IntoIterator<Item = T>,
    kind: &str,
    external_deps: Option<&HashSet<&str>>,
    name_fn: FName,
    deps_fn: FDeps,
) -> Result<Vec<T>>
where
    Dep: AsRef<str> + 'static,
    FName: Fn(&T) -> &str,
    FDeps: for<'a> Fn(&'a T) -> &'a [Dep],
{
    struct SortState<'a, T, FDeps> {
        kind: &'a str,
        map: &'a HashMap<String, T>,
        external_deps: Option<&'a HashSet<&'a str>>,
        deps_fn: FDeps,
        visited: HashSet<&'a str>,
        visiting: HashSet<&'a str>,
        order: Vec<String>,
    }

    impl<'a, T, Dep, FDeps> SortState<'a, T, FDeps>
    where
        Dep: AsRef<str> + 'static,
        FDeps: for<'b> Fn(&'b T) -> &'b [Dep],
    {
        fn visit(&mut self, name: &'a str) -> Result<()> {
            if self.external_deps.is_some_and(|ext| ext.contains(name))
                || self.visited.contains(name)
            {
                return Ok(());
            }

            if self.visiting.contains(name) {
                return Err(anyhow!(
                    "circular {} dependency detected involving: '{name}'",
                    self.kind
                ));
            }

            let (key, item) = self
                .map
                .get_key_value(name)
                .ok_or_else(|| anyhow!("missing {} dependency: '{name}'", self.kind))?;

            self.visiting.insert(key.as_str());

            for dep in (self.deps_fn)(item) {
                self.visit(dep.as_ref())?;
            }

            self.visiting.remove(key.as_str());
            self.visited.insert(key.as_str());
            self.order.push(key.clone());

            Ok(())
        }
    }

    let iter = items.into_iter();
    let (lower, _) = iter.size_hint();
    let mut map = HashMap::with_capacity(lower);

    for item in iter {
        let name = name_fn(&item).to_owned();
        if map.insert(name.clone(), item).is_some() {
            return Err(anyhow!("duplicate {kind} name found: '{name}'"));
        }
    }

    let len = map.len();
    let mut state = SortState {
        kind,
        map: &map,
        external_deps,
        deps_fn,
        visited: HashSet::with_capacity(len),
        visiting: HashSet::new(),
        order: Vec::with_capacity(len),
    };

    for name in map.keys() {
        state.visit(name)?;
    }

    Ok(state
        .order
        .into_iter()
        .filter_map(|name| map.remove(&name))
        .collect())
}

fn sort_builtins_topologically(
    modules: &[&'static dyn Module],
) -> Result<Vec<&'static dyn Module>> {
    topological_sort(
        modules.iter().copied(),
        "module",
        None,
        |m| m.name(),
        |m| m.depends_on(),
    )
}

fn sort_dynamic_plugins(
    plugins: Vec<NativeModule>,
    builtin_names: &HashSet<&'static str>,
) -> Result<Vec<NativeModule>> {
    topological_sort(
        plugins,
        "plugin",
        Some(builtin_names),
        NativeModule::plugin_name,
        NativeModule::depends_on,
    )
}
