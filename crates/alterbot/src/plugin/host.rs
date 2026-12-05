use std::{fmt::Display, str::FromStr};

use abi_stable::{
    sabi_trait::TD_Opaque,
    std_types::{RArc, RResult, RStr, RString},
};
use alterbot_ext::{
    abi::{AbiFuture, DiscordHandle, FfiBytes, FfiJson, HostContext, PluginHandle},
    discord::{DiscordHostApi, DiscordHostApi_TO},
    plugin::{PluginHostApi, PluginHostApi_TO, host::LogLevel},
};
use serde::Serialize;
use tokio::runtime::Handle as TokioHandle;
use twilight_http::{Client as HttpClient, request::channel::reaction::RequestReactionType};
use twilight_model::id::{
    Id,
    marker::{ChannelMarker, GuildMarker, MessageMarker, UserMarker},
};

#[derive(Clone)]
pub struct TwilightHost {
    http: &'static HttpClient,
    rt: TokioHandle,
}

impl TwilightHost {
    pub fn new(http: &'static HttpClient, rt: TokioHandle) -> Self {
        Self { http, rt }
    }

    fn run<F, T>(&self, fut: F) -> AbiFuture<RResult<T, RString>>
    where
        F: std::future::Future<Output = Result<T, RString>> + Send + 'static,
        T: Send + 'static,
    {
        let handle = self.rt.spawn(fut);
        AbiFuture::new(async move {
            match handle.await {
                Ok(res) => into_rresult(res),
                Err(e) => RResult::RErr(RString::from(format!("Host task panicked: {e}"))),
            }
        })
    }
}
fn parse_id<T>(raw: &str, kind: &str) -> Result<Id<T>, RString> {
    u64::from_str(raw)
        .map(Id::new)
        .map_err(|_| RString::from(format!("Invalid {kind} ID: {raw}")))
}

fn err_str(e: impl Display) -> RString {
    RString::from(e.to_string())
}

fn encode_model<T: Serialize>(value: &T) -> Result<FfiBytes, RString> {
    FfiJson::new(value)
        .map(FfiJson::into_bytes)
        .map_err(err_str)
}

fn into_rresult<T>(res: Result<T, RString>) -> RResult<T, RString> {
    match res {
        Ok(v) => RResult::ROk(v),
        Err(e) => RResult::RErr(e),
    }
}

impl DiscordHostApi for TwilightHost {
    fn messages_send(
        &self,
        channel_id: RStr<'_>,
        content: RStr<'_>,
    ) -> AbiFuture<RResult<FfiBytes, RString>> {
        let http = self.http;
        let (cid, body) = (channel_id.to_string(), content.to_string());

        self.run(async move {
            let channel_id = parse_id::<ChannelMarker>(&cid, "channel")?;
            let res = http
                .create_message(channel_id)
                .content(&body)
                .await
                .map_err(err_str)?;
            let msg = res.model().await.map_err(err_str)?;
            encode_model(&msg)
        })
    }

    fn messages_reply(
        &self,
        channel_id: RStr<'_>,
        message_id: RStr<'_>,
        content: RStr<'_>,
    ) -> AbiFuture<RResult<FfiBytes, RString>> {
        let http = self.http;
        let (cid, mid, body) = (
            channel_id.to_string(),
            message_id.to_string(),
            content.to_string(),
        );

        self.run(async move {
            let channel_id = parse_id::<ChannelMarker>(&cid, "channel")?;
            let message_id = parse_id::<MessageMarker>(&mid, "message")?;
            let res = http
                .create_message(channel_id)
                .reply(message_id)
                .content(&body)
                .await
                .map_err(err_str)?;
            let msg = res.model().await.map_err(err_str)?;
            encode_model(&msg)
        })
    }

    fn messages_delete(
        &self,
        channel_id: RStr<'_>,
        message_id: RStr<'_>,
    ) -> AbiFuture<RResult<(), RString>> {
        let http = self.http;
        let (cid, mid) = (channel_id.to_string(), message_id.to_string());

        self.run(async move {
            let channel_id = parse_id::<ChannelMarker>(&cid, "channel")?;
            let message_id = parse_id::<MessageMarker>(&mid, "message")?;
            http.delete_message(channel_id, message_id)
                .await
                .map_err(err_str)?;
            Ok(())
        })
    }

