use std::sync::OnceLock;

use stabby::{self, string::String as StabbyString};

use crate::types::{AbiBytesFuture, FfiBytes, FfiBytesResult, FfiLogLevel};

#[stabby::stabby]
#[derive(Clone)]
pub struct HostContext {
    pub ctx: *const (),
    pub log: extern "C" fn(ctx: *const (), level: FfiLogLevel, msg: StabbyString),
    pub call: extern "C" fn(ctx: *const (), payload: FfiBytes) -> FfiBytesResult,
    pub call_async: extern "C" fn(ctx: *const (), payload: FfiBytes) -> AbiBytesFuture,
    pub drop_ctx: extern "C" fn(ctx: *const ()),
}

// SAFETY: Host callbacks are thread-safe (`Send + Sync`) on the host side.
#[allow(unsafe_code)]
unsafe impl Send for HostContext {}
#[allow(unsafe_code)]
unsafe impl Sync for HostContext {}

impl Drop for HostContext {
    fn drop(&mut self) {
        if !self.ctx.is_null() {
            (self.drop_ctx)(self.ctx);
        }
    }
}

pub static HOST: OnceLock<HostContext> = OnceLock::new();

pub fn host_context() -> &'static HostContext {
    #[allow(clippy::expect_used)]
    HOST.get().expect("alterbot plugin not initialized")
}

pub fn host_log(level: FfiLogLevel, msg: &str) {
    let h = host_context();
    (h.log)(h.ctx, level, StabbyString::from(msg));
}

#[must_use]
pub fn host_call(payload: FfiBytes) -> FfiBytesResult {
    let h = host_context();
    (h.call)(h.ctx, payload)
}

#[must_use]
pub fn host_call_async(payload: FfiBytes) -> AbiBytesFuture {
    let h = host_context();
    (h.call_async)(h.ctx, payload)
}
