mod channels;
mod guilds;
mod interactions;
mod logging;
mod messages;
mod users;
mod util;

use std::future::Future;

use abi_stable::{
    sabi_trait::TD_Opaque,
    std_types::{RArc, ROption, RResult, RStr, RString},
};
use alterbot_ext::{
    abi::{AbiFuture, DiscordHandle, FfiBytes, HostContext, PluginHandle},
    discord::{DiscordHostApi, DiscordHostApi_TO},
    plugin::PluginHostApi_TO,
};
use logging::TracingPluginHost;
use tokio::runtime::Handle as TokioHandle;
use twilight_http::Client as HttpClient;
use twilight_model::id::{Id, marker::ApplicationMarker};
use util::into_rresult;

#[derive(Clone)]
pub struct TwilightHost {
    http: &'static HttpClient,
    application_id: Id<ApplicationMarker>,
    rt: TokioHandle,
}

impl TwilightHost {
    pub fn new(
        http: &'static HttpClient,
        application_id: Id<ApplicationMarker>,
        rt: TokioHandle,
    ) -> Self {
        Self {
            http,
            application_id,
            rt,
        }
    }

    fn run<F, T>(&self, fut: F) -> AbiFuture<RResult<T, RString>>
    where
        F: Future<Output = Result<T, RString>> + Send + 'static,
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

impl DiscordHostApi for TwilightHost {
    fn messages_send(
        &self,
        channel_id: RStr<'_>,
        content: RStr<'_>,
    ) -> AbiFuture<RResult<FfiBytes, RString>> {
        self.run(messages::send(
            self.http,
            channel_id.to_string(),
            content.to_string(),
        ))
    }

    fn messages_reply(
        &self,
        channel_id: RStr<'_>,
        message_id: RStr<'_>,
        content: RStr<'_>,
    ) -> AbiFuture<RResult<FfiBytes, RString>> {
        self.run(messages::reply(
            self.http,
            channel_id.to_string(),
            message_id.to_string(),
            content.to_string(),
        ))
    }

    fn messages_delete(
        &self,
        channel_id: RStr<'_>,
        message_id: RStr<'_>,
    ) -> AbiFuture<RResult<(), RString>> {
        self.run(messages::delete(
            self.http,
            channel_id.to_string(),
            message_id.to_string(),
        ))
    }

    fn messages_react(
        &self,
        channel_id: RStr<'_>,
        message_id: RStr<'_>,
        emoji: RStr<'_>,
    ) -> AbiFuture<RResult<(), RString>> {
        self.run(messages::react(
            self.http,
            channel_id.to_string(),
            message_id.to_string(),
            emoji.to_string(),
        ))
    }

    fn channels_get(&self, channel_id: RStr<'_>) -> AbiFuture<RResult<FfiBytes, RString>> {
        self.run(channels::get(self.http, channel_id.to_string()))
    }

    fn users_get(&self, user_id: RStr<'_>) -> AbiFuture<RResult<FfiBytes, RString>> {
        self.run(users::get(self.http, user_id.to_string()))
    }

    fn users_current(&self) -> AbiFuture<RResult<FfiBytes, RString>> {
        self.run(users::current(self.http))
    }

    fn users_get_member(
        &self,
        guild_id: RStr<'_>,
        user_id: RStr<'_>,
    ) -> AbiFuture<RResult<FfiBytes, RString>> {
        self.run(users::get_member(
            self.http,
            guild_id.to_string(),
            user_id.to_string(),
        ))
    }

    fn interactions_create_response(
        &self,
        interaction_id: RStr<'_>,
        token: RStr<'_>,
        response: FfiBytes,
    ) -> AbiFuture<RResult<(), RString>> {
        self.run(interactions::create_response(
            self.http,
            self.application_id,
            interaction_id.to_string(),
            token.to_string(),
            response,
        ))
    }

    fn guilds_timeout_member(
        &self,
        guild_id: RStr<'_>,
        user_id: RStr<'_>,
        until_unix_secs: ROption<i64>,
    ) -> AbiFuture<RResult<(), RString>> {
        self.run(guilds::timeout_member(
            self.http,
            guild_id.to_string(),
            user_id.to_string(),
            until_unix_secs.into_option(),
        ))
    }
}

pub fn make_host_context(
    http: &'static HttpClient,
    application_id: Id<ApplicationMarker>,
    plugin_name: &str,
) -> HostContext {
    let discord: DiscordHandle = DiscordHostApi_TO::from_ptr(
        RArc::new(TwilightHost::new(
            http,
            application_id,
            TokioHandle::current(),
        )),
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
