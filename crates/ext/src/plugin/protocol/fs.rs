use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use super::{HostRequest, HostResponse, SyncHostCall};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", content = "data")]
pub enum FsRequest {
    GetPluginDataDir,
    #[serde(other)]
    Unsupported,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", content = "data")]
pub enum FsResponse {
    PluginDataDir(PathBuf),
    #[serde(other)]
    Unsupported,
}

#[derive(Debug, Clone, Copy)]
pub struct GetPluginDataDir;

impl SyncHostCall for GetPluginDataDir {
    type Response = PathBuf;

    fn into_request(self) -> HostRequest {
        HostRequest::Fs(FsRequest::GetPluginDataDir)
    }

    fn from_response(resp: HostResponse) -> Result<PathBuf, String> {
        match resp {
            HostResponse::Fs(FsResponse::PluginDataDir(path)) => Ok(path),
            HostResponse::Fs(FsResponse::Unsupported) | HostResponse::Unsupported => {
                Err("Host does not support GetPluginDataDir".into())
            }
            _ => Err("Unexpected host response for GetPluginDataDir".into()),
        }
    }
}
