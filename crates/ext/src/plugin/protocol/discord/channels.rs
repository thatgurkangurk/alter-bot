use serde::{Deserialize, Serialize};
use twilight_model::channel::Channel;

use super::impl_discord_subcall;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", content = "data")]
pub enum ChannelRequest {
    Get(GetChannel),
    #[serde(other)]
    Unsupported,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", content = "data")]
pub enum ChannelResponse {
    Channel(Box<Channel>),
    #[serde(other)]
    Unsupported,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GetChannel {
    pub channel_id: String,
}
impl From<GetChannel> for ChannelRequest {
    fn from(v: GetChannel) -> Self {
        Self::Get(v)
    }
}
impl_discord_subcall!(GetChannel, Channels, ChannelResponse::Channel(Channel));
