use crate::{
    discord::http_client,
    twilight_model::{
        channel::message::MessageFlags,
        gateway::payload::incoming::InteractionCreate,
        http::{
            attachment::Attachment,
            interaction::{InteractionResponse, InteractionResponseData, InteractionResponseType},
        },
    },
};

pub async fn create_response(
    interaction: &InteractionCreate,
    response: &InteractionResponse,
) -> Result<(), String> {
    http_client()?
        .interaction(interaction.application_id)
        .create_response(interaction.id, &interaction.token, response)
        .await
        .map_err(|e| format!("discord interaction response error: {e}"))?;

    Ok(())
}

pub async fn send_ephemeral_followup(
    interaction: &InteractionCreate,
    content: &str,
) -> Result<(), String> {
    http_client()?
        .interaction(interaction.application_id)
        .create_followup(&interaction.token)
        .content(content)
        .flags(MessageFlags::EPHEMERAL)
        .await
        .map_err(|e| format!("discord webhook followup error: {e}"))?;

    Ok(())
}

pub async fn send_ephemeral_response(
    interaction: &InteractionCreate,
    content: &str,
) -> Result<(), String> {
    let response = InteractionResponse {
        kind: InteractionResponseType::ChannelMessageWithSource,
        data: Some(InteractionResponseData {
            content: Some(content.to_owned()),
            flags: Some(MessageFlags::EPHEMERAL),
            ..Default::default()
        }),
    };

    create_response(interaction, &response).await
}

pub async fn edit_original_text(
    interaction: &InteractionCreate,
    content: &str,
) -> Result<(), String> {
    http_client()?
        .interaction(interaction.application_id)
        .update_response(&interaction.token)
        .content(Some(content))
        .await
        .map_err(|e| format!("discord api error: {e}"))?;

    Ok(())
}

pub async fn edit_original_image(
    interaction: &InteractionCreate,
    filename: impl Into<String>,
    bytes: Vec<u8>,
) -> Result<(), String> {
    let attachment = Attachment::from_bytes(filename.into(), bytes, 1);

    http_client()?
        .interaction(interaction.application_id)
        .update_response(&interaction.token)
        .attachments(&[attachment])
        .await
        .map_err(|e| format!("discord api error: {e}"))?;

    Ok(())
}

pub async fn defer_ephemeral(interaction: &InteractionCreate) -> Result<(), String> {
    let defer_response = InteractionResponse {
        kind: InteractionResponseType::DeferredChannelMessageWithSource,
        data: Some(InteractionResponseData {
            flags: Some(MessageFlags::EPHEMERAL),
            ..Default::default()
        }),
    };

    create_response(interaction, &defer_response).await
}
