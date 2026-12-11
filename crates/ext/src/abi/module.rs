#![allow(clippy::must_use_candidate)]

use std::future::Future;

use alterbot_abi::{self, AbiBytesFuture, AbiUnitFuture, FfiBytes, FfiBytesResult, FfiUnitResult};
use stabby::{
    result::Result as StabbyResult, string::String as StabbyString, vec::Vec as StabbyVec,
};

pub use alterbot_abi::as_byte_slice;

pub fn into_unit_result(res: Result<(), String>) -> FfiUnitResult {
    match res {
        Ok(()) => StabbyResult::Ok(()),
        Err(err) => StabbyResult::Err(StabbyString::from(err)),
    }
}

pub fn into_bytes_result(res: Result<Vec<u8>, String>) -> FfiBytesResult {
    match res {
        Ok(bytes) => StabbyResult::Ok(FfiBytes::from(bytes)),
        Err(err) => StabbyResult::Err(StabbyString::from(err)),
    }
}

pub fn unit_future<F>(fut: F) -> AbiUnitFuture
where
    F: Future<Output = Result<(), String>> + Send + Sync + 'static,
{
    AbiUnitFuture::new(async move { into_unit_result(fut.await) })
}

pub fn bytes_future<F>(fut: F) -> AbiBytesFuture
where
    F: Future<Output = Result<Vec<u8>, String>> + Send + Sync + 'static,
{
    AbiBytesFuture::new(async move { into_bytes_result(fut.await) })
}

pub fn strings_to_stabby(items: Vec<String>) -> StabbyVec<StabbyString> {
    let mut out = StabbyVec::with_capacity(items.len());
    for item in items {
        out.push(StabbyString::from(item));
    }
    out
}

pub fn bytes_vec_to_stabby(items: Vec<Vec<u8>>) -> StabbyVec<FfiBytes> {
    let mut out = StabbyVec::with_capacity(items.len());
    for item in items {
        out.push(FfiBytes::from(item));
    }
    out
}

pub fn stabby_string_to_std(s: StabbyString) -> String {
    String::from(s)
}

pub fn ffi_bytes_to_vec(bytes: FfiBytes) -> Vec<u8> {
    Vec::from(bytes)
}

pub fn byte_slice_ref(bytes: &FfiBytes) -> &[u8] {
    as_byte_slice(bytes).as_slice()
}
