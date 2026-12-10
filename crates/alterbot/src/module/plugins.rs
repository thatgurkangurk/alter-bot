#![allow(clippy::needless_continue)]

use std::path::PathBuf;

use anyhow::{Context, Result};
use twilight_interactions::command::{AutocompleteValue, CommandModel, CreateCommand};
use twilight_model::{
    application::{
        command::{Command, CommandOptionChoice, CommandOptionChoiceValue},
        interaction::application_command::CommandData,
    },
    channel::message::MessageFlags,
    gateway::payload::incoming::InteractionCreate,
    http::interaction::{InteractionResponse, InteractionResponseData, InteractionResponseType},
};
use twilight_util::builder::embed::EmbedBuilder;

use crate::{
    module::{CommandScope, Module, ModuleCommand, manager::MANAGER},
    register_module,
    util::rgb_to_packed_u32,
};

pub struct PluginsModule;

#[derive(CreateCommand, CommandModel)]
#[command(name = "plugins", desc = "manage dynamic plugins")]
pub enum PluginsCommand {
    #[command(name = "list")]
    List(ListCommand),
    #[command(name = "reload")]
    Reload(ReloadCommand),
    #[command(name = "load")]
    Load(LoadCommand),
    #[command(name = "unload")]
    Unload(UnloadCommand),
}

#[derive(CreateCommand, CommandModel)]
#[command(name = "list", desc = "list loaded dynamic plugins")]
pub struct ListCommand;

#[derive(CreateCommand, CommandModel)]
#[command(name = "reload", desc = "reload dynamic plugins")]
pub struct ReloadCommand;

#[derive(CreateCommand, CommandModel)]
#[command(name = "load", desc = "load or hot-reload a dynamic plugin")]
pub struct LoadCommand {
    #[command(desc = "plugin filename, stem, or path", autocomplete = true)]
    pub plugin: String,
}

#[derive(CreateCommand, CommandModel)]
#[command(name = "unload", desc = "unload a dynamic plugin")]
pub struct UnloadCommand {
    #[command(desc = "loaded plugin name", autocomplete = true)]
    pub plugin: String,
}

#[derive(CommandModel)]
#[command(autocomplete = true)]
pub enum PluginsAutocomplete {
    #[command(name = "load")]
    Load(LoadAutocomplete),
    #[command(name = "unload")]
    Unload(UnloadAutocomplete),
}

#[derive(CommandModel)]
#[command(autocomplete = true)]
pub struct LoadAutocomplete {
    pub plugin: AutocompleteValue<String>,
}

#[derive(CommandModel)]
#[command(autocomplete = true)]
pub struct UnloadAutocomplete {
    pub plugin: AutocompleteValue<String>,
}

pub fn command() -> Command {
    PluginsCommand::create_command().into()
}

fn is_bot_owner(interaction: &InteractionCreate) -> bool {
    let Some(user_id) = interaction.author_id() else {
        return false;
    };

    crate::context::config()
        .bot
        .owners
        .as_deref()
        .unwrap_or_default()
        .contains(&user_id.get())
}

pub async fn run(interaction: Box<InteractionCreate>, data: Box<CommandData>) -> Result<()> {
    let _ = interaction
        .author_id()
        .context("missing interaction author")?;

    if !is_bot_owner(&interaction) {
        let response = InteractionResponse {
            kind: InteractionResponseType::ChannelMessageWithSource,
            data: Some(InteractionResponseData {
                content: Some("this command is restricted to bot admins.".to_owned()),
                flags: Some(MessageFlags::EPHEMERAL),
                ..Default::default()
            }),
        };

        crate::CTX
            .interaction()
            .create_response(interaction.id, &interaction.token, &response)
            .await?;

        return Ok(());
    }

    match PluginsCommand::from_interaction((*data).into())? {
        PluginsCommand::List(_) => handle_list(interaction).await,
        PluginsCommand::Reload(_) => handle_reload(interaction).await,
        PluginsCommand::Load(cmd) => handle_load(interaction, &cmd.plugin).await,
        PluginsCommand::Unload(cmd) => handle_unload(interaction, &cmd.plugin).await,
    }
}

