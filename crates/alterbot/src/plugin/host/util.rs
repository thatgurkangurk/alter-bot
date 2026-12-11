use std::{fmt::Display, str::FromStr};

use alterbot_ext::abi::{FfiBytes, FfiJson};
use serde::Serialize;
use twilight_model::id::Id;

pub(super) fn parse_id<T>(raw: &str, kind: &str) -> Result<Id<T>, String> {
    u64::from_str(raw)
        .map(Id::new)
        .map_err(|_| format!("Invalid {kind} ID: {raw}"))
}

pub(super) fn err_str(e: impl Display) -> String {
    e.to_string()
}

pub(super) fn encode_model<T: Serialize>(value: &T) -> Result<FfiBytes, String> {
    FfiJson::new(value)
        .map(FfiJson::into_bytes)
        .map_err(err_str)
}
