use twilight_model::gateway::event::Event;

use crate::wasm::host::alterbot::plugin::types::UserInfo;

use super::host::{BotEvent, MessageEvent};

pub fn to_wit_event(event: &Event) -> BotEvent {
    match event {
        Event::MessageCreate(msg) => BotEvent::MessageCreate(MessageEvent {
            id: msg.id.to_string(),
            channel_id: msg.channel_id.to_string(),
            guild_id: msg.guild_id.map(|id| id.to_string()),
            author: UserInfo {
                id: msg.author.id.to_string(),
                username: msg.author.name.clone(),
                bot: msg.author.bot,
            },
            content: msg.content.clone(),
        }),
        other => BotEvent::Other(format!("{:?}", other.kind())),
    }
}
