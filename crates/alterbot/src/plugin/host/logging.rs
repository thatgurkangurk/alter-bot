use abi_stable::std_types::RStr;
use alterbot_ext::plugin::{PluginHostApi, host::LogLevel};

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
