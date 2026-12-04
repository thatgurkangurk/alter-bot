use crate::wasm::host::{HostState, alterbot};
use alterbot::discord::{
    channels::{ChannelInfo, Host as ChannelsHost},
    messages::Host as MessagesHost,
    users::{Host as UsersHost, UserInfo},
};
use twilight_http::request::channel::reaction::RequestReactionType;
use twilight_model::id::{
    Id,
    marker::{ChannelMarker, EmojiMarker, MessageMarker, UserMarker},
};

impl MessagesHost for HostState {
    async fn send(&mut self, channel_id: String, content: String) -> Result<String, String> {
        let id = channel_id
            .parse::<u64>()
            .map_err(|_| "invalid channel_id".to_string())?;
        let msg = self
            .http
            .create_message(Id::new(id))
            .content(&content)
            .await
            .map_err(|e| e.to_string())?
            .model()
            .await
            .map_err(|e| e.to_string())?;

        Ok(msg.id.to_string())
    }

    async fn reply(
        &mut self,
        channel_id: String,
        message_id: String,
        content: String,
    ) -> Result<String, String> {
        let channel_id = channel_id
            .parse::<u64>()
            .map_err(|_| "invalid channel_id".to_string())?;

        let message_id = message_id
            .parse::<u64>()
            .map_err(|_| "invalid channel_id".to_string())?;

        let msg = self
            .http
            .create_message(Id::new(channel_id))
            .reply(Id::new(message_id))
            .content(&content)
            .await
            .map_err(|e| e.to_string())?
            .model()
            .await
            .map_err(|e| e.to_string())?;

        Ok(msg.id.to_string())
    }

    async fn delete(&mut self, channel_id: String, message_id: String) -> Result<(), String> {
        let channel_id = channel_id
            .parse::<u64>()
            .map(Id::<ChannelMarker>::new)
            .map_err(|_| "invalid channel_id".to_string())?;
        let message_id = message_id
            .parse::<u64>()
            .map(Id::<MessageMarker>::new)
            .map_err(|_| "invalid message_id".to_string())?;

        self.http
            .delete_message(channel_id, message_id)
            .await
            .map_err(|e| e.to_string())?;

        Ok(())
    }

    async fn react(
        &mut self,
        channel_id: String,
        message_id: String,
        emoji: String,
    ) -> Result<(), String> {
        let channel_id = channel_id
            .parse::<u64>()
            .map(Id::<ChannelMarker>::new)
            .map_err(|_| "invalid channel_id".to_string())?;
        let message_id = message_id
            .parse::<u64>()
            .map(Id::<MessageMarker>::new)
            .map_err(|_| "invalid message_id".to_string())?;

        let reaction = parse_reaction(&emoji);

        self.http
            .create_reaction(channel_id, message_id, &reaction)
            .await
            .map_err(|e| e.to_string())?;

        Ok(())
    }
}

fn parse_reaction(raw: &str) -> RequestReactionType<'_> {
    let trimmed = raw.trim().trim_start_matches('<').trim_end_matches('>');
    let trimmed = trimmed.strip_prefix("a:").unwrap_or(trimmed);

    if let Some((name, id_str)) = trimmed.split_once(':')
        && let Ok(id) = id_str.parse::<u64>()
    {
        return RequestReactionType::Custom {
            id: Id::<EmojiMarker>::new(id),
            name: Some(name),
        };
    }

    RequestReactionType::Unicode { name: raw }
}

impl ChannelsHost for HostState {
    async fn get(&mut self, channel_id: String) -> Result<ChannelInfo, String> {
        let channel_id = channel_id
            .parse::<u64>()
            .map(Id::<ChannelMarker>::new)
            .map_err(|_| "invalid channel_id".to_string())?;

        let channel = self
            .http
            .channel(channel_id)
            .await
            .map_err(|e| e.to_string())?
            .model()
            .await
            .map_err(|e| e.to_string())?;

        Ok(ChannelInfo {
            id: channel.id.to_string(),
            name: channel.name.unwrap_or_default(),
            guild_id: channel.guild_id.map(|g| g.to_string()),
        })
    }
}

impl UsersHost for HostState {
    async fn get(&mut self, user_id: String) -> Result<UserInfo, String> {
        let user_id = user_id
            .parse::<u64>()
            .map(Id::<UserMarker>::new)
            .map_err(|_| "invalid user_id".to_string())?;

        let user = self
            .http
            .user(user_id)
            .await
            .map_err(|e| e.to_string())?
            .model()
            .await
            .map_err(|e| e.to_string())?;

        Ok(UserInfo {
            id: user.id.to_string(),
            username: user.name,
            bot: user.bot,
        })
    }
}
