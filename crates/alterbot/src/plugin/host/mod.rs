mod channels;
mod config;
mod fs;
mod guilds;
mod interactions;
pub mod ipc;
mod messages;
mod plugin_host;
mod users;
mod util;

use std::future::Future;

use abi_stable::{
    sabi_trait::TD_Opaque,
    std_types::{RArc, RResult, RString},
};
use alterbot_ext::{
    abi::{AbiFuture, FfiBytes, FfiJson, HostContext, PluginHandle},
    plugin::{
        PluginHostApi_TO,
        protocol::discord::{AsyncDiscordRequest, AsyncDiscordResponse},
    },
};
use plugin_host::PluginHost;
use serde::de::DeserializeOwned;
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
    pub const fn new(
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

    pub fn run<F, T>(&self, fut: F) -> AbiFuture<RResult<T, RString>>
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

    pub async fn handle_discord(
        &self,
        req: AsyncDiscordRequest,
    ) -> Result<AsyncDiscordResponse, RString> {
        match req {
            AsyncDiscordRequest::Messages(req) => Ok(AsyncDiscordResponse::Messages(
                messages::handle(self.http, req).await?,
            )),
            AsyncDiscordRequest::Channels(req) => Ok(AsyncDiscordResponse::Channels(
                channels::handle(self.http, req).await?,
            )),
            AsyncDiscordRequest::Users(req) => Ok(AsyncDiscordResponse::Users(
                users::handle(self.http, req).await?,
            )),
            AsyncDiscordRequest::Interactions(req) => Ok(AsyncDiscordResponse::Interactions(
                interactions::handle(self.http, self.application_id, req).await?,
            )),
            AsyncDiscordRequest::Guilds(req) => Ok(AsyncDiscordResponse::Guilds(
                guilds::handle(self.http, req).await?,
            )),
            AsyncDiscordRequest::Unsupported => {
                Err(RString::from("Unsupported Discord host operation"))
            }
        }
    }
}

pub(super) fn decode_bytes<T: DeserializeOwned>(bytes: FfiBytes) -> Result<T, RString> {
    FfiJson::<T>::from(bytes)
        .decode()
        .map_err(|e| RString::from(format!("Failed to decode Twilight model: {e}")))
}

pub fn make_host_context(
    http: &'static HttpClient,
    application_id: Id<ApplicationMarker>,
    plugin_name: &str,
) -> HostContext {
    let discord = TwilightHost::new(http, application_id, TokioHandle::current());
    let plugin: PluginHandle = PluginHostApi_TO::from_ptr(
        RArc::new(PluginHost {
            plugin_name: plugin_name.to_string(),
            discord,
        }),
        TD_Opaque,
    );
    HostContext { plugin }
}
