use stabby::{
    self, result::Result as StabbyResult, slice::Slice as StabbySlice,
    string::String as StabbyString, vec::Vec as StabbyVec,
};

use crate::{
    host::HostContext,
    types::{AbiBytesFuture, AbiUnitFuture, FfiBytes},
};

#[stabby::stabby]
#[derive(Clone, Copy)]
pub struct PluginModule {
    pub name: extern "C" fn() -> StabbyString,
    pub depends_on: extern "C" fn() -> StabbyVec<StabbyString>,
    pub init: extern "C" fn(host: HostContext) -> AbiUnitFuture,
    pub handle_event: extern "C" fn(event_bytes: FfiBytes) -> AbiUnitFuture,
    pub commands: extern "C" fn() -> StabbyVec<FfiBytes>,
    pub run_command:
        extern "C" fn(name: StabbyString, interaction: FfiBytes, data: FfiBytes) -> AbiUnitFuture,
    pub autocomplete:
        extern "C" fn(name: StabbyString, interaction: FfiBytes, data: FfiBytes) -> AbiUnitFuture,
    pub handle_http: extern "C" fn(payload: FfiBytes) -> AbiBytesFuture,
    pub unload: extern "C" fn() -> AbiUnitFuture,
}

pub type PluginModuleConstructor = extern "C" fn() -> StabbyResult<PluginModule, StabbyString>;

#[cfg(feature = "libloading")]
pub mod loader {
    use std::ffi::CStr;

    use ::libloading::{Library, Symbol};

    use super::PluginModuleConstructor;

    #[allow(unsafe_code, clippy::missing_safety_doc)]
    pub unsafe fn load_module_constructor<'lib>(
        lib: &'lib Library,
        symbol: &CStr,
    ) -> Result<Symbol<'lib, PluginModuleConstructor>, String> {
        unsafe { lib.get::<PluginModuleConstructor>(symbol.to_bytes()) }
            .map_err(|err| format!("failed to load symbol `{symbol:?}`: {err}"))
    }
}

#[must_use]
pub fn as_byte_slice(bytes: &FfiBytes) -> StabbySlice<'_, u8> {
    bytes.0.as_slice().into()
}
