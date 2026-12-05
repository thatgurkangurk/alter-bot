#![allow(non_local_definitions)]

pub mod abi;
pub mod discord;
pub mod plugin;
pub mod util;

pub use abi_stable;
pub use async_ffi;

pub use twilight_model;

use std::sync::OnceLock;

use abi::{FfiBytes, FfiJson};
use abi_stable::std_types::RStr;
use plugin::types::{FfiCommandScope, PluginCommand};
use twilight_model::{
    application::interaction::application_command::CommandData,
    gateway::payload::incoming::InteractionCreate,
};

#[doc(hidden)]
pub fn __alterbot_rt() -> &'static tokio::runtime::Runtime {
    static RT: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    RT.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("failed to build alterbot plugin Tokio runtime")
    })
}

#[doc(hidden)]
pub fn __alterbot_select_command(
    commands: Vec<PluginCommand>,
    name: &str,
    guild_id: Option<u64>,
) -> Option<PluginCommand> {
    let mut global_match = None;

    for cmd in commands {
        if cmd.name != name {
            continue;
        }

        match (guild_id, cmd.scope) {
            (Some(gid), FfiCommandScope::Guild(cmd_gid)) if gid == cmd_gid => {
                return Some(cmd);
            }
            (_, FfiCommandScope::Global) if global_match.is_none() => {
                global_match = Some(cmd);
            }
            _ => {}
        }
    }

    global_match
}

#[doc(hidden)]
pub fn __alterbot_decode_command_args(
    interaction_bytes: FfiBytes,
    data_bytes: FfiBytes,
) -> Result<(InteractionCreate, CommandData), String> {
    let interaction = FfiJson::<InteractionCreate>::from(interaction_bytes)
        .decode()
        .map_err(|e| format!("Failed to decode InteractionCreate: {e}"))?;

    let data = FfiJson::<CommandData>::from(data_bytes)
        .decode()
        .map_err(|e| format!("Failed to decode CommandData: {e}"))?;

    Ok((interaction, data))
}

#[doc(hidden)]
pub fn __alterbot_str_from_rstr(s: RStr<'_>) -> String {
    s.to_string()
}

