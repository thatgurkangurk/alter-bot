mod host;
mod module;
mod types;

pub use host::{HOST, HostContext, PluginHandle, plugin};
pub(crate) use host::{call_host, call_host_async};
pub use module::{PluginModule, PluginModuleRef, erase_plugin_module, make_lib_header};
pub use types::{AbiFuture, FfiBytes, FfiJson, FfiLogLevel, FfiLogRecord};

pub use abi_stable::{
    library::{LibHeader as FfiLibHeader, RootModuleError as FfiRootModuleError},
    marker_type::ErasedPrefix as FfiErasedPrefix,
    prefix_type::{PrefixRef as FfiPrefixRef, PrefixTypeTrait},
    std_types::{RResult as FfiResult, RStr as FfiStr, RString as FfiString, RVec as FfiVec},
};
pub use tokio::runtime::{Builder as TokioBuilder, Runtime as TokioRuntime};

#[allow(dead_code)]
type _EnsureTypes = abi_stable::std_types::RStr<'static>;
