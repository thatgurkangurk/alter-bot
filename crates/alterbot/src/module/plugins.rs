use anyhow::{Context, Result};
use twilight_interactions::command::{CommandModel, CreateCommand};
use twilight_model::{
    application::{command::Command, interaction::application_command::CommandData},
    channel::message::MessageFlags,
    gateway::payload::incoming::InteractionCreate,
    http::interaction::{InteractionResponse, InteractionResponseData, InteractionResponseType},
};
use twilight_util::builder::embed::EmbedBuilder;

use crate::{
    module::{CommandScope, Module, ModuleCommand},
    module_manager::MANAGER,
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
}

#[derive(CreateCommand, CommandModel)]
#[command(name = "list", desc = "list loaded dynamic plugins")]
pub struct ListCommand;

#[derive(CreateCommand, CommandModel)]
#[command(name = "reload", desc = "reload dynamic plugins")]
pub struct ReloadCommand;

pub fn command() -> Command {
    PluginsCommand::create_command().into()
}

pub async fn run(interaction: Box<InteractionCreate>, data: Box<CommandData>) -> Result<()> {
    let user_id = interaction
        .author_id()
        .context("missing interaction author")?;

    let is_admin = crate::context::config()
        .bot
        .owners
        .as_deref()
        .unwrap_or_default()
        .contains(&user_id.get());

    if !is_admin {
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
    }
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

#[async_trait::async_trait]
impl Module for PluginsModule {
    fn name(&self) -> &'static str {
        "plugins"
    }

    fn commands(&self) -> Vec<ModuleCommand> {
        vec![ModuleCommand::new(
            "plugins",
            CommandScope::Global,
            command,
            run,
        )]
    }
}

register_module!(PluginsModule);