#[macro_export]
macro_rules! export {
    ($plugin:ty) => {
        #[$crate::abi_stable::export_root_module]
        pub fn __alterbot_root_module() -> $crate::abi::PluginModuleRef {
            use $crate::abi_stable::prefix_type::PrefixTypeTrait;
            $crate::abi::PluginModule {
                name: __alterbot_name,
                depends_on: __alterbot_depends_on,
                commands: __alterbot_commands,
                init: __alterbot_init,
                run_command: __alterbot_run_command,
                autocomplete: __alterbot_autocomplete,
                handle_event: __alterbot_handle_event,
            }
            .leak_into_prefix()
        }

        extern "C" fn __alterbot_name() -> $crate::abi_stable::std_types::RString {
            <$plugin as $crate::Guest>::name().into()
        }

        extern "C" fn __alterbot_depends_on()
        -> $crate::abi_stable::std_types::RVec<$crate::abi_stable::std_types::RString> {
            <$plugin as $crate::Guest>::depends_on()
                .into_iter()
                .map(Into::into)
                .collect()
        }

        extern "C" fn __alterbot_commands()
        -> $crate::abi_stable::std_types::RVec<$crate::plugin::types::FfiCommandDef> {
            <$plugin as $crate::Guest>::commands()
                .into_iter()
                .map(|cmd| {
                    let command = $crate::abi::FfiJson::new(&(cmd.builder)())
                        .expect("failed to encode plugin Command")
                        .into_bytes();

                    $crate::plugin::types::FfiCommandDef {
                        name: cmd.name.into(),
                        scope: cmd.scope,
                        command,
                        has_autocomplete: cmd.autocomplete.is_some(),
                    }
                })
                .collect()
        }

        extern "C" fn __alterbot_init(
            ctx: $crate::abi::HostContext,
        ) -> $crate::abi::AbiFuture<
            $crate::abi_stable::std_types::RResult<(), $crate::abi_stable::std_types::RString>,
        > {
            use $crate::async_ffi::FutureExt;

            $crate::abi::set_host_context(ctx);

            async move {
                let handle = $crate::__alterbot_rt()
                    .spawn(async move { <$plugin as $crate::Guest>::init().await });

                let res = match handle.await {
                    Ok(inner) => inner,
                    Err(e) => Err(format!("plugin init panicked: {e}")),
                };

                match res {
                    Ok(()) => $crate::abi_stable::std_types::RResult::ROk(()),
                    Err(e) => $crate::abi_stable::std_types::RResult::RErr(e.into()),
                }
            }
            .into_ffi()
        }

        extern "C" fn __alterbot_run_command(
            cmd_name: $crate::abi_stable::std_types::RStr<'_>,
            interaction_bytes: $crate::abi::FfiBytes,
            data_bytes: $crate::abi::FfiBytes,
        ) -> $crate::abi::AbiFuture<
            $crate::abi_stable::std_types::RResult<(), $crate::abi_stable::std_types::RString>,
        > {
            use $crate::async_ffi::FutureExt;

            let cmd_name = cmd_name.into_string();

            async move {
                let handle = $crate::__alterbot_rt().spawn(async move {
                    let (interaction, data) =
                        $crate::__alterbot_decode_command_args(interaction_bytes, data_bytes)?;

                    let guild_id = interaction.guild_id.map(|id| id.get());
                    let cmd = $crate::__alterbot_select_command(
                        <$plugin as $crate::Guest>::commands(),
                        &cmd_name,
                        guild_id,
                    )
                    .ok_or_else(|| format!("Unknown command '{cmd_name}'"))?;

                    (cmd.run)(interaction, data).await
                });

                let res = match handle.await {
                    Ok(inner) => inner,
                    Err(e) => Err(format!("plugin command panicked: {e}")),
                };

                match res {
                    Ok(()) => $crate::abi_stable::std_types::RResult::ROk(()),
                    Err(e) => $crate::abi_stable::std_types::RResult::RErr(e.into()),
                }
            }
            .into_ffi()
        }

        extern "C" fn __alterbot_autocomplete(
            cmd_name: $crate::abi_stable::std_types::RStr<'_>,
            interaction_bytes: $crate::abi::FfiBytes,
            data_bytes: $crate::abi::FfiBytes,
        ) -> $crate::abi::AbiFuture<
            $crate::abi_stable::std_types::RResult<(), $crate::abi_stable::std_types::RString>,
        > {
            use $crate::async_ffi::FutureExt;

            let cmd_name = cmd_name.into_string();

            async move {
                let handle = $crate::__alterbot_rt().spawn(async move {
                    let (interaction, data) =
                        $crate::__alterbot_decode_command_args(interaction_bytes, data_bytes)?;

                    let guild_id = interaction.guild_id.map(|id| id.get());
                    let cmd = $crate::__alterbot_select_command(
                        <$plugin as $crate::Guest>::commands(),
                        &cmd_name,
                        guild_id,
                    )
                    .ok_or_else(|| format!("Unknown command '{cmd_name}'"))?;

                    match cmd.autocomplete {
                        Some(autocomplete) => autocomplete(interaction, data).await,
                        None => Ok(()),
                    }
                });

                let res = match handle.await {
                    Ok(inner) => inner,
                    Err(e) => Err(format!("plugin autocomplete panicked: {e}")),
                };

                match res {
                    Ok(()) => $crate::abi_stable::std_types::RResult::ROk(()),
                    Err(e) => $crate::abi_stable::std_types::RResult::RErr(e.into()),
                }
            }
            .into_ffi()
        }

        extern "C" fn __alterbot_handle_event(
            event: $crate::plugin::types::BotEvent,
        ) -> $crate::abi::AbiFuture<
            $crate::abi_stable::std_types::RResult<(), $crate::abi_stable::std_types::RString>,
        > {
            use $crate::async_ffi::FutureExt;

            async move {
                let handle = $crate::__alterbot_rt()
                    .spawn(async move { <$plugin as $crate::Guest>::handle_event(event).await });

                let res = match handle.await {
                    Ok(inner) => inner,
                    Err(e) => Err(format!("plugin event panicked: {e}")),
                };

                match res {
                    Ok(()) => $crate::abi_stable::std_types::RResult::ROk(()),
                    Err(e) => $crate::abi_stable::std_types::RResult::RErr(e.into()),
                }
            }
            .into_ffi()
        }
    };
}
