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

use alterbot_abi::{AbiBytesFuture, FfiBytes, FfiBytesResult, FfiLogLevel, HostContext};
use alterbot_ext::{
    abi::FfiJson,
    plugin::protocol::discord::{AsyncDiscordRequest, AsyncDiscordResponse},
};
use plugin_host::PluginHost;
use serde::de::DeserializeOwned;
use stabby::{result::Result as StabbyResult, string::String as StabbyString};
use tokio::runtime::Handle as TokioHandle;
use twilight_http::Client as HttpClient;
use twilight_model::id::{Id, marker::ApplicationMarker};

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

    pub async fn handle_discord(
        &self,
        req: AsyncDiscordRequest,
    ) -> Result<AsyncDiscordResponse, String> {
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
                Err("Unsupported Discord host operation".to_string())
            }
        }
    }
}

pub(super) fn decode_bytes<T: DeserializeOwned>(bytes: FfiBytes) -> Result<T, String> {
    FfiJson::<T>::from(bytes)
        .decode()
        .map_err(|e| format!("Failed to decode Twilight model: {e}"))
}

extern "C" fn host_log_cb(ctx: *const (), level: FfiLogLevel, msg: StabbyString) {
    if ctx.is_null() {
        return;
    }
    #[allow(unsafe_code)]
    let host = unsafe { &*ctx.cast::<PluginHost>() };
    host.log(level, &String::from(msg));
}

extern "C" fn host_call_cb(ctx: *const (), payload: FfiBytes) -> FfiBytesResult {
    if ctx.is_null() {
        return StabbyResult::Err(StabbyString::from("Null HostContext pointer"));
    }
    #[allow(unsafe_code)]
    let host = unsafe { &*ctx.cast::<PluginHost>() };
    match host.call_sync(payload) {
        Ok(bytes) => StabbyResult::Ok(bytes),
        Err(err) => StabbyResult::Err(StabbyString::from(err)),
    }
}

extern "C" fn host_call_async_cb(ctx: *const (), payload: FfiBytes) -> AbiBytesFuture {
    if ctx.is_null() {
        return AbiBytesFuture::new(async {
            StabbyResult::Err(StabbyString::from("Null HostContext pointer"))
        });
    }
    #[allow(unsafe_code)]
    let host = unsafe { &*ctx.cast::<PluginHost>() }.clone();
    host.call_async_ffi(payload)
}

extern "C" fn host_drop_ctx_cb(ctx: *const ()) {
    if ctx.is_null() {
        return;
    }
    #[allow(unsafe_code)]
    unsafe {
        // cast const to mut via cast_mut before reclaiming Box ownership
        drop(Box::from_raw(ctx.cast_mut().cast::<PluginHost>()));
    }
}

pub fn make_host_context(
    http: &'static HttpClient,
    application_id: Id<ApplicationMarker>,
    plugin_name: &str,
) -> HostContext {
    let discord = TwilightHost::new(http, application_id, TokioHandle::current());
    let host = Box::new(PluginHost {
        plugin_name: plugin_name.to_string(),
        discord,
    });
    let raw_ctx = Box::into_raw(host) as *const ();

    HostContext {
        ctx: raw_ctx,
        log: host_log_cb,
        call: host_call_cb,
        call_async: host_call_async_cb,
        drop_ctx: host_drop_ctx_cb,
    }
}
