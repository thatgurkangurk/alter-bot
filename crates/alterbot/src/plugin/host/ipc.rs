#![allow(clippy::significant_drop_tightening)]
use std::{
    collections::{HashMap, HashSet},
    sync::{
        Arc, Mutex, OnceLock, RwLock,
        atomic::{AtomicU64, Ordering},
    },
};

use abi_stable::std_types::RString;
use alterbot_ext::plugin::protocol::ipc::{
    IpcAsyncRequest, IpcAsyncResponse, IpcRequest, IpcResponse,
};
use tokio::sync::{mpsc, oneshot};

struct PluginMailbox {
    tx: mpsc::UnboundedSender<IpcAsyncResponse>,
    rx: tokio::sync::Mutex<mpsc::UnboundedReceiver<IpcAsyncResponse>>,
}

impl PluginMailbox {
    fn new() -> Self {
        let (tx, rx) = mpsc::unbounded_channel();
        Self {
            tx,
            rx: tokio::sync::Mutex::new(rx),
        }
    }
}

#[derive(Default)]
struct IpcBroker {
    next_req_id: AtomicU64,
    mailboxes: RwLock<HashMap<String, Arc<PluginMailbox>>>,
    // topic -> set of subscribed plugin names
    subscriptions: RwLock<HashMap<String, HashSet<String>>>,
    // "plugin.method" -> (plugin_name, local_method)
    rpc_routes: RwLock<HashMap<String, (String, String)>>,
    #[allow(clippy::type_complexity)]
    pending_rpcs: Mutex<HashMap<u64, oneshot::Sender<Result<Vec<u8>, String>>>>,
}

static BROKER: OnceLock<IpcBroker> = OnceLock::new();

fn broker() -> &'static IpcBroker {
    BROKER.get_or_init(IpcBroker::default)
}

fn mailbox(plugin: &str) -> Arc<PluginMailbox> {
    if let Ok(map) = broker().mailboxes.read()
        && let Some(mb) = map.get(plugin)
    {
        return Arc::clone(mb);
    }

    #[allow(clippy::expect_used)]
    let mut map = broker().mailboxes.write().expect("ipc mailboxes poisoned");
    Arc::clone(
        map.entry(plugin.to_owned())
            .or_insert_with(|| Arc::new(PluginMailbox::new())),
    )
}

//? clean up all routes & subscriptions when a plugin unloads/reloads so nothing dangles
pub fn unregister_plugin(plugin: &str) {
    if let Ok(mut map) = broker().mailboxes.write()
        && let Some(mb) = map.remove(plugin)
    {
        let _ = mb.tx.send(IpcAsyncResponse::Closed);
    }
    if let Ok(mut subs) = broker().subscriptions.write() {
        for subscribers in subs.values_mut() {
            subscribers.remove(plugin);
        }
    }
    if let Ok(mut routes) = broker().rpc_routes.write() {
        routes.retain(|_, (owner, _)| owner != plugin);
    }
}

pub fn handle(plugin_name: &str, req: &IpcRequest) -> Result<IpcResponse, String> {
    match req {
        IpcRequest::SubscribeBus { topic, .. } => {
            let _ = mailbox(plugin_name);
            broker()
                .subscriptions
                .write()
                .map_err(|_| "ipc broker lock poisoned".to_string())?
                .entry(topic.clone())
                .or_default()
                .insert(plugin_name.to_owned());
            Ok(IpcResponse::Ack)
        }
        IpcRequest::RegisterRpc { full_method, .. } => {
            let _ = mailbox(plugin_name);
            let local_method = full_method
                .strip_prefix(&format!("{plugin_name}."))
                .unwrap_or(full_method)
                .to_owned();

            broker()
                .rpc_routes
                .write()
                .map_err(|_| "ipc broker lock poisoned".to_string())?
                .insert(full_method.clone(), (plugin_name.to_owned(), local_method));
            Ok(IpcResponse::Ack)
        }
        IpcRequest::ReplyRpc { request_id, result } => {
            if let Ok(mut pending) = broker().pending_rpcs.lock()
                && let Some(tx) = pending.remove(request_id)
            {
                let _ = tx.send(result.clone());
            }
            Ok(IpcResponse::Ack)
        }
        IpcRequest::Unsupported => Ok(IpcResponse::Unsupported),
    }
}

pub async fn handle_async(
    plugin_name: &str,
    req: IpcAsyncRequest,
) -> Result<IpcAsyncResponse, RString> {
    match req {
        IpcAsyncRequest::EmitBus { topic, payload } => {
            let targets: Vec<Arc<PluginMailbox>> = {
                let subs = broker()
                    .subscriptions
                    .read()
                    .map_err(|_| RString::from("ipc broker lock poisoned"))?;
                let Some(plugins) = subs.get(&topic) else {
                    return Ok(IpcAsyncResponse::Ack);
                };
                let mailboxes = broker()
                    .mailboxes
                    .read()
                    .map_err(|_| RString::from("ipc broker lock poisoned"))?;
                plugins
                    .iter()
                    .filter_map(|p| mailboxes.get(p).cloned())
                    .collect()
            };

            for mb in targets {
                let _ = mb.tx.send(IpcAsyncResponse::DeliverBus {
                    topic: topic.clone(),
                    payload: payload.clone(),
                });
            }

            Ok(IpcAsyncResponse::Ack)
        }
        IpcAsyncRequest::CallRpc {
            full_method,
            payload,
        } => {
            let (mb, local_method) = {
                let routes = broker()
                    .rpc_routes
                    .read()
                    .map_err(|_| RString::from("ipc broker lock poisoned"))?;
                let Some((target_plugin, local_method)) = routes.get(&full_method).cloned() else {
                    return Err(RString::from(format!(
                        "no rpc handler registered for `{full_method}`"
                    )));
                };
                let mailboxes = broker()
                    .mailboxes
                    .read()
                    .map_err(|_| RString::from("ipc broker lock poisoned"))?;
                let Some(mb) = mailboxes.get(&target_plugin).cloned() else {
                    return Err(RString::from(format!(
                        "plugin `{target_plugin}` is not currently loaded"
                    )));
                };
                (mb, local_method)
            };

            let request_id = broker().next_req_id.fetch_add(1, Ordering::Relaxed);
            let (tx, rx) = oneshot::channel();

            broker()
                .pending_rpcs
                .lock()
                .map_err(|_| RString::from("ipc broker lock poisoned"))?
                .insert(request_id, tx);

            if mb
                .tx
                .send(IpcAsyncResponse::DeliverRpc {
                    request_id,
                    method: local_method,
                    payload,
                })
                .is_err()
            {
                if let Ok(mut pending) = broker().pending_rpcs.lock() {
                    pending.remove(&request_id);
                }
                return Err(RString::from(format!(
                    "target plugin for `{full_method}` disconnected"
                )));
            }

            let bytes = rx
                .await
                .map_err(|_| RString::from(format!("rpc call `{full_method}` cancelled")))?
                .map_err(RString::from)?;

            Ok(IpcAsyncResponse::RpcResult(bytes))
        }
        IpcAsyncRequest::Poll { .. } => {
            //? always use the host-authenticated `plugin_name` so a plugin can't drain another plugin's mailbox
            let mb = mailbox(plugin_name);
            let mut rx = mb.rx.lock().await;
            Ok(rx.recv().await.unwrap_or(IpcAsyncResponse::Closed))
        }
        IpcAsyncRequest::Unsupported => Ok(IpcAsyncResponse::Unsupported),
    }
}
