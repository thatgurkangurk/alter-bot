use alterconfig::Config;
use serde::{Deserialize, Serialize};

use super::{HostRequest, HostResponse, SyncHostCall};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", content = "data")]
pub enum ConfigRequest {
    Get,
    #[serde(other)]
    Unsupported,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", content = "data")]
pub enum ConfigResponse {
    Get(Config),
    #[serde(other)]
    Unsupported,
}

pub struct GetConfig;

impl SyncHostCall for GetConfig {
    type Response = Config;

    fn into_request(self) -> HostRequest {
        HostRequest::Config(ConfigRequest::Get)
    }

    fn from_response(resp: HostResponse) -> Result<Self::Response, String> {
        match resp {
            HostResponse::Config(ConfigResponse::Get(cfg)) => Ok(cfg),
            _ => Err("unexpected host response for GetConfig".to_string()),
        }
    }
}
