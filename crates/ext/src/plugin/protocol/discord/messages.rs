use serde::{Deserialize, Serialize};
use twilight_model::channel::Message;

use super::impl_discord_subcall;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", content = "data")]
pub enum MessageRequest {
    Send(SendMessage),
    Reply(ReplyMessage),
    Delete(DeleteMessage),
    React(ReactMessage),
    #[serde(other)]
    Unsupported,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", content = "data")]
pub enum MessageResponse {
    Unit,
    Message(Box<Message>),
    #[serde(other)]
    Unsupported,
}

impl MessageResponse {
    #[must_use]
    pub const fn is_unit(&self) -> bool {
        matches!(self, Self::Unit)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SendMessage {
    pub channel_id: String,
    pub content: String,
}
impl From<SendMessage> for MessageRequest {
    fn from(v: SendMessage) -> Self {
        Self::Send(v)
    }
}
impl_discord_subcall!(SendMessage, Messages, MessageResponse::Message(Message));

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReplyMessage {
    pub channel_id: String,
    pub message_id: String,
    pub content: String,
}
impl From<ReplyMessage> for MessageRequest {
    fn from(v: ReplyMessage) -> Self {
        Self::Reply(v)
    }
}
impl_discord_subcall!(ReplyMessage, Messages, MessageResponse::Message(Message));

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeleteMessage {
    pub channel_id: String,
    pub message_id: String,
}
impl From<DeleteMessage> for MessageRequest {
    fn from(v: DeleteMessage) -> Self {
        Self::Delete(v)
    }
}
impl_discord_subcall!(DeleteMessage, Messages => Unit);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReactMessage {
    pub channel_id: String,
    pub message_id: String,
    pub emoji: String,
}
impl From<ReactMessage> for MessageRequest {
    fn from(v: ReactMessage) -> Self {
        Self::React(v)
    }
}
impl_discord_subcall!(ReactMessage, Messages => Unit);
