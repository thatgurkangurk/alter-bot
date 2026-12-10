use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    sync::Arc,
};

use anyhow::{Context, Result, anyhow, bail};
use tracing::{info, warn};

use super::{ModuleManager, topo};
use crate::plugin::{NativeModule, load_dynamic_plugins, load_single_dynamic_plugin};

impl ModuleManager {
    pub(super) fn plugins_dir() -> PathBuf {
        PathBuf::from(crate::consts::DATA_DIR).join("plugins")
    }

    fn staging_dir() -> PathBuf {
        Self::plugins_dir().join(".staging")
    }

    fn builtin_names(&self) -> HashSet<&'static str> {
        self.builtins.iter().map(|m| m.name()).collect()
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

    /// loads or hot-reloads a single dynamic plugin by file path, filename, or stem.
    pub async fn load_plugin(&self, target: &str) -> Result<String> {
        #[allow(clippy::expect_used)]
        let http = crate::CTX.http.get().expect("CTX.http not initialized");
        let builtin_names = self.builtin_names();
        let path = resolve_plugin_path(target)?;

        let raw_plugin =
            load_single_dynamic_plugin(&path, &Self::staging_dir(), http, &builtin_names)?;
        let plugin_name = raw_plugin.plugin_name().to_owned();

        let existing_plugins = self.dynamic.read().await.plugins.clone();
        let loaded_names: HashSet<&str> = existing_plugins
            .iter()
            .map(|p| p.plugin_name())
            .filter(|&n| n != plugin_name)
            .collect();

        for dep in raw_plugin.depends_on() {
            if !builtin_names.contains(dep.as_ref()) && !loaded_names.contains(dep.as_ref()) {
                bail!("plugin '{plugin_name}' requires missing dependency '{dep}'");
            }
        }

        if let Some(previous) = existing_plugins
            .iter()
            .find(|p| p.plugin_name() == plugin_name)
        {
            Self::run_plugin_unload(previous).await;
        }

        info!(module = %plugin_name, "initialising plugin");
        raw_plugin
            .init()
            .await
            .with_context(|| format!("failed to initialise plugin '{plugin_name}'"))?;

        let new_plugin = Arc::new(raw_plugin);

        // replace existing version if already loaded, otherwise append, then sort topologically
        let mut next_plugins: Vec<Arc<NativeModule>> = existing_plugins
            .into_iter()
            .filter(|p| p.plugin_name() != plugin_name)
            .collect();
        next_plugins.push(new_plugin);

        let sorted = topo::sort_dynamic_plugins(
            next_plugins,
            &builtin_names,
            |p| p.plugin_name(),
            |p| p.depends_on(),
        )?;

        self.commit_dynamic_state(sorted, true).await?;
        info!(plugin = %plugin_name, path = %path.display(), "Loaded dynamic plugin");

        Ok(plugin_name)
    }

    /// unloads a single dynamic plugin by its plugin name and updates discord commands.
    pub async fn unload_plugin(&self, name: &str) -> Result<()> {
        let existing_plugins = self.dynamic.read().await.plugins.clone();

        let Some(target_plugin) = existing_plugins
            .iter()
            .find(|p| p.plugin_name() == name)
            .cloned()
        else {
            bail!("plugin '{name}' is not loaded");
        };

        if let Some(dependent) = existing_plugins.iter().find(|p| {
            p.plugin_name() != name && p.depends_on().iter().any(|dep| dep.as_ref() == name)
        }) {
            bail!(
                "cannot unload plugin '{name}': required by '{}'",
                dependent.plugin_name()
            );
        }

        let remaining: Vec<Arc<NativeModule>> = existing_plugins
            .into_iter()
            .filter(|p| p.plugin_name() != name)
            .collect();

        self.commit_dynamic_state(remaining, true).await?;
        Self::run_plugin_unload(&target_plugin).await;
        info!(plugin = %name, "Unloaded dynamic plugin");

        Ok(())
    }

    pub(super) async fn reload_plugins_inner(
        &self,
        run_init: bool,
        sync_commands: bool,
    ) -> Result<()> {
        #[allow(clippy::expect_used)]
        let http = crate::CTX.http.get().expect("CTX.http not initialized");
        let builtin_names = self.builtin_names();

        let previous_plugins = self.dynamic.read().await.plugins.clone();
        for plugin in previous_plugins.iter().rev() {
            Self::run_plugin_unload(plugin).await;
        }

        let raw_plugins = load_dynamic_plugins(Self::plugins_dir(), http, &builtin_names)?;
        if !raw_plugins.is_empty() {
            warn!("plugin support is experimental and breaking changes may happen");
        }

        let sorted = topo::sort_native_modules(raw_plugins, &builtin_names)?;

        let mut loaded = Vec::with_capacity(sorted.len());
        for plugin in sorted {
            if run_init {
                info!(module = %plugin.plugin_name(), "initialising plugin");
                plugin.init().await.with_context(|| {
                    format!("failed to initialise plugin '{}'", plugin.plugin_name())
                })?;
            }
            loaded.push(Arc::new(plugin));
        }

        let count = loaded.len();
        self.commit_dynamic_state(loaded, sync_commands).await?;
        info!(count, "total plugins loaded");

        Ok(())
    }

    async fn run_plugin_unload(plugin: &NativeModule) {
        info!(module = %plugin.plugin_name(), "unloading plugin");
        if let Err(err) = plugin.unload().await {
            warn!(
                plugin = %plugin.plugin_name(),
                error = %err,
                "plugin unload hook failed"
            );
        }
        //? tear down the plugin's ipc mailbox, bus subscriptions, and rpc routes after its unload hook finishes
        crate::plugin::host::ipc::unregister_plugin(plugin.plugin_name());
    }
}

fn resolve_plugin_path(target: &str) -> Result<PathBuf> {
    let direct = Path::new(target);
    if direct.is_file() {
        return Ok(direct.to_path_buf());
    }

    let plugins_dir = ModuleManager::plugins_dir();
    let in_dir = plugins_dir.join(target);
    if in_dir.is_file() {
        return Ok(in_dir);
    }

    let with_ext = plugins_dir.join(format!("{target}.{}", std::env::consts::DLL_EXTENSION));
    if with_ext.is_file() {
        return Ok(with_ext);
    }

    Err(anyhow!(
        "plugin file not found for '{target}' in {}",
        plugins_dir.display()
    ))
}
