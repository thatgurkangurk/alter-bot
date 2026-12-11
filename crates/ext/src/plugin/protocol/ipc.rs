use serde::{Deserialize, Serialize};

use super::{
    AsyncHostCall, AsyncHostRequest, AsyncHostResponse, HostRequest, HostResponse, SyncHostCall,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", content = "data")]
pub enum IpcRequest {
    SubscribeBus {
        plugin: String,
        topic: String,
    },
    RegisterRpc {
        plugin: String,
        full_method: String,
    },
    ReplyRpc {
        request_id: u64,
        result: Result<Vec<u8>, String>,
    },
    #[serde(other)]
    Unsupported,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", content = "data")]
pub enum IpcResponse {
    Ack,
    #[serde(other)]
    Unsupported,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", content = "data")]
pub enum IpcAsyncRequest {
    EmitBus {
        topic: String,
        payload: Vec<u8>,
    },
    CallRpc {
        full_method: String,
        payload: Vec<u8>,
    },
    //? long-polls the host for incoming bus events or rpc requests addressed to `plugin`
    Poll {
        plugin: String,
    },
    #[serde(other)]
    Unsupported,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", content = "data")]
pub enum IpcAsyncResponse {
    Ack,
    RpcResult(Vec<u8>),
    DeliverBus {
        topic: String,
        payload: Vec<u8>,
    },
    DeliverRpc {
        request_id: u64,
        method: String,
        payload: Vec<u8>,
    },
    //? returned when the plugin is unloading so the poll loop exits cleanly
    Closed,
    #[serde(other)]
    Unsupported,
}

pub struct SubscribeBus {
    pub plugin: String,
    pub topic: String,
}

impl SyncHostCall for SubscribeBus {
    type Response = ();

    fn into_request(self) -> HostRequest {
        HostRequest::Ipc(IpcRequest::SubscribeBus {
            plugin: self.plugin,
            topic: self.topic,
        })
    }

    fn from_response(resp: HostResponse) -> Result<(), String> {
        match resp {
            HostResponse::Ipc(IpcResponse::Ack) => Ok(()),
            HostResponse::Ipc(IpcResponse::Unsupported) | HostResponse::Unsupported => {
                Err("host does not support ipc bus".into())
            }
            _ => Err("unexpected host response for SubscribeBus".into()),
        }
    }
}

pub struct RegisterRpc {
    pub plugin: String,
    pub full_method: String,
}

impl SyncHostCall for RegisterRpc {
    type Response = ();

    fn into_request(self) -> HostRequest {
        HostRequest::Ipc(IpcRequest::RegisterRpc {
            plugin: self.plugin,
            full_method: self.full_method,
        })
    }

    fn from_response(resp: HostResponse) -> Result<(), String> {
        match resp {
            HostResponse::Ipc(IpcResponse::Ack) => Ok(()),
            HostResponse::Ipc(IpcResponse::Unsupported) | HostResponse::Unsupported => {
                Err("host does not support ipc rpc".into())
            }
            _ => Err("unexpected host response for RegisterRpc".into()),
        }
    }
}

pub struct ReplyRpc {
    pub request_id: u64,
    pub result: Result<Vec<u8>, String>,
}

impl SyncHostCall for ReplyRpc {
    type Response = ();

    fn into_request(self) -> HostRequest {
        HostRequest::Ipc(IpcRequest::ReplyRpc {
            request_id: self.request_id,
            result: self.result,
        })
    }

    fn from_response(resp: HostResponse) -> Result<(), String> {
        match resp {
            HostResponse::Ipc(IpcResponse::Ack) => Ok(()),
            _ => Err("unexpected host response for ReplyRpc".into()),
        }
    }
}

pub struct EmitBus {
    pub topic: String,
    pub payload: Vec<u8>,
}

impl AsyncHostCall for EmitBus {
    type Response = ();

    fn into_request(self) -> AsyncHostRequest {
        AsyncHostRequest::Ipc(IpcAsyncRequest::EmitBus {
            topic: self.topic,
            payload: self.payload,
        })
    }

    fn from_response(resp: AsyncHostResponse) -> Result<(), String> {
        #[allow(clippy::match_wildcard_for_single_variants)]
        match resp {
            AsyncHostResponse::Ipc(IpcAsyncResponse::Ack) => Ok(()),
            AsyncHostResponse::Ipc(IpcAsyncResponse::Unsupported)
            | AsyncHostResponse::Unsupported => Err("host does not support ipc bus".into()),
            _ => Err("unexpected host response for EmitBus".into()),
        }
    }
}

pub struct CallRpc {
    pub full_method: String,
    pub payload: Vec<u8>,
}

impl AsyncHostCall for CallRpc {
    type Response = Vec<u8>;

    fn into_request(self) -> AsyncHostRequest {
        AsyncHostRequest::Ipc(IpcAsyncRequest::CallRpc {
            full_method: self.full_method,
            payload: self.payload,
        })
    }

    fn from_response(resp: AsyncHostResponse) -> Result<Vec<u8>, String> {
        #[allow(clippy::match_wildcard_for_single_variants)]
        match resp {
            AsyncHostResponse::Ipc(IpcAsyncResponse::RpcResult(bytes)) => Ok(bytes),
            AsyncHostResponse::Ipc(IpcAsyncResponse::Unsupported)
            | AsyncHostResponse::Unsupported => Err("host does not support ipc rpc".into()),
            _ => Err("unexpected host response for CallRpc".into()),
        }
    }
}

pub struct PollIpc {
    pub plugin: String,
}

impl AsyncHostCall for PollIpc {
    type Response = IpcAsyncResponse;

    fn into_request(self) -> AsyncHostRequest {
        AsyncHostRequest::Ipc(IpcAsyncRequest::Poll {
            plugin: self.plugin,
        })
    }

    fn from_response(resp: AsyncHostResponse) -> Result<IpcAsyncResponse, String> {
        #[allow(clippy::match_wildcard_for_single_variants)]
        match resp {
            AsyncHostResponse::Ipc(inner) => Ok(inner),
            AsyncHostResponse::Unsupported => Ok(IpcAsyncResponse::Closed),
        }
    }
}
