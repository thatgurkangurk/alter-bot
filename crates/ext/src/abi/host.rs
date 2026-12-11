use alterbot_abi::{self, FfiBytes, FfiBytesResult, host_call, host_call_async};
use stabby::string::String as StabbyString;

use super::types::FfiJson;
use crate::plugin::protocol::{AsyncHostCall, AsyncHostResponse, HostResponse, SyncHostCall};

pub use alterbot_abi::{HOST, HostContext, host_context, host_log};

fn unpack_bytes_result(res: FfiBytesResult) -> Result<FfiBytes, String> {
    let std_res: Result<FfiBytes, StabbyString> = res.into();
    std_res.map_err(std::string::String::from)
}

pub fn call_host<C: SyncHostCall>(call: C) -> Result<C::Response, String> {
    let payload = FfiJson::new(&call.into_request())
        .map_err(|e| format!("Failed to serialize host request: {e}"))?
        .into_bytes();

    let resp_bytes = unpack_bytes_result(host_call(payload))?;

    let resp = FfiJson::<HostResponse>::from(resp_bytes)
        .decode()
        .map_err(|e| format!("Failed to deserialize host response: {e}"))?;

    C::from_response(resp)
}

pub async fn call_host_async<C: AsyncHostCall>(call: C) -> Result<C::Response, String> {
    let payload = FfiJson::new(&call.into_request())
        .map_err(|e| format!("Failed to serialize async host request: {e}"))?
        .into_bytes();

    let resp_bytes = unpack_bytes_result(host_call_async(payload).await)?;

    let resp = FfiJson::<AsyncHostResponse>::from(resp_bytes)
        .decode()
        .map_err(|e| format!("Failed to deserialize async host response: {e}"))?;

    C::from_response(resp)
}
