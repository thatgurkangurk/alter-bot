use std::marker::PhantomData;

use alterbot_abi::FfiBytes;
use serde::{Serialize, de::DeserializeOwned};

pub use alterbot_abi::{
    AbiBytesFuture, AbiUnitFuture, FfiBytesResult, FfiLogLevel, FfiLogRecord, FfiUnitResult,
};

#[repr(transparent)]
pub struct FfiJson<T> {
    inner: FfiBytes,
    _marker: PhantomData<fn() -> T>,
}

impl<T: Serialize> FfiJson<T> {
    pub fn new(value: &T) -> Result<Self, serde_json::Error> {
        let bytes = serde_json::to_vec(value)?;
        Ok(Self {
            inner: FfiBytes::from(bytes),
            _marker: PhantomData,
        })
    }
}

impl<T: DeserializeOwned> FfiJson<T> {
    pub fn decode(&self) -> Result<T, serde_json::Error> {
        serde_json::from_slice(self.inner.0.as_slice())
    }
}

impl<T> FfiJson<T> {
    #[must_use]
    pub const fn as_bytes(&self) -> &[u8] {
        self.inner.0.as_slice()
    }

    #[must_use]
    pub fn from_raw_bytes(bytes: Vec<u8>) -> Self {
        Self {
            inner: FfiBytes::from(bytes),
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
