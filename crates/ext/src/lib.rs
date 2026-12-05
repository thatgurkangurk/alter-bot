#![allow(non_local_definitions)]

pub mod abi;
pub mod discord;
pub mod plugin;
pub mod util;

pub use twilight_model;

pub trait Guest: Send + Sync + 'static {
    fn name() -> String;

    fn depends_on() -> Vec<String> {
        Vec::new()
    }

    fn commands() -> Vec<crate::plugin::types::PluginCommand> {
        Vec::new()
    }

    fn init() -> impl std::future::Future<Output = Result<(), String>> + Send {
        async { Ok(()) }
    }

    fn handle_event(
        _event: crate::plugin::types::BotEvent,
    ) -> impl std::future::Future<Output = Result<(), String>> + Send {
        async { Ok(()) }
    }
}

#[macro_export]
macro_rules! export {
    ($plugin:ty) => {
        static __ALTERBOT_RT: std::sync::OnceLock<$crate::abi::TokioRuntime> =
            std::sync::OnceLock::new();

        fn __alterbot_rt() -> &'static $crate::abi::TokioRuntime {
            __ALTERBOT_RT.get_or_init(|| {
                $crate::abi::TokioBuilder::new_multi_thread()
                    .enable_all()
                    .build()
                    .expect("failed to build plugin Tokio runtime")
            })
        }

        extern "C" fn __alterbot_name() -> $crate::abi::FfiString {
            <$plugin as $crate::Guest>::name().into()
        }

        extern "C" fn __alterbot_depends_on() -> $crate::abi::FfiVec<$crate::abi::FfiString> {
            <$plugin as $crate::Guest>::depends_on()
                .into_iter()
                .map(Into::into)
                .collect()
        }

        extern "C" fn __alterbot_init(
            host: $crate::abi::HostContext,
        ) -> $crate::abi::AbiFuture<$crate::abi::FfiResult<(), $crate::abi::FfiString>> {
            let _ = $crate::abi::HOST.set(host);
            let handle = __alterbot_rt().spawn(<$plugin as $crate::Guest>::init());
            $crate::abi::AbiFuture::new(async move {
                match handle.await {
                    Ok(Ok(())) => $crate::abi::FfiResult::ROk(()),
                    Ok(Err(e)) => $crate::abi::FfiResult::RErr(e.into()),
                    Err(e) => {
                        $crate::abi::FfiResult::RErr(format!("plugin init panicked: {e}").into())
                    }
                }
            })
        }

        extern "C" fn __alterbot_handle_event(
            event: $crate::plugin::types::BotEvent,
        ) -> $crate::abi::AbiFuture<$crate::abi::FfiResult<(), $crate::abi::FfiString>> {
            let handle = __alterbot_rt().spawn(<$plugin as $crate::Guest>::handle_event(event));
            $crate::abi::AbiFuture::new(async move {
                match handle.await {
                    Ok(Ok(())) => $crate::abi::FfiResult::ROk(()),
                    Ok(Err(e)) => $crate::abi::FfiResult::RErr(e.into()),
                    Err(e) => {
                        $crate::abi::FfiResult::RErr(format!("plugin event panicked: {e}").into())
                    }
                }
            })
        }

        extern "C" fn __alterbot_commands()
        -> $crate::abi::FfiVec<$crate::plugin::types::FfiCommandDef> {
            <$plugin as $crate::Guest>::commands()
                .into_iter()
                .filter_map(|cmd| match cmd.into_ffi() {
                    Ok(def) => Some(def),
                    Err(e) => {
                        $crate::plugin::host::log(
                            $crate::plugin::host::LogLevel::Error,
                            &format!("Failed to serialize plugin command: {e}"),
                        );
                        None
                    }
                })
                .collect()
        }

        extern "C" fn __alterbot_run_command(
            name: $crate::abi::FfiStr<'_>,
            interaction: $crate::abi::FfiBytes,
            data: $crate::abi::FfiBytes,
        ) -> $crate::abi::AbiFuture<$crate::abi::FfiResult<(), $crate::abi::FfiString>> {
            let cmd_name = name.to_string();
            let handle = __alterbot_rt().spawn(async move {
                let cmd = <$plugin as $crate::Guest>::commands()
                    .into_iter()
                    .find(|c| c.name == cmd_name)
                    .ok_or_else(|| format!("Unknown command: {cmd_name}"))?;

                let interaction = $crate::abi::FfiJson::from(interaction)
                    .decode()
                    .map_err(|e| format!("Failed to decode InteractionCreate: {e}"))?;
                let data = $crate::abi::FfiJson::from(data)
                    .decode()
                    .map_err(|e| format!("Failed to decode CommandData: {e}"))?;

                (cmd.run)(interaction, data).await
            });

            $crate::abi::AbiFuture::new(async move {
                match handle.await {
                    Ok(Ok(())) => $crate::abi::FfiResult::ROk(()),
                    Ok(Err(e)) => $crate::abi::FfiResult::RErr(e.into()),
                    Err(e) => {
                        $crate::abi::FfiResult::RErr(format!("plugin command panicked: {e}").into())
                    }
                }
            })
        }

        extern "C" fn __alterbot_autocomplete(
            name: $crate::abi::FfiStr<'_>,
            interaction: $crate::abi::FfiBytes,
            data: $crate::abi::FfiBytes,
        ) -> $crate::abi::AbiFuture<$crate::abi::FfiResult<(), $crate::abi::FfiString>> {
            let cmd_name = name.to_string();
            let handle = __alterbot_rt().spawn(async move {
                let cmd = <$plugin as $crate::Guest>::commands()
                    .into_iter()
                    .find(|c| c.name == cmd_name)
                    .ok_or_else(|| format!("Unknown command: {cmd_name}"))?;

                let Some(ac_fn) = cmd.autocomplete else {
                    return Ok(());
                };

                let interaction = $crate::abi::FfiJson::from(interaction)
                    .decode()
                    .map_err(|e| format!("Failed to decode InteractionCreate: {e}"))?;
                let data = $crate::abi::FfiJson::from(data)
                    .decode()
                    .map_err(|e| format!("Failed to decode CommandData: {e}"))?;

                ac_fn(interaction, data).await
            });

            $crate::abi::AbiFuture::new(async move {
                match handle.await {
                    Ok(Ok(())) => $crate::abi::FfiResult::ROk(()),
                    Ok(Err(e)) => $crate::abi::FfiResult::RErr(e.into()),
                    Err(e) => $crate::abi::FfiResult::RErr(
                        format!("plugin autocomplete panicked: {e}").into(),
                    ),
                }
            })
        }

        pub extern "C" fn __alterbot_instantiate_root_module() -> $crate::abi::FfiResult<
            $crate::abi::FfiPrefixRef<$crate::abi::FfiErasedPrefix>,
            $crate::abi::FfiRootModuleError,
        > {
            use $crate::abi::PrefixTypeTrait;
            let module = $crate::abi::PluginModule {
                name: __alterbot_name,
                depends_on: __alterbot_depends_on,
                init: __alterbot_init,
                handle_event: __alterbot_handle_event,
                commands: __alterbot_commands,
                run_command: __alterbot_run_command,
                autocomplete: __alterbot_autocomplete,
            }
            .leak_into_prefix();
            $crate::abi::FfiResult::ROk($crate::abi::erase_plugin_module(module))
        }

        #[unsafe(export_name = "_1as_0lib_1header_0root_bmodule_bloader")]
        pub static LIB_HEADER: $crate::abi::FfiLibHeader =
            $crate::abi::make_lib_header(__alterbot_instantiate_root_module);
    };
}
