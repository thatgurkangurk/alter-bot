use super::types::FfiJson;
use crate::plugin::{
    PluginHostApi_TO,
    protocol::{AsyncHostCall, AsyncHostResponse, HostResponse, SyncHostCall},
};
use abi_stable::{
    StableAbi,
    std_types::{RArc, RResult},
};
use std::sync::OnceLock;

pub type PluginHandle = PluginHostApi_TO<RArc<()>>;

#[repr(C)]
#[derive(StableAbi)]
pub struct HostContext {
    pub plugin: PluginHandle,
}

pub static HOST: OnceLock<HostContext> = OnceLock::new();

pub fn plugin() -> &'static PluginHandle {
    #[allow(clippy::expect_used)]
    &HOST.get().expect("alterbot plugin not initialized").plugin
}

pub fn call_host<C: SyncHostCall>(call: C) -> Result<C::Response, String> {
    let payload = FfiJson::new(&call.into_request())
        .map_err(|e| format!("Failed to serialize host request: {e}"))?
        .into_bytes();

    let resp_bytes = match plugin().call(payload) {
        RResult::ROk(bytes) => bytes,
        RResult::RErr(err) => return Err(err.into_string()),
    };

    let resp = FfiJson::<HostResponse>::from(resp_bytes)
        .decode()
        .map_err(|e| format!("Failed to deserialize host response: {e}"))?;

    C::from_response(resp)
}

pub async fn call_host_async<C: AsyncHostCall>(call: C) -> Result<C::Response, String> {
    let payload = FfiJson::new(&call.into_request())
        .map_err(|e| format!("Failed to serialize async host request: {e}"))?
        .into_bytes();

    let resp_bytes = match plugin().call_async(payload).await {
        RResult::ROk(bytes) => bytes,
        RResult::RErr(err) => return Err(err.into_string()),
    };

    let resp = FfiJson::<AsyncHostResponse>::from(resp_bytes)
        .decode()
        .map_err(|e| format!("Failed to deserialize async host response: {e}"))?;

    C::from_response(resp)
}