    fn messages_react(
        &self,
        channel_id: RStr<'_>,
        message_id: RStr<'_>,
        emoji: RStr<'_>,
    ) -> AbiFuture<RResult<(), RString>> {
        let http = self.http;
        let (cid, mid, emoji) = (
            channel_id.to_string(),
            message_id.to_string(),
            emoji.to_string(),
        );

        self.run(async move {
            let channel_id = parse_id::<ChannelMarker>(&cid, "channel")?;
            let message_id = parse_id::<MessageMarker>(&mid, "message")?;
            let reaction = RequestReactionType::Unicode { name: &emoji };
            http.create_reaction(channel_id, message_id, &reaction)
                .await
                .map_err(err_str)?;
            Ok(())
        })
    }

    fn channels_get(&self, channel_id: RStr<'_>) -> AbiFuture<RResult<FfiBytes, RString>> {
        let http = self.http;
        let cid = channel_id.to_string();

        self.run(async move {
            let channel_id = parse_id::<ChannelMarker>(&cid, "channel")?;
            let ch = http
                .channel(channel_id)
                .await
                .map_err(err_str)?
                .model()
                .await
                .map_err(err_str)?;
            encode_model(&ch)
        })
    }

    fn users_get(&self, user_id: RStr<'_>) -> AbiFuture<RResult<FfiBytes, RString>> {
        let http = self.http;
        let uid = user_id.to_string();

        self.run(async move {
            let user_id = parse_id::<UserMarker>(&uid, "user")?;
            let u = http
                .user(user_id)
                .await
                .map_err(err_str)?
                .model()
                .await
                .map_err(err_str)?;
            encode_model(&u)
        })
    }

    fn users_current(&self) -> AbiFuture<RResult<FfiBytes, RString>> {
        let http = self.http;

        self.run(async move {
            let u = http
                .current_user()
                .await
                .map_err(err_str)?
                .model()
                .await
                .map_err(err_str)?;
            encode_model(&u)
        })
    }

    fn users_get_member(
        &self,
        guild_id: RStr<'_>,
        user_id: RStr<'_>,
    ) -> AbiFuture<RResult<FfiBytes, RString>> {
        let http = self.http;
        let (gid, uid) = (guild_id.to_string(), user_id.to_string());

        self.run(async move {
            let guild_id = parse_id::<GuildMarker>(&gid, "guild")?;
            let user_id = parse_id::<UserMarker>(&uid, "user")?;
            let m = http
                .guild_member(guild_id, user_id)
                .await
                .map_err(err_str)?
                .model()
                .await
                .map_err(err_str)?;
            encode_model(&m)
        })
    }
}

pub struct TracingPluginHost {
    pub plugin_name: String,
}

impl PluginHostApi for TracingPluginHost {
    fn log(&self, level: LogLevel, msg: RStr<'_>) {
        let plugin = self.plugin_name.as_str();
        let message = msg.as_str();
        match level {
            LogLevel::Debug => tracing::debug!(target: "alterbot::plugin", %plugin, "{message}"),
            LogLevel::Info => tracing::info!(target: "alterbot::plugin", %plugin, "{message}"),
            LogLevel::Warn => tracing::warn!(target: "alterbot::plugin", %plugin, "{message}"),
            LogLevel::Error => tracing::error!(target: "alterbot::plugin", %plugin, "{message}"),
        }
    }
}

pub fn make_host_context(http: &'static HttpClient, plugin_name: &str) -> HostContext {
    let discord: DiscordHandle = DiscordHostApi_TO::from_ptr(
        RArc::new(TwilightHost::new(http, TokioHandle::current())),
        TD_Opaque,
    );
    let plugin: PluginHandle = PluginHostApi_TO::from_ptr(
        RArc::new(TracingPluginHost {
            plugin_name: plugin_name.to_string(),
        }),
        TD_Opaque,
    );
    HostContext { discord, plugin }
}
