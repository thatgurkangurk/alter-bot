use super::{
    host::HostContext,
    types::{AbiFuture, FfiBytes},
};
use crate::plugin::types::{BotEvent, FfiCommandDef};
use abi_stable::{
    StableAbi,
    library::{CheckTypeLayout, LibHeader, RootModule, RootModuleError},
    marker_type::ErasedPrefix,
    prefix_type::PrefixRef,
    sabi_types::VersionStrings,
    std_types::{RResult, RStr, RString, RVec},
};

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
