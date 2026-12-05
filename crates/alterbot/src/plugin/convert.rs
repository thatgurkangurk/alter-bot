use alterbot_ext::plugin::types::BotEvent;
use twilight_model::gateway::event::Event;

pub fn to_bot_event(event: &Event) -> BotEvent {
    match event {
        Event::MessageCreate(msg) => BotEvent::from_message_create(msg).unwrap_or_else(|e| {
            BotEvent::Other(format!("MessageCreate(encode error: {e})").into())
        }),
        Event::InteractionCreate(interaction) => BotEvent::from_interaction_create(interaction)
            .unwrap_or_else(|e| {
                BotEvent::Other(format!("InteractionCreate(encode error: {e})").into())
            }),
        other => BotEvent::Other(format!("{:?}", other.kind()).into()),
    }
}
