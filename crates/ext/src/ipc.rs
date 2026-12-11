use std::{
    collections::HashMap,
    future::Future,
    pin::Pin,
    sync::{
        OnceLock, RwLock,
        atomic::{AtomicBool, Ordering},
    },
};

use serde::{Serialize, de::DeserializeOwned};

use crate::{
    IntoPluginResult,
    abi::{call_host, call_host_async},
    plugin::protocol::ipc::{
        CallRpc, EmitBus, IpcAsyncResponse, PollIpc, RegisterRpc, ReplyRpc, SubscribeBus,
    },
};

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

type BusHandler = Box<dyn Fn(Vec<u8>) -> BoxFuture<'static, Result<(), String>> + Send + Sync>;
type RpcHandler = Box<dyn Fn(Vec<u8>) -> BoxFuture<'static, Result<Vec<u8>, String>> + Send + Sync>;

struct LocalIpcRegistry {
    plugin_name: RwLock<String>,
    worker_started: AtomicBool,
    bus_handlers: RwLock<HashMap<String, Vec<BusHandler>>>,
    rpc_handlers: RwLock<HashMap<String, RpcHandler>>,
}

static REGISTRY: OnceLock<LocalIpcRegistry> = OnceLock::new();

fn registry() -> &'static LocalIpcRegistry {
    REGISTRY.get_or_init(|| LocalIpcRegistry {
        plugin_name: RwLock::new(String::new()),
        worker_started: AtomicBool::new(false),
        bus_handlers: RwLock::new(HashMap::new()),
        rpc_handlers: RwLock::new(HashMap::new()),
    })
}

#[doc(hidden)]
pub fn init_plugin_ipc(plugin_name: &str) {
    if let Ok(mut name) = registry().plugin_name.write() {
        name.clear();
        name.push_str(plugin_name);
    }
}

//? lazily spawns the background poll loop only if the plugin actually subscribes or registers an rpc method
fn ensure_worker_started() {
    if registry().worker_started.swap(true, Ordering::SeqCst) {
        return;
    }

    let Ok(plugin) = registry().plugin_name.read().map(|n| n.clone()) else {
        return;
    };

    tokio::spawn(async move {
        loop {
            let Ok(msg) = call_host_async(PollIpc {
                plugin: plugin.clone(),
            })
            .await
            else {
                break;
            };

            match msg {
                IpcAsyncResponse::DeliverBus { topic, payload } => {
                    dispatch_bus(&topic, payload).await;
                }
                IpcAsyncResponse::DeliverRpc {
                    request_id,
                    method,
                    payload,
                } => {
                    tokio::spawn(async move {
                        let result = dispatch_rpc(&method, payload).await;
                        let _ = call_host(ReplyRpc { request_id, result });
                    });
                }
                IpcAsyncResponse::Closed | IpcAsyncResponse::Unsupported => break,
                _ => {}
            }
        }
    });
}

async fn dispatch_bus(topic: &str, bytes: Vec<u8>) {
    let count = registry()
        .bus_handlers
        .read()
        .ok()
        .and_then(|map| map.get(topic).map(Vec::len))
        .unwrap_or(0);

    for idx in 0..count {
        //? drop the read guard before awaiting so we don't hold locks across yield points
        let fut = {
            let Ok(map) = registry().bus_handlers.read() else {
                return;
            };
            let Some(list) = map.get(topic) else {
                break;
            };
            let Some(handler) = list.get(idx) else {
                break;
            };
            handler(bytes.clone())
        };

        if let Err(err) = fut.await {
            tracing::error!(topic, error = %err, "bus subscriber failed");
        }
    }
}

async fn dispatch_rpc(method: &str, bytes: Vec<u8>) -> Result<Vec<u8>, String> {
    let fut = {
        let Ok(map) = registry().rpc_handlers.read() else {
            return Err("ipc registry lock poisoned".into());
        };
        let short_name = method.split_once(':').map_or(method, |(_, rest)| rest);
        let Some(handler) = map.get(method).or_else(|| map.get(short_name)) else {
            return Err(format!("unknown rpc method `{method}`"));
        };
        handler(bytes)
    };

    fut.await
}

