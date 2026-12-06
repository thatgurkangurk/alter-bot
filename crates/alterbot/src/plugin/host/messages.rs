use super::decode_bytes;
use super::util::{encode_model, err_str, parse_id};
use abi_stable::std_types::RString;
use alterbot_ext::abi::FfiBytes;
use alterbot_ext::plugin::protocol::discord::messages::{MessageRequest, MessageResponse};
use twilight_http::{Client as HttpClient, request::channel::reaction::RequestReactionType};
use twilight_model::id::marker::{ChannelMarker, MessageMarker};

pub async fn handle(
    http: &'static HttpClient,
    req: MessageRequest,
) -> Result<MessageResponse, RString> {
    match req {
        MessageRequest::Send(v) => {
            let bytes = send(http, v.channel_id, v.content).await?;
            Ok(MessageResponse::Message(Box::new(decode_bytes(bytes)?)))
        }
        MessageRequest::Reply(v) => {
            let bytes = reply(http, v.channel_id, v.message_id, v.content).await?;
            Ok(MessageResponse::Message(Box::new(decode_bytes(bytes)?)))
        }
        MessageRequest::Delete(v) => {
            delete(http, v.channel_id, v.message_id).await?;
            Ok(MessageResponse::Unit)
        }
        MessageRequest::React(v) => {
            react(http, v.channel_id, v.message_id, v.emoji).await?;
            Ok(MessageResponse::Unit)
        }
        MessageRequest::Unsupported => Err(RString::from("Unsupported message operation")),
    }
}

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
