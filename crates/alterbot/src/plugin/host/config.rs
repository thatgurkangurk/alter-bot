use alterbot_ext::plugin::protocol::config::{ConfigRequest, ConfigResponse};

pub fn handle(_plugin_name: &str, req: &ConfigRequest) -> Result<ConfigResponse, String> {
    match req {
        ConfigRequest::Get => Ok(ConfigResponse::Get(crate::context::config())),
        ConfigRequest::Unsupported => Err("Unsupported config operation".to_string()),
    }
}
