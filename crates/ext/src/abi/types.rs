use abi_stable::{
    StableAbi,
    std_types::{RString, RVec},
};
use async_ffi::{FfiFuture, FutureExt};
use serde::{Serialize, de::DeserializeOwned};
use std::{
    future::Future,
    marker::PhantomData,
    pin::Pin,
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
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        &self.inner.0
    }

    pub fn from_raw_bytes(bytes: impl Into<RVec<u8>>) -> Self {
        Self {
            inner: FfiBytes(bytes.into()),
            _marker: PhantomData,
        }
    }

    #[must_use]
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

#[repr(u8)]
#[derive(StableAbi, Clone, Copy, Debug)]
pub enum FfiLogLevel {
    Trace = 0,
    Debug = 1,
    Info = 2,
    Warn = 3,
    Error = 4,
}

#[repr(C)]
#[derive(StableAbi, Clone, Debug)]
pub struct FfiLogRecord {
    pub level: FfiLogLevel,
    pub target: RString,
    pub span: RString,
    pub message: RString,
    pub fields: RString,
}