pub async fn autocomplete(
    interaction: Box<InteractionCreate>,
    data: Box<CommandData>,
) -> Result<()> {
    if !is_bot_owner(&interaction) {
        let response = InteractionResponse {
            kind: InteractionResponseType::ApplicationCommandAutocompleteResult,
            data: Some(InteractionResponseData {
                choices: Some(Vec::new()),
                ..Default::default()
            }),
        };

        crate::CTX
            .interaction()
            .create_response(interaction.id, &interaction.token, &response)
            .await?;

        return Ok(());
    }

    let choices = match PluginsAutocomplete::from_interaction((*data).into()) {
        Ok(PluginsAutocomplete::Load(LoadAutocomplete {
            plugin: AutocompleteValue::Focused(query),
        })) => available_plugin_choices(&query),
        Ok(PluginsAutocomplete::Unload(UnloadAutocomplete {
            plugin: AutocompleteValue::Focused(query),
        })) => loaded_plugin_choices(&query).await,
        _ => Vec::new(),
    };

    let response = InteractionResponse {
        kind: InteractionResponseType::ApplicationCommandAutocompleteResult,
        data: Some(InteractionResponseData {
            choices: Some(choices),
            ..Default::default()
        }),
    };

    crate::CTX
        .interaction()
        .create_response(interaction.id, &interaction.token, &response)
        .await?;

    Ok(())
}

async fn loaded_plugin_choices(query: &str) -> Vec<CommandOptionChoice> {
    let query = query.to_ascii_lowercase();

    MANAGER
        .loaded_plugins()
        .await
        .into_iter()
        .filter(|(name, file)| {
            name.to_ascii_lowercase().contains(&query) || file.to_ascii_lowercase().contains(&query)
        })
        .take(25)
        .map(|(name, file)| CommandOptionChoice {
            name: format!("{name} ({file})"),
            name_localizations: None,
            value: CommandOptionChoiceValue::String(name),
        })
        .collect()
}

fn available_plugin_choices(query: &str) -> Vec<CommandOptionChoice> {
    let query = query.to_ascii_lowercase();
    let dir = PathBuf::from(crate::consts::DATA_DIR).join("plugins");

    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };

    let mut files: Vec<String> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            p.is_file()
                && p.extension()
                    .is_some_and(|ext| ext == std::env::consts::DLL_EXTENSION)
        })
        .filter_map(|p| p.file_name().and_then(|s| s.to_str()).map(str::to_owned))
        .filter(|file| file.to_ascii_lowercase().contains(&query))
        .collect();

    files.sort();

    files
        .into_iter()
        .take(25)
        .map(|file| CommandOptionChoice {
            name: file.clone(),
            name_localizations: None,
            value: CommandOptionChoiceValue::String(file),
        })
        .collect()
}

async fn handle_list(interaction: Box<InteractionCreate>) -> Result<()> {
    let plugins = MANAGER.loaded_plugins().await;

    let description = if plugins.is_empty() {
        "no plugins loaded.".to_owned()
    } else {
        plugins
            .into_iter()
            .map(|(name, file)| format!("• **{name}** (`{file}`)"))
            .collect::<Vec<_>>()
            .join("\n")
    };

    let embed = EmbedBuilder::new()
        .title("loaded plugins")
        .description(description)
        .color(rgb_to_packed_u32(236, 253, 245))
        .build();

    let response = InteractionResponse {
        kind: InteractionResponseType::ChannelMessageWithSource,
        data: Some(InteractionResponseData {
            embeds: Some(vec![embed]),
            flags: Some(MessageFlags::EPHEMERAL),
            ..Default::default()
        }),
    };

    crate::CTX
        .interaction()
        .create_response(interaction.id, &interaction.token, &response)
        .await?;

    Ok(())
}

