use alterbot_abi::{AbiBytesFuture, FfiBytes, FfiLogLevel};
use alterbot_ext::{
    abi::FfiJson,
    handle_cache_request,
    plugin::protocol::{AsyncHostRequest, AsyncHostResponse, HostRequest, HostResponse},
};
use stabby::{result::Result as StabbyResult, string::String as StabbyString};

use super::{TwilightHost, config, fs, ipc};

#[derive(Clone)]
pub struct PluginHost {
    pub plugin_name: String,
    pub discord: TwilightHost,
}

impl PluginHost {
    pub fn log(&self, level: FfiLogLevel, message: &str) {
        let plugin = self.plugin_name.as_str();
        match level {
            FfiLogLevel::Trace => {
                tracing::trace!(target: "alterbot::plugin", "[{plugin}] {message}");
            }
            FfiLogLevel::Debug => {
                tracing::debug!(target: "alterbot::plugin", "[{plugin}] {message}");
            }
            FfiLogLevel::Info => {
                tracing::info!(target: "alterbot::plugin", "[{plugin}] {message}");
            }
            FfiLogLevel::Warn => {
                tracing::warn!(target: "alterbot::plugin", "[{plugin}] {message}");
            }
            FfiLogLevel::Error => {
                tracing::error!(target: "alterbot::plugin", "[{plugin}] {message}");
            }
        }
    }

    pub fn call_sync(&self, payload: FfiBytes) -> Result<FfiBytes, String> {
        let req = FfiJson::<HostRequest>::from(payload)
            .decode()
            .map_err(|e| format!("Invalid host request: {e}"))?;

        let resp = match req {
            HostRequest::Fs(fs_req) => HostResponse::Fs(fs::handle(&self.plugin_name, &fs_req)?),
            HostRequest::Ipc(ipc_req) => {
                HostResponse::Ipc(ipc::handle(&self.plugin_name, &ipc_req)?)
            }
            HostRequest::Config(config_req) => {
                HostResponse::Config(config::handle(&self.plugin_name, &config_req)?)
            }
            HostRequest::Cache(cache_req) => {
                HostResponse::Cache(handle_cache_request!(crate::context::cache(), cache_req)?)
            }
            HostRequest::Unsupported => {
                return Err("Unsupported host operation".to_string());
            }
        };

        FfiJson::new(&resp)
            .map(FfiJson::into_bytes)
            .map_err(|e| format!("Failed to serialise host response: {e}"))
    }

    pub fn call_async_ffi(&self, payload: FfiBytes) -> AbiBytesFuture {
        let discord = self.discord.clone();
        let plugin_name = self.plugin_name.clone();

        AbiBytesFuture::new(async move {
            let req = match FfiJson::<AsyncHostRequest>::from(payload).decode() {
                Ok(req) => req,
                Err(e) => {
                    return StabbyResult::Err(StabbyString::from(format!(
                        "Invalid async host request: {e}"
                    )));
                }
            };

            // clone handle so spawn can borrow discord.rt while the task owns discord
            let task_discord = discord.clone();
            let handle = discord.rt.spawn(async move {
                let resp = match req {
                    AsyncHostRequest::Discord(discord_req) => {
                        AsyncHostResponse::Discord(task_discord.handle_discord(discord_req).await?)
                    }
                    AsyncHostRequest::Ipc(ipc_req) => {
                        AsyncHostResponse::Ipc(ipc::handle_async(&plugin_name, ipc_req).await?)
                    }
                    AsyncHostRequest::Unsupported => {
                        return Err("Unsupported async host operation".to_string());
                    }
                };

                FfiJson::new(&resp)
                    .map(FfiJson::into_bytes)
                    .map_err(|e| format!("Failed to serialise async host response: {e}"))
            });

            match handle.await {
                Ok(Ok(bytes)) => StabbyResult::Ok(bytes),
                Ok(Err(err)) => StabbyResult::Err(StabbyString::from(err)),
                Err(err) => {
                    StabbyResult::Err(StabbyString::from(format!("Host task panicked: {err}")))
                }
            }
        })
    }
}