pub mod bus {
    #[allow(clippy::wildcard_imports)]
    use super::*;

    #[allow(clippy::future_not_send)]
    // emit a typed event to all plugins subscribed to `topic`
    pub async fn emit<T: Serialize>(topic: &str, payload: &T) -> Result<(), String> {
        let bytes = serde_json::to_vec(payload)
            .map_err(|e| format!("failed to serialize bus event `{topic}`: {e}"))?;
        call_host_async(EmitBus {
            topic: topic.to_owned(),
            payload: bytes,
        })
        .await
    }

    // subscribe to a typed event on `topic`
    pub fn subscribe<T, F, Fut, R>(topic: impl Into<String>, handler: F) -> Result<(), String>
    where
        T: DeserializeOwned + Send + 'static,
        F: Fn(T) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = R> + Send + 'static,
        R: IntoPluginResult,
    {
        let topic = topic.into();
        let plugin = registry()
            .plugin_name
            .read()
            .map_err(|_| "ipc registry lock poisoned".to_string())?
            .clone();

        let wrapped: BusHandler =
            Box::new(move |bytes| match serde_json::from_slice::<T>(&bytes) {
                Ok(val) => {
                    let fut = handler(val);
                    Box::pin(async move { fut.await.into_plugin_result() })
                }
                Err(e) => {
                    Box::pin(async move { Err(format!("failed to deserialize bus payload: {e}")) })
                }
            });

        registry()
            .bus_handlers
            .write()
            .map_err(|_| "ipc registry lock poisoned".to_string())?
            .entry(topic.clone())
            .or_default()
            .push(wrapped);

        ensure_worker_started();
        call_host(SubscribeBus { plugin, topic })
    }
}

pub mod rpc {
    #[allow(clippy::wildcard_imports)]
    use super::*;

    // register an rpc method exposed as `<plugin_name>:<method>`
    pub fn register<Req, Resp, F, Fut>(method: impl Into<String>, handler: F) -> Result<(), String>
    where
        Req: DeserializeOwned + Send + 'static,
        Resp: Serialize + Send + 'static,
        F: Fn(Req) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<Resp, String>> + Send + 'static,
    {
        let method = method.into();
        let plugin = registry()
            .plugin_name
            .read()
            .map_err(|_| "ipc registry lock poisoned".to_string())?
            .clone();

        let wrapped: RpcHandler =
            Box::new(move |bytes| match serde_json::from_slice::<Req>(&bytes) {
                Ok(req) => {
                    let fut = handler(req);
                    Box::pin(async move {
                        let resp = fut.await?;
                        serde_json::to_vec(&resp)
                            .map_err(|e| format!("failed to serialize rpc response: {e}"))
                    })
                }
                Err(e) => {
                    Box::pin(async move { Err(format!("failed to deserialize rpc request: {e}")) })
                }
            });

        registry()
            .rpc_handlers
            .write()
            .map_err(|_| "ipc registry lock poisoned".to_string())?
            .insert(method.clone(), wrapped);

        ensure_worker_started();
        let full_method = format!("{plugin}:{method}");
        call_host(RegisterRpc {
            plugin,
            full_method,
        })
    }

    #[allow(clippy::future_not_send)]
    // call a remote plugin method (e.g. "economy:get_balance")
    pub async fn call<Req, Resp>(full_method: &str, request: &Req) -> Result<Resp, String>
    where
        Req: Serialize,
        Resp: DeserializeOwned,
    {
        let payload = serde_json::to_vec(request)
            .map_err(|e| format!("failed to serialize rpc request `{full_method}`: {e}"))?;

        let resp_bytes = call_host_async(CallRpc {
            full_method: full_method.to_owned(),
            payload,
        })
        .await?;

        serde_json::from_slice(&resp_bytes)
            .map_err(|e| format!("failed to deserialize rpc response `{full_method}`: {e}"))
    }
}

pub use rpc::{call, register};
