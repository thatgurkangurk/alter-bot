use std::{fmt::Display, str::FromStr};

use abi_stable::std_types::{RResult, RString};
use alterbot_ext::abi::{FfiBytes, FfiJson};
use serde::Serialize;
use twilight_model::id::Id;

pub(super) fn parse_id<T>(raw: &str, kind: &str) -> Result<Id<T>, RString> {
    u64::from_str(raw)
        .map(Id::new)
        .map_err(|_| RString::from(format!("Invalid {kind} ID: {raw}")))
}

pub(super) fn err_str(e: impl Display) -> RString {
    RString::from(e.to_string())
}

pub(super) fn encode_model<T: Serialize>(value: &T) -> Result<FfiBytes, RString> {
    FfiJson::new(value)
        .map(FfiJson::into_bytes)
        .map_err(err_str)
}

pub(super) fn into_rresult<T>(res: Result<T, RString>) -> RResult<T, RString> {
    match res {
        Ok(v) => RResult::ROk(v),
        Err(e) => RResult::RErr(e),
    }
}
