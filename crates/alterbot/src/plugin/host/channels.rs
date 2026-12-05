use super::util::{encode_model, err_str, parse_id};
use abi_stable::std_types::RString;
use alterbot_ext::abi::FfiBytes;
use twilight_http::Client as HttpClient;
use twilight_model::id::marker::ChannelMarker;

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
