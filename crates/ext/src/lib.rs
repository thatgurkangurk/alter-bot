#![allow(non_local_definitions)]

#[doc(hidden)]
pub extern crate self as alterbot;

pub mod abi;
pub mod config;
pub mod discord;
pub mod fs;
pub mod ipc;
pub mod plugin;
#[doc(hidden)]
pub mod tracing_bridge;
pub mod util;

use std::sync::OnceLock;

pub use abi_stable;
use abi_stable::std_types::RStr;
pub use alterbot_macros::{CommandModel, CommandOption, CreateCommand, CreateOption, plugin};
pub use async_ffi;
pub use axum;
#[doc(hidden)]
pub use plugin::{Guest, IntoPluginResult, IntoPluginRouter};
pub use twilight_http;
pub use twilight_interactions;
pub use twilight_model;
use twilight_model::{
    application::interaction::application_command::CommandData,
    gateway::payload::incoming::InteractionCreate,
};
pub use twilight_util;

use crate::{
    abi::{FfiBytes, FfiJson},
    plugin::types::{FfiCommandScope, PluginCommand},
};

pub mod prelude {
    pub use crate::{
        CommandModel, CommandOption, CreateCommand, CreateOption, Guest, axum, export, plugin,
        plugin::types::{BotEventPayload, FfiCommandScope, PluginCommand},
        twilight_interactions::command::{
            AutocompleteValue, CommandModel as _, CommandOption as _, CreateCommand as _,
            CreateOption as _,
        },
        twilight_model::{
            application::{
                command::Command,
                interaction::{
                    InteractionData,
                    application_command::{CommandData, CommandOptionValue},
                },
            },
            channel::message::{
                Embed, MessageFlags,
                component::{ActionRow, Button, ButtonStyle, Component},
            },
            gateway::payload::incoming::InteractionCreate,
            http::interaction::{
                InteractionResponse, InteractionResponseData, InteractionResponseType,
            },
            id::{
                Id,
                marker::{ChannelMarker, GuildMarker, MessageMarker, RoleMarker, UserMarker},
            },
        },
        twilight_util::builder::{
            embed::{EmbedBuilder, EmbedFieldBuilder, EmbedFooterBuilder, ImageSource},
            interaction_response::ChannelMessageBuilder,
        },
    };
}

#[doc(hidden)]
pub fn __alterbot_rt() -> &'static tokio::runtime::Runtime {
    static RT: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    RT.get_or_init(|| {
        let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();

        #[allow(clippy::expect_used)]
        tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("failed to build alterbot plugin Tokio runtime")
    })
}

#[doc(hidden)]
#[must_use]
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
#[must_use]
pub fn __alterbot_str_from_rstr(s: RStr<'_>) -> String {
    s.to_string()
}

