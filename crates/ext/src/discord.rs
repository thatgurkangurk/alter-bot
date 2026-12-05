use crate::abi::{AbiFuture, FfiBytes, FfiJson};
use abi_stable::{
    sabi_trait,
    std_types::{RResult, RStr, RString},
};
use twilight_model::{
    channel::{Channel, Message},
    guild::Member,
    user::{CurrentUser, User},
};

macro_rules! host_call {
    ($method:ident($($arg:expr),*)) => {
        crate::abi::discord()
            .$method($($arg.into()),*)
            .await
            .into_result()
            .map(Into::into)
            .map_err(Into::into)
    };
}

macro_rules! host_call_json {
    ($ty:ty, $method:ident($($arg:expr),*)) => {{
        let raw = crate::abi::discord()
            .$method($($arg.into()),*)
            .await
            .into_result()
            .map_err(String::from)?;
        FfiJson::<$ty>::from(raw)
            .decode()
            .map_err(|e| format!("failed to decode twilight model: {e}"))
    }};
}

#[sabi_trait]
pub trait DiscordHostApi: Send + Sync + 'static {
    fn messages_send(
        &self,
        channel_id: RStr<'_>,
        content: RStr<'_>,
    ) -> AbiFuture<RResult<FfiBytes, RString>>;

    fn messages_reply(
        &self,
        channel_id: RStr<'_>,
        message_id: RStr<'_>,
        content: RStr<'_>,
    ) -> AbiFuture<RResult<FfiBytes, RString>>;

    fn messages_delete(
        &self,
        channel_id: RStr<'_>,
        message_id: RStr<'_>,
    ) -> AbiFuture<RResult<(), RString>>;

    fn messages_react(
        &self,
        channel_id: RStr<'_>,
        message_id: RStr<'_>,
        emoji: RStr<'_>,
    ) -> AbiFuture<RResult<(), RString>>;

    fn channels_get(&self, channel_id: RStr<'_>) -> AbiFuture<RResult<FfiBytes, RString>>;

    fn users_get(&self, user_id: RStr<'_>) -> AbiFuture<RResult<FfiBytes, RString>>;

    fn users_current(&self) -> AbiFuture<RResult<FfiBytes, RString>>;

    fn users_get_member(
        &self,
        guild_id: RStr<'_>,
        user_id: RStr<'_>,
    ) -> AbiFuture<RResult<FfiBytes, RString>>;
}

pub mod messages {
    use super::*;

    pub async fn send(channel_id: &str, content: &str) -> Result<Message, String> {
        host_call_json!(Message, messages_send(channel_id, content))
    }

    pub async fn reply(
        channel_id: &str,
        message_id: &str,
        content: &str,
    ) -> Result<Message, String> {
        host_call_json!(Message, messages_reply(channel_id, message_id, content))
    }

    pub async fn delete(channel_id: &str, message_id: &str) -> Result<(), String> {
        host_call!(messages_delete(channel_id, message_id))
    }

    pub async fn react(channel_id: &str, message_id: &str, emoji: &str) -> Result<(), String> {
        host_call!(messages_react(channel_id, message_id, emoji))
    }
}

pub mod channels {
    use super::*;

    pub async fn get(channel_id: &str) -> Result<Channel, String> {
        host_call_json!(Channel, channels_get(channel_id))
    }
}

pub mod users {
    use super::*;

    pub async fn get(user_id: &str) -> Result<User, String> {
        host_call_json!(User, users_get(user_id))
    }

    pub async fn current() -> Result<CurrentUser, String> {
        host_call_json!(CurrentUser, users_current())
    }

    pub async fn get_member(guild_id: &str, user_id: &str) -> Result<Member, String> {
        host_call_json!(Member, users_get_member(guild_id, user_id))
    }
}
