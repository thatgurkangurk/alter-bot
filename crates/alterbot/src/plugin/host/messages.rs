use super::util::{encode_model, err_str, parse_id};
use abi_stable::std_types::RString;
use alterbot_ext::abi::FfiBytes;
use twilight_http::{Client as HttpClient, request::channel::reaction::RequestReactionType};
use twilight_model::id::marker::{ChannelMarker, MessageMarker};

pub(super) async fn send(
    http: &'static HttpClient,
    cid: String,
    body: String,
) -> Result<FfiBytes, RString> {
    let channel_id = parse_id::<ChannelMarker>(&cid, "channel")?;
    let msg = http
        .create_message(channel_id)
        .content(&body)
        .await
        .map_err(err_str)?
        .model()
        .await
        .map_err(err_str)?;
    encode_model(&msg)
}

pub(super) async fn reply(
    http: &'static HttpClient,
    cid: String,
    mid: String,
    body: String,
) -> Result<FfiBytes, RString> {
    let channel_id = parse_id::<ChannelMarker>(&cid, "channel")?;
    let message_id = parse_id::<MessageMarker>(&mid, "message")?;
    let msg = http
        .create_message(channel_id)
        .reply(message_id)
        .content(&body)
        .await
        .map_err(err_str)?
        .model()
        .await
        .map_err(err_str)?;
    encode_model(&msg)
}

pub(super) async fn delete(
    http: &'static HttpClient,
    cid: String,
    mid: String,
) -> Result<(), RString> {
    let channel_id = parse_id::<ChannelMarker>(&cid, "channel")?;
    let message_id = parse_id::<MessageMarker>(&mid, "message")?;
    http.delete_message(channel_id, message_id)
        .await
        .map_err(err_str)?;
    Ok(())
}

pub(super) async fn react(
    http: &'static HttpClient,
    cid: String,
    mid: String,
    emoji: String,
) -> Result<(), RString> {
    let channel_id = parse_id::<ChannelMarker>(&cid, "channel")?;
    let message_id = parse_id::<MessageMarker>(&mid, "message")?;
    let reaction = RequestReactionType::Unicode { name: &emoji };
    http.create_reaction(channel_id, message_id, &reaction)
        .await
        .map_err(err_str)?;
    Ok(())
}
