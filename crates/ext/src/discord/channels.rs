use crate::{
    discord::http_client,
    twilight_model::{channel::Channel, id::Id},
};

pub async fn get(channel_id: &str) -> Result<Channel, String> {
    let cid = channel_id
        .parse::<u64>()
        .map(Id::new)
        .map_err(|e| format!("invalid channel id `{channel_id}`: {e}"))?;

    let resp = http_client()?
        .channel(cid)
        .await
        .map_err(|e| format!("discord get_channel error: {e}"))?;

    resp.model()
        .await
        .map_err(|e| format!("failed to decode channel model: {e}"))
}
