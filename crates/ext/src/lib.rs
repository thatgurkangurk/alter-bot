#![allow(non_local_definitions)]

#[doc(hidden)]
pub mod abi;
pub mod discord;
pub mod plugin;
pub mod util;

pub use abi::FfiJson;
pub use twilight_model;

use plugin::types::BotEvent;
use std::future::Future;

pub trait Guest: Send + Sync + 'static {
    fn name() -> String;

    fn depends_on() -> Vec<String> {
        vec![]
    }

    fn init() -> impl Future<Output = Result<(), String>> + Send {
        async { Ok(()) }
    }

    fn handle_event(event: BotEvent) -> impl Future<Output = Result<(), String>> + Send;
}

#[macro_export]
macro_rules! export {
    ($plugin_ty:ty) => {
        static PLUGIN_RT: std::sync::OnceLock<$crate::abi::TokioRuntime> =
            std::sync::OnceLock::new();

        fn runtime() -> &'static $crate::abi::TokioRuntime {
            PLUGIN_RT.get_or_init(|| {
                $crate::abi::TokioBuilder::new_multi_thread()
                    .worker_threads(2)
                    .enable_all()
                    .build()
                    .expect("Failed to start plugin Tokio runtime")
            })
        }

        extern "C" fn _name() -> $crate::abi::FfiString {
            <$plugin_ty as $crate::Guest>::name().into()
        }

        extern "C" fn _depends_on() -> $crate::abi::FfiVec<$crate::abi::FfiString> {
            <$plugin_ty as $crate::Guest>::depends_on()
                .into_iter()
                .map(Into::into)
                .collect()
        }

        extern "C" fn _init(
            host: $crate::abi::HostContext,
        ) -> $crate::abi::AbiFuture<$crate::abi::FfiResult<(), $crate::abi::FfiString>> {
            let _ = $crate::abi::HOST.set(host);
            let handle = runtime().spawn(<$plugin_ty as $crate::Guest>::init());
            $crate::abi::AbiFuture::new(async move {
                match handle.await {
                    Ok(Ok(())) => $crate::abi::FfiResult::ROk(()),
                    Ok(Err(e)) => $crate::abi::FfiResult::RErr(e.into()),
                    Err(join_err) => $crate::abi::FfiResult::RErr(
                        format!("plugin init panicked: {join_err}").into(),
                    ),
                }
            })
        }

        extern "C" fn _handle_event(
            event: $crate::plugin::types::BotEvent,
        ) -> $crate::abi::AbiFuture<$crate::abi::FfiResult<(), $crate::abi::FfiString>> {
            let handle = runtime().spawn(<$plugin_ty as $crate::Guest>::handle_event(event));
            $crate::abi::AbiFuture::new(async move {
                match handle.await {
                    Ok(Ok(())) => $crate::abi::FfiResult::ROk(()),
                    Ok(Err(e)) => $crate::abi::FfiResult::RErr(e.into()),
                    Err(join_err) => $crate::abi::FfiResult::RErr(
                        format!("plugin handle_event panicked: {join_err}").into(),
                    ),
                }
            })
        }

        extern "C" fn _instantiate_root_module() -> $crate::abi::FfiResult<
            $crate::abi::FfiPrefixRef<$crate::abi::FfiErasedPrefix>,
            $crate::abi::FfiRootModuleError,
        > {
            use $crate::abi::PrefixTypeTrait;
            let module = $crate::abi::PluginModule {
                name: _name,
                depends_on: _depends_on,
                init: _init,
                handle_event: _handle_event,
            }
            .leak_into_prefix();
            $crate::abi::FfiResult::ROk($crate::abi::erase_plugin_module(module))
        }

        #[unsafe(no_mangle)]
        pub static _1as_0lib_1header_0root_bmodule_bloader: $crate::abi::FfiLibHeader =
            $crate::abi::make_lib_header(_instantiate_root_module);
    };
}
