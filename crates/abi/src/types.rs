use std::{
    future::Future,
    pin::Pin,
    task::{Context, Poll},
};

use stabby::{
    self, future::DynFuture, result::Result as StabbyResult, string::String as StabbyString,
    vec::Vec as StabbyVec,
};

#[stabby::stabby]
#[derive(Clone, Debug)]
pub struct FfiBytes(pub StabbyVec<u8>);

impl From<Vec<u8>> for FfiBytes {
    fn from(bytes: Vec<u8>) -> Self {
        Self(bytes.as_slice().into())
    }
}

impl From<&[u8]> for FfiBytes {
    fn from(bytes: &[u8]) -> Self {
        Self(bytes.into())
    }
}

impl From<FfiBytes> for Vec<u8> {
    fn from(bytes: FfiBytes) -> Self {
        bytes.0.as_slice().to_vec()
    }
}

pub type FfiBytesResult = StabbyResult<FfiBytes, StabbyString>;
pub type FfiUnitResult = StabbyResult<(), StabbyString>;

#[stabby::stabby]
pub struct AbiBytesFuture(pub DynFuture<'static, FfiBytesResult>);

impl AbiBytesFuture {
    pub fn new<F>(fut: F) -> Self
    where
        F: Future<Output = FfiBytesResult> + Send + Sync + 'static,
    {
        Self(stabby::boxed::Box::new(fut).into())
    }
}

impl Future for AbiBytesFuture {
    type Output = FfiBytesResult;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        Pin::new(&mut self.0).poll(cx)
    }
}

#[stabby::stabby]
pub struct AbiUnitFuture(pub DynFuture<'static, FfiUnitResult>);

impl AbiUnitFuture {
    pub fn new<F>(fut: F) -> Self
    where
        F: Future<Output = FfiUnitResult> + Send + Sync + 'static,
    {
        Self(stabby::boxed::Box::new(fut).into())
    }
}

impl Future for AbiUnitFuture {
    type Output = FfiUnitResult;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        Pin::new(&mut self.0).poll(cx)
    }
}

#[repr(u8)]
#[stabby::stabby]
#[derive(Clone, Copy, Debug)]
pub enum FfiLogLevel {
    Trace = 0,
    Debug = 1,
    Info = 2,
    Warn = 3,
    Error = 4,
}

#[stabby::stabby]
#[derive(Clone, Debug)]
pub struct FfiLogRecord {
    pub level: FfiLogLevel,
    pub target: StabbyString,
    pub span: StabbyString,
    pub message: StabbyString,
    pub fields: StabbyString,
}
