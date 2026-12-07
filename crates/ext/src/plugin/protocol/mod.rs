pub mod config;
pub mod discord;
pub mod fs;

use serde::{Deserialize, Serialize, de::DeserializeOwned};

use crate::plugin::protocol::config::{ConfigRequest, ConfigResponse};

use self::{
    discord::{AsyncDiscordRequest, AsyncDiscordResponse},
    fs::{FsRequest, FsResponse},
};

pub trait SyncHostCall {
    type Response: DeserializeOwned;

    fn into_request(self) -> HostRequest;
    fn from_response(resp: HostResponse) -> Result<Self::Response, String>;
}

pub trait AsyncHostCall {
    type Response: DeserializeOwned;

    fn into_request(self) -> AsyncHostRequest;
    fn from_response(resp: AsyncHostResponse) -> Result<Self::Response, String>;
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "domain", content = "payload")]
pub enum HostRequest {
    Fs(FsRequest),
    Config(ConfigRequest),
    #[serde(other)]
    Unsupported,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "domain", content = "payload")]
pub enum HostResponse {
    Fs(FsResponse),
    Config(ConfigResponse),
    #[serde(other)]
    Unsupported,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "domain", content = "payload")]
pub enum AsyncHostRequest {
    Discord(AsyncDiscordRequest),
    #[serde(other)]
    Unsupported,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "domain", content = "payload")]
pub enum AsyncHostResponse {
    Discord(AsyncDiscordResponse),
    #[serde(other)]
    Unsupported,
}