#[macro_export]
macro_rules! export {
    ($plugin:ty) => {
        const _: () = {
            extern "C" fn __alterbot_construct() -> $crate::abi::FfiResult<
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
                    handle_http: __alterbot_handle_http,
                    unload: __alterbot_unload,
                }
                .leak_into_prefix();

                $crate::abi::FfiResult::ROk($crate::abi::erase_plugin_module(module))
            }

            #[unsafe(export_name = "_1as_0lib_1header_0root_bmodule_bloader")]
            pub static __ALTERBOT_LIB_HEADER: $crate::abi::FfiLibHeader =
                $crate::abi::make_lib_header(__alterbot_construct);

            extern "C" fn __alterbot_name() -> $crate::abi::FfiString {
                <$plugin as $crate::Guest>::name().into()
            }

            extern "C" fn __alterbot_depends_on() -> $crate::abi::FfiVec<$crate::abi::FfiString> {
                <$plugin as $crate::Guest>::depends_on()
                    .into_iter()
                    .map(Into::into)
                    .collect()
            }

            extern "C" fn __alterbot_commands()
            -> $crate::abi::FfiVec<$crate::plugin::types::FfiCommandDef> {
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
            ) -> $crate::abi::AbiFuture<$crate::abi::FfiResult<(), $crate::abi::FfiString>> {
                let _ = $crate::abi::HOST.set(ctx);
                $crate::tracing_bridge::install(env!("CARGO_CRATE_NAME"));

                $crate::abi::AbiFuture::new(async move {
                    let handle = $crate::__alterbot_rt()
                        .spawn(async move { <$plugin as $crate::Guest>::init().await });

                    let res = match handle.await {
                        Ok(inner) => inner,
                        Err(e) => Err(format!("plugin init panicked: {e}")),
                    };

                    match res {
                        Ok(()) => $crate::abi::FfiResult::ROk(()),
                        Err(e) => $crate::abi::FfiResult::RErr(e.into()),
                    }
                })
            }

            extern "C" fn __alterbot_unload()
            -> $crate::abi::AbiFuture<$crate::abi::FfiResult<(), $crate::abi::FfiString>> {
                $crate::abi::AbiFuture::new(async move {
                    let handle = $crate::__alterbot_rt()
                        .spawn(async move { <$plugin as $crate::Guest>::unload().await });

                    let res = match handle.await {
                        Ok(inner) => inner,
                        Err(e) => Err(format!("plugin unload panicked: {e}")),
                    };

                    match res {
                        Ok(()) => $crate::abi::FfiResult::ROk(()),
                        Err(e) => $crate::abi::FfiResult::RErr(e.into()),
                    }
                })
            }

            extern "C" fn __alterbot_run_command(
                cmd_name: $crate::abi::FfiStr<'_>,
                interaction_bytes: $crate::abi::FfiBytes,
                data_bytes: $crate::abi::FfiBytes,
            ) -> $crate::abi::AbiFuture<$crate::abi::FfiResult<(), $crate::abi::FfiString>> {
                let cmd_name = cmd_name.to_string();

                $crate::abi::AbiFuture::new(async move {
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
                        Ok(()) => $crate::abi::FfiResult::ROk(()),
                        Err(e) => $crate::abi::FfiResult::RErr(e.into()),
                    }
                })
            }

            extern "C" fn __alterbot_autocomplete(
                cmd_name: $crate::abi::FfiStr<'_>,
                interaction_bytes: $crate::abi::FfiBytes,
                data_bytes: $crate::abi::FfiBytes,
            ) -> $crate::abi::AbiFuture<$crate::abi::FfiResult<(), $crate::abi::FfiString>> {
                let cmd_name = cmd_name.to_string();

                $crate::abi::AbiFuture::new(async move {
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
                        Ok(()) => $crate::abi::FfiResult::ROk(()),
                        Err(e) => $crate::abi::FfiResult::RErr(e.into()),
                    }
                })
            }

            extern "C" fn __alterbot_handle_event(
                event: $crate::plugin::types::BotEvent,
            ) -> $crate::abi::AbiFuture<$crate::abi::FfiResult<(), $crate::abi::FfiString>> {
                $crate::abi::AbiFuture::new(async move {
                    let handle = $crate::__alterbot_rt().spawn(async move {
                        let payload = event
                            .decode()
                            .map_err(|e| format!("Failed to decode BotEvent: {e}"))?;

                        if matches!(payload, $crate::plugin::types::BotEventPayload::Unsupported) {
                            return Ok(());
                        }

                        <$plugin as $crate::Guest>::handle_event(payload).await
                    });

                    let res = match handle.await {
                        Ok(inner) => inner,
                        Err(e) => Err(format!("plugin event panicked: {e}")),
                    };

                    match res {
                        Ok(()) => $crate::abi::FfiResult::ROk(()),
                        Err(e) => $crate::abi::FfiResult::RErr(e.into()),
                    }
                })
            }

            extern "C" fn __alterbot_handle_http(
                payload: $crate::abi::FfiBytes,
            ) -> $crate::abi::AbiFuture<
                $crate::abi::FfiResult<$crate::abi::FfiBytes, $crate::abi::FfiString>,
            > {
                $crate::abi::AbiFuture::new(async move {
                    let handle = $crate::__alterbot_rt().spawn(async move {
                        $crate::plugin::handle_guest_http::<$plugin>(payload).await
                    });

                    let res = match handle.await {
                        Ok(inner) => inner,
                        Err(e) => Err($crate::abi::FfiString::from(format!(
                            "plugin http panicked: {e}"
                        ))),
                    };

                    match res {
                        Ok(bytes) => $crate::abi::FfiResult::ROk(bytes),
                        Err(e) => $crate::abi::FfiResult::RErr(e),
                    }
                })
            }
        };
    };
}
