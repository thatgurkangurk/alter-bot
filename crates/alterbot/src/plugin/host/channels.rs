use super::util::{encode_model, err_str, parse_id};
use abi_stable::std_types::RString;
use alterbot_ext::abi::FfiBytes;
use twilight_http::Client as HttpClient;
use twilight_model::id::marker::ChannelMarker;

use alterbot_ext::plugin::protocol::discord::channels::{ChannelRequest, ChannelResponse};

use super::decode_bytes;

pub async fn handle(
    http: &'static HttpClient,
    req: ChannelRequest,
) -> Result<ChannelResponse, RString> {
    match req {
        ChannelRequest::Get(v) => {
            let bytes = get(http, v.channel_id).await?;
            Ok(ChannelResponse::Channel(Box::new(decode_bytes(bytes)?)))
        }
        ChannelRequest::Unsupported => Err(RString::from("Unsupported channel operation")),
    }
}

pub(super) async fn get(http: &'static HttpClient, cid: String) -> Result<FfiBytes, RString> {
    let channel_id = parse_id::<ChannelMarker>(&cid, "channel")?;
    let ch = http
        .channel(channel_id)
        .await
        .map_err(err_str)?
        .model()
        .await
        .map_err(err_str)?;
    encode_model(&ch)
}
