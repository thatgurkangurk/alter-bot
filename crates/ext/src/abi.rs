use crate::plugin::{
    PluginHostApi_TO,
    protocol::{AsyncHostCall, AsyncHostResponse, HostResponse, SyncHostCall},
    types::{BotEvent, FfiCommandDef},
};
use abi_stable::{
    StableAbi,
    library::{CheckTypeLayout, LibHeader, RootModule, RootModuleError},
    marker_type::ErasedPrefix,
    prefix_type::PrefixRef,
    sabi_types::VersionStrings,
    std_types::{RArc, RResult, RStr, RString, RVec},
};
use async_ffi::{FfiFuture, FutureExt};
use serde::{Serialize, de::DeserializeOwned};
use std::{
    future::Future,
    marker::PhantomData,
    pin::Pin,
    sync::OnceLock,
    task::{Context, Poll},
};

#[repr(transparent)]
#[derive(StableAbi, Clone, Debug)]
pub struct FfiBytes(pub RVec<u8>);

#[repr(transparent)]
pub struct FfiJson<T> {
    inner: FfiBytes,
    _marker: PhantomData<fn() -> T>,
}

impl<T: Serialize> FfiJson<T> {
    pub fn new(value: &T) -> Result<Self, serde_json::Error> {
        Ok(Self {
            inner: FfiBytes(serde_json::to_vec(value)?.into()),
            _marker: PhantomData,
        })
    }
}

impl<T: DeserializeOwned> FfiJson<T> {
    pub fn decode(&self) -> Result<T, serde_json::Error> {
        serde_json::from_slice(&self.inner.0)
    }
}

impl<T> FfiJson<T> {
    pub fn as_bytes(&self) -> &[u8] {
        &self.inner.0
    }

    pub fn from_raw_bytes(bytes: impl Into<RVec<u8>>) -> Self {
        Self {
            inner: FfiBytes(bytes.into()),
            _marker: PhantomData,
        }
    }

    pub fn into_bytes(self) -> FfiBytes {
        self.inner
    }
}

impl<T> From<FfiBytes> for FfiJson<T> {
    fn from(inner: FfiBytes) -> Self {
        Self {
            inner,
            _marker: PhantomData,
        }
    }
}

impl<T> From<FfiJson<T>> for FfiBytes {
    fn from(json: FfiJson<T>) -> Self {
        json.inner
    }
}

#[repr(transparent)]
#[derive(StableAbi)]
pub struct AbiFuture<T>(#[sabi(unsafe_opaque_field)] pub FfiFuture<T>);

impl<T> AbiFuture<T> {
    pub fn new<F>(fut: F) -> Self
    where
        F: Future<Output = T> + Send + 'static,
    {
        Self(fut.into_ffi())
    }
}

impl<T> Future for AbiFuture<T> {
    type Output = T;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        Pin::new(&mut self.0).poll(cx)
    }
}

pub type PluginHandle = PluginHostApi_TO<RArc<()>>;

#[repr(C)]
#[derive(StableAbi)]
pub struct HostContext {
    pub plugin: PluginHandle,
}

pub static HOST: OnceLock<HostContext> = OnceLock::new();

pub fn plugin() -> &'static PluginHandle {
    &HOST.get().expect("alterbot plugin not initialized").plugin
}

pub(crate) fn call_host<C: SyncHostCall>(call: C) -> Result<C::Response, String> {
    let payload = FfiJson::new(&call.into_request())
        .map_err(|e| format!("Failed to serialize host request: {e}"))?
        .into_bytes();

    let resp_bytes = match plugin().call(payload) {
        RResult::ROk(bytes) => bytes,
        RResult::RErr(err) => return Err(err.into_string()),
    };

    let resp = FfiJson::<HostResponse>::from(resp_bytes)
        .decode()
        .map_err(|e| format!("Failed to deserialize host response: {e}"))?;

    C::from_response(resp)
}

pub(crate) async fn call_host_async<C: AsyncHostCall>(call: C) -> Result<C::Response, String> {
    let payload = FfiJson::new(&call.into_request())
        .map_err(|e| format!("Failed to serialize async host request: {e}"))?
        .into_bytes();

    let resp_bytes = match plugin().call_async(payload).await {
        RResult::ROk(bytes) => bytes,
        RResult::RErr(err) => return Err(err.into_string()),
    };

    let resp = FfiJson::<AsyncHostResponse>::from(resp_bytes)
        .decode()
        .map_err(|e| format!("Failed to deserialize async host response: {e}"))?;

    C::from_response(resp)
}

#[repr(C)]
#[derive(StableAbi)]
#[sabi(kind(Prefix(prefix_ref = PluginModuleRef)))]
pub struct PluginModule {
    pub name: extern "C" fn() -> RString,
    pub depends_on: extern "C" fn() -> RVec<RString>,
    pub init: extern "C" fn(host: HostContext) -> AbiFuture<RResult<(), RString>>,
    pub handle_event: extern "C" fn(event: BotEvent) -> AbiFuture<RResult<(), RString>>,
    pub commands: extern "C" fn() -> RVec<FfiCommandDef>,
    pub run_command: extern "C" fn(
        name: RStr<'_>,
        interaction: FfiBytes,
        data: FfiBytes,
    ) -> AbiFuture<RResult<(), RString>>,
    pub autocomplete: extern "C" fn(
        name: RStr<'_>,
        interaction: FfiBytes,
        data: FfiBytes,
    ) -> AbiFuture<RResult<(), RString>>,
    #[sabi(last_prefix_field)]
    pub handle_http: extern "C" fn(payload: FfiBytes) -> AbiFuture<RResult<FfiBytes, RString>>,
}

impl RootModule for PluginModuleRef {
    abi_stable::declare_root_module_statics! {PluginModuleRef}
    const BASE_NAME: &'static str = "alterbot_plugin";
    const NAME: &'static str = "alterbot_plugin";
    const VERSION_STRINGS: VersionStrings = abi_stable::package_version_strings!();
}

pub const fn erase_plugin_module(module: PluginModuleRef) -> PrefixRef<ErasedPrefix> {
    unsafe { PrefixRef::<ErasedPrefix>::from_raw::<()>(module.0.to_raw_ptr().cast()) }
}

pub const fn make_lib_header(
    constructor: extern "C" fn() -> RResult<PrefixRef<ErasedPrefix>, RootModuleError>,
) -> LibHeader {
    unsafe { LibHeader::from_constructor::<PluginModuleRef>(constructor, CheckTypeLayout::Yes) }
}

pub use abi_stable::{
    library::{LibHeader as FfiLibHeader, RootModuleError as FfiRootModuleError},
    marker_type::ErasedPrefix as FfiErasedPrefix,
    prefix_type::{PrefixRef as FfiPrefixRef, PrefixTypeTrait},
    std_types::{RResult as FfiResult, RStr as FfiStr, RString as FfiString, RVec as FfiVec},
};
pub use tokio::runtime::{Builder as TokioBuilder, Runtime as TokioRuntime};

#[allow(dead_code)]
type _EnsureTypes = RStr<'static>;