async fn handle_reload(interaction: Box<InteractionCreate>) -> Result<()> {
    let defer = InteractionResponse {
        kind: InteractionResponseType::DeferredChannelMessageWithSource,
        data: Some(InteractionResponseData {
            flags: Some(MessageFlags::EPHEMERAL),
            ..Default::default()
        }),
    };

    crate::CTX
        .interaction()
        .create_response(interaction.id, &interaction.token, &defer)
        .await?;

    let embed = match MANAGER.reload().await {
        Ok(files) => {
            let description = if files.is_empty() {
                "reloaded — no plugins loaded.".to_owned()
            } else {
                let list = files
                    .into_iter()
                    .map(|file| format!("• `{file}`"))
                    .collect::<Vec<_>>()
                    .join("\n");
                format!("reloaded plugins:\n{list}")
            };

            EmbedBuilder::new()
                .title("plugins reloaded")
                .description(description)
                .color(rgb_to_packed_u32(236, 253, 245))
                .build()
        }
        Err(err) => EmbedBuilder::new()
            .title("reload failed")
            .description(format!("```{err:#}```"))
            .color(rgb_to_packed_u32(254, 226, 226))
            .build(),
    };

    crate::CTX
        .interaction()
        .update_response(&interaction.token)
        .embeds(Some(&[embed]))
        .await?;

    Ok(())
}

async fn handle_load(interaction: Box<InteractionCreate>, target: &str) -> Result<()> {
    let defer = InteractionResponse {
        kind: InteractionResponseType::DeferredChannelMessageWithSource,
        data: Some(InteractionResponseData {
            flags: Some(MessageFlags::EPHEMERAL),
            ..Default::default()
        }),
    };

    crate::CTX
        .interaction()
        .create_response(interaction.id, &interaction.token, &defer)
        .await?;

    let embed = match MANAGER.load_plugin(target).await {
        Ok(name) => EmbedBuilder::new()
            .title("plugin loaded")
            .description(format!("loaded **{name}** (`{target}`)."))
            .color(rgb_to_packed_u32(236, 253, 245))
            .build(),
        Err(err) => EmbedBuilder::new()
            .title("load failed")
            .description(format!("```{err:#}```"))
            .color(rgb_to_packed_u32(254, 226, 226))
            .build(),
    };

    crate::CTX
        .interaction()
        .update_response(&interaction.token)
        .embeds(Some(&[embed]))
        .await?;

    Ok(())
}

async fn handle_unload(interaction: Box<InteractionCreate>, name: &str) -> Result<()> {
    let defer = InteractionResponse {
        kind: InteractionResponseType::DeferredChannelMessageWithSource,
        data: Some(InteractionResponseData {
            flags: Some(MessageFlags::EPHEMERAL),
            ..Default::default()
        }),
    };

    crate::CTX
        .interaction()
        .create_response(interaction.id, &interaction.token, &defer)
        .await?;

    let embed = match MANAGER.unload_plugin(name).await {
        Ok(()) => EmbedBuilder::new()
            .title("plugin unloaded")
            .description(format!("unloaded **{name}**."))
            .color(rgb_to_packed_u32(236, 253, 245))
            .build(),
        Err(err) => EmbedBuilder::new()
            .title("unload failed")
            .description(format!("```{err:#}```"))
            .color(rgb_to_packed_u32(254, 226, 226))
            .build(),
    };

    crate::CTX
        .interaction()
        .update_response(&interaction.token)
        .embeds(Some(&[embed]))
        .await?;

    Ok(())
}

#[async_trait::async_trait]
impl Module for PluginsModule {
    fn name(&self) -> &'static str {
        "plugins"
    }

    fn commands(&self) -> Vec<ModuleCommand> {
        vec![
            ModuleCommand::new("plugins", CommandScope::Global, command, run)
                .with_autocomplete(autocomplete),
        ]
    }
}

register_module!(PluginsModule);
