use alterbot_ext::plugin::types::BotEvent;
use twilight_model::gateway::event::Event;

pub fn to_bot_event(event: &Event) -> Option<BotEvent> {
    match BotEvent::from_twilight(event) {
        Ok(bot_event) => bot_event,
        Err(e) => {
            tracing::error!(
                target: "alterbot::plugin",
                kind = ?event.kind(),
                "Failed to encode gateway event for plugins: {e}"
            );
            None
        }
    }
}
