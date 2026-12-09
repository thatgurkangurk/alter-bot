pub mod interactions {
    use crate::{
        abi::call_host_async, plugin::protocol::discord::interactions::CreateInteractionResponse,
    };
    use twilight_model::{
        gateway::payload::incoming::InteractionCreate, http::interaction::InteractionResponse,
    };

    pub async fn create_response(
        interaction: &InteractionCreate,
        response: &InteractionResponse,
    ) -> Result<(), String> {
        call_host_async(CreateInteractionResponse {
            interaction_id: interaction.id.to_string(),
            token: interaction.token.clone(),
            response: Box::new(response.clone()),
        })
        .await
    }
}

pub mod messages {
    use crate::{
        abi::call_host_async,
        plugin::protocol::discord::messages::{
            DeleteMessage, ReactMessage, ReplyMessage, SendMessage,
        },
    };
    use twilight_model::channel::Message;

    pub async fn send(channel_id: &str, content: &str) -> Result<Message, String> {
        call_host_async(SendMessage {
            channel_id: channel_id.to_owned(),
            content: content.to_owned(),
        })
        .await
    }

    pub async fn reply(
        channel_id: &str,
        message_id: &str,
        content: &str,
    ) -> Result<Message, String> {
        call_host_async(ReplyMessage {
            channel_id: channel_id.to_owned(),
            message_id: message_id.to_owned(),
            content: content.to_owned(),
        })
        .await
    }

    pub async fn delete(channel_id: &str, message_id: &str) -> Result<(), String> {
        call_host_async(DeleteMessage {
            channel_id: channel_id.to_owned(),
            message_id: message_id.to_owned(),
        })
        .await
    }

    pub async fn react(channel_id: &str, message_id: &str, emoji: &str) -> Result<(), String> {
        call_host_async(ReactMessage {
            channel_id: channel_id.to_owned(),
            message_id: message_id.to_owned(),
            emoji: emoji.to_owned(),
        })
        .await
    }
}

pub mod channels {
    use crate::{abi::call_host_async, plugin::protocol::discord::channels::GetChannel};
    use twilight_model::channel::Channel;

    pub async fn get(channel_id: &str) -> Result<Channel, String> {
        call_host_async(GetChannel {
            channel_id: channel_id.to_owned(),
        })
        .await
    }
}

pub mod users {
    use crate::{
        abi::call_host_async,
        plugin::protocol::discord::users::{GetCurrentUser, GetMember, GetUser},
    };
    use twilight_model::{
        guild::Member,
        user::{CurrentUser, User},
    };

    pub async fn get(user_id: &str) -> Result<User, String> {
        call_host_async(GetUser {
            user_id: user_id.to_owned(),
        })
        .await
    }

    pub async fn current() -> Result<CurrentUser, String> {
        call_host_async(GetCurrentUser).await
    }

    pub async fn get_member(guild_id: &str, user_id: &str) -> Result<Member, String> {
        call_host_async(GetMember {
            guild_id: guild_id.to_owned(),
            user_id: user_id.to_owned(),
        })
        .await
    }
}

pub mod guilds {
    use crate::{abi::call_host_async, plugin::protocol::discord::guilds::TimeoutMember};
    use twilight_model::util::Timestamp;

    pub async fn timeout_member(
        guild_id: &str,
        user_id: &str,
        until: Option<Timestamp>,
    ) -> Result<(), String> {
        call_host_async(TimeoutMember {
            guild_id: guild_id.to_owned(),
            user_id: user_id.to_owned(),
            until_unix_secs: until.map(Timestamp::as_secs),
        })
        .await
    }
}
