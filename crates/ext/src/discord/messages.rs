use twilight_http::request::channel::reaction::RequestReactionType;

use crate::{
    discord::http_client,
    twilight_model::{
        channel::{
            Message,
            message::{Embed, component::Component},
        },
        id::{
            Id,
            marker::{ChannelMarker, MessageMarker},
        },
    },
};

fn parse_channel_id(channel_id: &str) -> Result<Id<ChannelMarker>, String> {
    channel_id
        .parse::<u64>()
        .map(Id::new)
        .map_err(|e| format!("invalid channel id `{channel_id}`: {e}"))
}

fn parse_message_id(message_id: &str) -> Result<Id<MessageMarker>, String> {
    message_id
        .parse::<u64>()
        .map(Id::new)
        .map_err(|e| format!("invalid message id `{message_id}`: {e}"))
}

fn parse_emoji(emoji: &str) -> RequestReactionType<'_> {
    let trimmed = emoji.trim_start_matches('<').trim_end_matches('>');
    if let Some((name, id_str)) = trimmed.rsplit_once(':')
        && let Ok(id) = id_str.parse::<u64>()
    {
        let clean_name = name.trim_start_matches("a:");
        return RequestReactionType::Custom {
            id: Id::new(id),
            name: Some(clean_name),
        };
    }

    RequestReactionType::Unicode { name: emoji }
}

async fn decode_message(
    response: twilight_http::Response<Message>,
    context: &str,
) -> Result<Message, String> {
    response
        .model()
        .await
        .map_err(|e| format!("failed to deserialize {context} message: {e}"))
}

pub async fn send(channel_id: &str, content: &str) -> Result<Message, String> {
    let cid = parse_channel_id(channel_id)?;
    let resp = http_client()?
        .create_message(cid)
        .content(content)
        .await
        .map_err(|e| format!("discord send_message error: {e}"))?;

    decode_message(resp, "sent").await
}

pub async fn reply(channel_id: &str, message_id: &str, content: &str) -> Result<Message, String> {
    let cid = parse_channel_id(channel_id)?;
    let mid = parse_message_id(message_id)?;
    let resp = http_client()?
        .create_message(cid)
        .content(content)
        .reply(mid)
        .await
        .map_err(|e| format!("discord reply error: {e}"))?;

    decode_message(resp, "reply").await
}

pub async fn delete(channel_id: &str, message_id: &str) -> Result<(), String> {
    let cid = parse_channel_id(channel_id)?;
    let mid = parse_message_id(message_id)?;
    http_client()?
        .delete_message(cid, mid)
        .await
        .map_err(|e| format!("discord delete_message error: {e}"))?;

    Ok(())
}

pub async fn react(channel_id: &str, message_id: &str, emoji: &str) -> Result<(), String> {
    let cid = parse_channel_id(channel_id)?;
    let mid = parse_message_id(message_id)?;
    let reaction = parse_emoji(emoji);
    http_client()?
        .create_reaction(cid, mid, &reaction)
        .await
        .map_err(|e| format!("discord react error: {e}"))?;

    Ok(())
}

pub async fn create_message_with_content(
    channel_id: Id<ChannelMarker>,
    content: Option<&str>,
    embeds: &[Embed],
    components: &[Component],
) -> Result<Message, String> {
    let client = http_client()?;
    let mut req = client.create_message(channel_id);

    if let Some(text) = content {
        req = req.content(text);
    }
    if !embeds.is_empty() {
        req = req.embeds(embeds);
    }
    if !components.is_empty() {
        req = req.components(components);
    }

    let resp = req
        .await
        .map_err(|e| format!("discord create_message error: {e}"))?;

    decode_message(resp, "created").await
}

pub async fn create_message(
    channel_id: Id<ChannelMarker>,
    embeds: &[Embed],
    components: &[Component],
) -> Result<Message, String> {
    create_message_with_content(channel_id, None, embeds, components).await
}

pub async fn edit_message(
    channel_id: Id<ChannelMarker>,
    message_id: Id<MessageMarker>,
    content: Option<&str>,
    embeds: Option<&[Embed]>,
    components: Option<&[Component]>,
) -> Result<Message, String> {
    let client = http_client()?;
    let mut req = client.update_message(channel_id, message_id);

    if let Some(text) = content {
        req = req.content(Some(text));
    }
    if let Some(embeds) = embeds {
        req = req.embeds(Some(embeds));
    }
    if let Some(components) = components {
        req = req.components(Some(components));
    }

    let resp = req
        .await
        .map_err(|e| format!("discord update_message error: {e}"))?;

    decode_message(resp, "edited").await
}
