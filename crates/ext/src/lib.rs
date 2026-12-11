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

pub use alterbot_abi;
pub use alterbot_macros::{CommandModel, CommandOption, CreateCommand, CreateOption, plugin};
pub use axum;
#[doc(hidden)]
pub use plugin::{Guest, IntoPluginResult, IntoPluginRouter};
pub use serde;
pub use serde_json;
pub use stabby;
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

#[macro_export]
macro_rules! export {
    ($plugin:ty) => {
        const _: () = {
            #[unsafe(export_name = "alterbot_plugin_constructor")]
            pub extern "C" fn __alterbot_construct() -> $crate::stabby::result::Result<
                $crate::alterbot_abi::PluginModule,
                $crate::stabby::string::String,
            > {
                $crate::stabby::result::Result::Ok($crate::alterbot_abi::PluginModule {
                    name: __alterbot_name,
                    depends_on: __alterbot_depends_on,
                    init: __alterbot_init,
                    handle_event: __alterbot_handle_event,
                    commands: __alterbot_commands,
                    run_command: __alterbot_run_command,
                    autocomplete: __alterbot_autocomplete,
                    handle_http: __alterbot_handle_http,
                    unload: __alterbot_unload,
                })
            }

            extern "C" fn __alterbot_name() -> $crate::stabby::string::String {
                $crate::stabby::string::String::from(<$plugin as $crate::Guest>::name())
            }

            extern "C" fn __alterbot_depends_on()
            -> $crate::stabby::vec::Vec<$crate::stabby::string::String> {
                <$plugin as $crate::Guest>::depends_on()
                    .into_iter()
                    .map(|dep| $crate::stabby::string::String::from(dep.as_ref()))
                    .collect()
            }

            extern "C" fn __alterbot_commands()
            -> $crate::stabby::vec::Vec<$crate::alterbot_abi::FfiBytes> {
                struct WireCommandScope {
                    kind: &'static str,
                    guild_id: Option<u64>,
                }

                impl $crate::serde::Serialize for WireCommandScope {
                    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
                    where
                        S: $crate::serde::Serializer,
                    {
                        match self.kind {
                            "Global" => {
                                serializer.serialize_unit_variant("CommandScope", 0, "Global")
                            }
                            "Guild" => {
                                let guild_id = self.guild_id.unwrap_or_default();
                                serializer.serialize_newtype_variant(
                                    "CommandScope",
                                    1,
                                    "Guild",
                                    &guild_id,
                                )
                            }
                            other => Err($crate::serde::ser::Error::custom(format!(
                                "unknown command scope kind: {other}"
                            ))),
                        }
                    }
                }

                struct WireCommandDef<'a> {
                    name: &'a str,
                    scope: WireCommandScope,
                    command: Vec<u8>,
                    has_autocomplete: bool,
                }

                impl<'a> $crate::serde::Serialize for WireCommandDef<'a> {
                    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
                    where
                        S: $crate::serde::Serializer,
                    {
                        use $crate::serde::ser::SerializeStruct;
                        let mut state = serializer.serialize_struct("WireCommandDef", 4)?;
                        state.serialize_field("name", &self.name)?;
                        state.serialize_field("scope", &self.scope)?;
                        state.serialize_field("command", &self.command)?;
                        state.serialize_field("has_autocomplete", &self.has_autocomplete)?;
                        state.end()
                    }
                }

                <$plugin as $crate::Guest>::commands()
                    .into_iter()
                    .map(|cmd| {
                        let cmd_model = (cmd.builder)();
                        let command = $crate::serde_json::to_vec(&cmd_model)
                            .expect("failed to encode plugin Command");
                        let scope = match cmd.scope {
                            $crate::plugin::types::FfiCommandScope::Global => WireCommandScope {
                                kind: "Global",
                                guild_id: None,
                            },
                            $crate::plugin::types::FfiCommandScope::Guild(id) => WireCommandScope {
                                kind: "Guild",
                                guild_id: Some(id),
                            },
                        };
                        let wire = WireCommandDef {
                            name: &cmd.name,
                            scope,
                            command,
                            has_autocomplete: cmd.autocomplete.is_some(),
                        };

                        $crate::abi::FfiJson::new(&wire)
                            .expect("failed to encode command definition")
                            .into_bytes()
                    })
                    .collect()
            }

            extern "C" fn __alterbot_init(
                ctx: $crate::alterbot_abi::HostContext,
            ) -> $crate::alterbot_abi::AbiUnitFuture {
                let _ = $crate::abi::HOST.set(ctx);
                $crate::tracing_bridge::install(env!("CARGO_CRATE_NAME"));

                $crate::alterbot_abi::AbiUnitFuture::new(async move {
                    let handle = $crate::__alterbot_rt()
                        .spawn(async move { <$plugin as $crate::Guest>::init().await });

                    let res = match handle.await {
                        Ok(inner) => inner,
                        Err(e) => Err(format!("plugin init panicked: {e}")),
                    };

                    match res {
                        Ok(()) => $crate::stabby::result::Result::Ok(()),
                        Err(e) => $crate::stabby::result::Result::Err(
                            $crate::stabby::string::String::from(e),
                        ),
                    }
                })
            }

            extern "C" fn __alterbot_unload() -> $crate::alterbot_abi::AbiUnitFuture {
                $crate::alterbot_abi::AbiUnitFuture::new(async move {
                    let handle = $crate::__alterbot_rt()
                        .spawn(async move { <$plugin as $crate::Guest>::unload().await });

                    let res = match handle.await {
                        Ok(inner) => inner,
                        Err(e) => Err(format!("plugin unload panicked: {e}")),
                    };

                    match res {
                        Ok(()) => $crate::stabby::result::Result::Ok(()),
                        Err(e) => $crate::stabby::result::Result::Err(
                            $crate::stabby::string::String::from(e),
                        ),
                    }
                })
            }

            extern "C" fn __alterbot_run_command(
                cmd_name: $crate::stabby::string::String,
                interaction_bytes: $crate::alterbot_abi::FfiBytes,
                data_bytes: $crate::alterbot_abi::FfiBytes,
            ) -> $crate::alterbot_abi::AbiUnitFuture {
                let cmd_name = String::from(cmd_name);

                $crate::alterbot_abi::AbiUnitFuture::new(async move {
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
                        Ok(()) => $crate::stabby::result::Result::Ok(()),
                        Err(e) => $crate::stabby::result::Result::Err(
                            $crate::stabby::string::String::from(e),
                        ),
                    }
                })
            }

            extern "C" fn __alterbot_autocomplete(
                cmd_name: $crate::stabby::string::String,
                interaction_bytes: $crate::alterbot_abi::FfiBytes,
                data_bytes: $crate::alterbot_abi::FfiBytes,
            ) -> $crate::alterbot_abi::AbiUnitFuture {
                let cmd_name = String::from(cmd_name);

                $crate::alterbot_abi::AbiUnitFuture::new(async move {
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
                        Ok(()) => $crate::stabby::result::Result::Ok(()),
                        Err(e) => $crate::stabby::result::Result::Err(
                            $crate::stabby::string::String::from(e),
                        ),
                    }
                })
            }

            extern "C" fn __alterbot_handle_event(
                event: $crate::alterbot_abi::FfiBytes,
            ) -> $crate::alterbot_abi::AbiUnitFuture {
                $crate::alterbot_abi::AbiUnitFuture::new(async move {
                    let handle = $crate::__alterbot_rt().spawn(async move {
                        let payload = $crate::plugin::types::BotEvent(event)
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
                        Ok(()) => $crate::stabby::result::Result::Ok(()),
                        Err(e) => $crate::stabby::result::Result::Err(
                            $crate::stabby::string::String::from(e),
                        ),
                    }
                })
            }

            extern "C" fn __alterbot_handle_http(
                payload: $crate::alterbot_abi::FfiBytes,
            ) -> $crate::alterbot_abi::AbiBytesFuture {
                $crate::alterbot_abi::AbiBytesFuture::new(async move {
                    let handle = $crate::__alterbot_rt().spawn(async move {
                        $crate::plugin::handle_guest_http::<$plugin>(payload)
                            .await
                            .map_err(String::from)
                    });

                    let res = match handle.await {
                        Ok(inner) => inner,
                        Err(e) => Err(format!("plugin http panicked: {e}")),
                    };

                    match res {
                        Ok(bytes) => $crate::stabby::result::Result::Ok(bytes),
                        Err(e) => $crate::stabby::result::Result::Err(
                            $crate::stabby::string::String::from(e),
                        ),
                    }
                })
            }
        };
    };
}
