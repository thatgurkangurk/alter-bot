use abi_stable::std_types::{RResult, RStr, RString};
use alterbot_ext::{
    abi::{AbiFuture, FfiBytes, FfiJson},
    handle_cache_request,
    plugin::{
        PluginHostApi,
        host::LogLevel,
        protocol::{AsyncHostRequest, AsyncHostResponse, HostRequest, HostResponse},
    },
};

use super::{TwilightHost, config, fs, ipc};

pub struct PluginHost {
    pub plugin_name: String,
    pub discord: TwilightHost,
}

impl PluginHostApi for PluginHost {
    fn log(&self, level: LogLevel, msg: RStr<'_>) {
        let plugin = self.plugin_name.as_str();
        let message = msg.as_str();
        match level {
            LogLevel::Trace => tracing::trace!(target: "alterbot::plugin", "[{plugin}] {message}"),
            LogLevel::Debug => tracing::debug!(target: "alterbot::plugin", "[{plugin}] {message}"),
            LogLevel::Info => tracing::info!(target: "alterbot::plugin", "[{plugin}] {message}"),
            LogLevel::Warn => tracing::warn!(target: "alterbot::plugin", "[{plugin}] {message}"),
            LogLevel::Error => tracing::error!(target: "alterbot::plugin", "[{plugin}] {message}"),
        }
    }

    fn call(&self, payload: FfiBytes) -> RResult<FfiBytes, RString> {
        let req = match FfiJson::<HostRequest>::from(payload).decode() {
            Ok(req) => req,
            Err(e) => return RResult::RErr(format!("Invalid host request: {e}").into()),
        };

        let resp = match req {
            HostRequest::Fs(fs_req) => match fs::handle(&self.plugin_name, &fs_req) {
                Ok(res) => HostResponse::Fs(res),
                Err(e) => return RResult::RErr(e.into()),
            },
            HostRequest::Ipc(ipc_req) => match ipc::handle(&self.plugin_name, &ipc_req) {
                Ok(res) => HostResponse::Ipc(res),
                Err(e) => return RResult::RErr(e.into()),
            },
            HostRequest::Config(config_req) => {
                match config::handle(&self.plugin_name, &config_req) {
                    Ok(res) => HostResponse::Config(res),
                    Err(e) => return RResult::RErr(e.into()),
                }
            }
            HostRequest::Cache(cache_req) => {
                match handle_cache_request!(crate::context::cache(), cache_req) {
                    Ok(res) => HostResponse::Cache(res),
                    Err(e) => return RResult::RErr(e.into()),
                }
            }
            HostRequest::Unsupported => {
                return RResult::RErr("Unsupported host operation".into());
            }
        };

        match FfiJson::new(&resp) {
            Ok(json) => RResult::ROk(json.into_bytes()),
            Err(e) => RResult::RErr(format!("Failed to serialise host response: {e}").into()),
        }
    }

    fn call_async(&self, payload: FfiBytes) -> AbiFuture<RResult<FfiBytes, RString>> {
        let discord = self.discord.clone();
        let plugin_name = self.plugin_name.clone();

        self.discord.run(async move {
            let req = FfiJson::<AsyncHostRequest>::from(payload)
                .decode()
                .map_err(|e| RString::from(format!("Invalid async host request: {e}")))?;

            let resp = match req {
                AsyncHostRequest::Discord(discord_req) => {
                    AsyncHostResponse::Discord(discord.handle_discord(discord_req).await?)
                }
                AsyncHostRequest::Ipc(ipc_req) => {
                    AsyncHostResponse::Ipc(ipc::handle_async(&plugin_name, ipc_req).await?)
                }
                AsyncHostRequest::Unsupported => {
                    return Err(RString::from("Unsupported async host operation"));
                }
            };

            FfiJson::new(&resp)
                .map(FfiJson::into_bytes)
                .map_err(|e| RString::from(format!("Failed to serialise async host response: {e}")))
        })
    }
}
