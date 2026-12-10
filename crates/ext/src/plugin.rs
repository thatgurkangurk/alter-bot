use crate::abi::{FfiBytes, FfiJson};
use abi_stable::std_types::RString;
use std::sync::OnceLock;

pub mod protocol;

mod host_api {
    #![allow(
        unsafe_code,
        clippy::must_use_candidate,
        clippy::cast_ptr_alignment,
        clippy::used_underscore_binding
    )]

    use super::host;
    use crate::abi::{AbiFuture, FfiBytes};
    use abi_stable::{
        sabi_trait,
        std_types::{RResult, RStr, RString},
    };

    #[sabi_trait]
    pub trait PluginHostApi: Send + Sync + 'static {
        fn log(&self, level: host::LogLevel, msg: RStr<'_>);
        fn call(&self, payload: FfiBytes) -> RResult<FfiBytes, RString>;
        fn call_async(&self, payload: FfiBytes) -> AbiFuture<RResult<FfiBytes, RString>>;
    }
}

#[doc(hidden)]
pub trait IntoPluginResult {
    fn into_plugin_result(self) -> Result<(), String>;
}

impl IntoPluginResult for () {
    fn into_plugin_result(self) -> Result<(), String> {
        Ok(())
    }
}

impl<E: std::fmt::Display> IntoPluginResult for Result<(), E> {
    fn into_plugin_result(self) -> Result<(), String> {
        self.map_err(|e| e.to_string())
    }
}

#[doc(hidden)]
pub trait IntoPluginRouter {
    fn into_plugin_router(self) -> Option<axum::Router>;
}

impl IntoPluginRouter for axum::Router {
    fn into_plugin_router(self) -> Option<axum::Router> {
        Some(self)
    }
}

impl IntoPluginRouter for Option<axum::Router> {
    fn into_plugin_router(self) -> Option<axum::Router> {
        self
    }
}

#[allow(clippy::wildcard_imports)]
pub use host_api::*;

pub trait Guest: Send + Sync + 'static {
    #[must_use]
    fn name() -> String;

    #[must_use]
    fn depends_on() -> Vec<String> {
        Vec::new()
    }

    #[must_use]
    fn commands() -> Vec<crate::plugin::types::PluginCommand> {
        Vec::new()
    }

    #[must_use]
    fn router() -> Option<axum::Router> {
        None
    }

    fn init() -> impl std::future::Future<Output = Result<(), String>> + Send {
        async { Ok(()) }
    }

    fn unload() -> impl std::future::Future<Output = Result<(), String>> + Send {
        async { Ok(()) }
    }

    fn handle_event(
        _event: crate::plugin::types::BotEventPayload,
    ) -> impl std::future::Future<Output = Result<(), String>> + Send {
        async { Ok(()) }
    }
}

pub async fn handle_guest_http<G: Guest>(payload: FfiBytes) -> Result<FfiBytes, RString> {
    static ROUTER: OnceLock<Option<axum::Router>> = OnceLock::new();

    let Some(router) = ROUTER.get_or_init(G::router) else {
        let resp = protocol::http::PluginHttpResponse {
            status: 404,
            headers: Vec::new(),
            body: b"Not Found".to_vec(),
        };
        return FfiJson::new(&resp)
            .map(FfiJson::into_bytes)
            .map_err(|e| RString::from(e.to_string()));
    };

    protocol::http::dispatch_router(router.clone(), payload).await
}

pub mod host {
    use crate::abi::HOST;
    use abi_stable::StableAbi;

    #[repr(u8)]
    #[derive(StableAbi, Copy, Clone, Debug, PartialEq, Eq)]
    #[allow(unsafe_code)]
    pub enum LogLevel {
        Trace,
        Debug,
        Info,
        Warn,
        Error,
    }

    #[deprecated(
        note = "use the `tracing` crate macros (`tracing::info!`, `tracing::debug!`, etc.) instead"
    )]
    pub fn log(level: LogLevel, msg: &str) {
        if let Some(ctx) = HOST.get() {
            ctx.plugin.log(level, msg.into());
        }
    }
}

pub mod types {
    use crate::abi::{FfiBytes, FfiJson};
    use abi_stable::{StableAbi, std_types::RString};
    use serde::{Deserialize, Serialize, de::DeserializeOwned};
    use std::{future::Future, pin::Pin};
    use twilight_model::{
        application::{command::Command, interaction::application_command::CommandData},
        gateway::{
            event::Event,
            payload::incoming::{
                InteractionCreate, MemberAdd, MemberRemove, MessageCreate, MessageDelete,
                MessageUpdate, ReactionAdd, ReactionRemove,
            },
        },
    };

    #[derive(Debug, Clone, Serialize)]
    #[serde(tag = "event", content = "data")]
    pub enum BotEventPayload {
        MessageCreate(Box<MessageCreate>),
        MessageUpdate(Box<MessageUpdate>),
        MessageDelete(Box<MessageDelete>),
        InteractionCreate(Box<InteractionCreate>),
        ReactionAdd(Box<ReactionAdd>),
        ReactionRemove(Box<ReactionRemove>),
        MemberAdd(Box<MemberAdd>),
        MemberRemove(Box<MemberRemove>),
        Custom {
            name: String,
            payload: serde_json::Value,
        },
        Stdin(String),
        Unsupported,
    }

    impl<'de> Deserialize<'de> for BotEventPayload {
        fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
        where
            D: serde::Deserializer<'de>,
        {
            #[derive(Deserialize)]
            #[serde(tag = "event", content = "data")]
            enum KnownPayload {
                MessageCreate(Box<MessageCreate>),
                MessageUpdate(Box<MessageUpdate>),
                MessageDelete(Box<MessageDelete>),
                InteractionCreate(Box<InteractionCreate>),
                ReactionAdd(Box<ReactionAdd>),
                ReactionRemove(Box<ReactionRemove>),
                MemberAdd(Box<MemberAdd>),
                MemberRemove(Box<MemberRemove>),
                Custom {
                    name: String,
                    payload: serde_json::Value,
                },
                Stdin(String),
                Unsupported,
            }

            let raw = serde_json::Value::deserialize(deserializer)?;
            match serde_json::from_value::<KnownPayload>(raw) {
                Ok(known) => Ok(match known {
                    KnownPayload::MessageCreate(v) => Self::MessageCreate(v),
                    KnownPayload::MessageUpdate(v) => Self::MessageUpdate(v),
                    KnownPayload::MessageDelete(v) => Self::MessageDelete(v),
                    KnownPayload::InteractionCreate(v) => Self::InteractionCreate(v),
                    KnownPayload::ReactionAdd(v) => Self::ReactionAdd(v),
                    KnownPayload::ReactionRemove(v) => Self::ReactionRemove(v),
                    KnownPayload::MemberAdd(v) => Self::MemberAdd(v),
                    KnownPayload::MemberRemove(v) => Self::MemberRemove(v),
                    KnownPayload::Custom { name, payload } => Self::Custom { name, payload },
                    KnownPayload::Stdin(v) => Self::Stdin(v),
                    KnownPayload::Unsupported => Self::Unsupported,
                }),
                Err(err) => {
                    if err.to_string().contains("unknown variant") {
                        Ok(Self::Unsupported)
                    } else {
                        Err(serde::de::Error::custom(err))
                    }
                }
            }
        }
    }

    impl BotEventPayload {
        pub fn custom<T: Serialize>(
            name: impl Into<String>,
            data: &T,
        ) -> Result<Self, serde_json::Error> {
            Ok(Self::Custom {
                name: name.into(),
                payload: serde_json::to_value(data)?,
            })
        }

        #[must_use]
        pub fn decode_custom<T: DeserializeOwned>(
            &self,
            expected_name: &str,
        ) -> Option<Result<T, serde_json::Error>> {
            match self {
                Self::Custom { name, payload } if name == expected_name => {
                    Some(serde_json::from_value(payload.clone()))
                }
                _ => None,
            }
        }
    }

    #[repr(transparent)]
    #[derive(StableAbi, Clone, Debug)]
    #[allow(unsafe_code)]
    pub struct BotEvent(pub FfiBytes);

    impl BotEvent {
        pub fn new(payload: &BotEventPayload) -> Result<Self, serde_json::Error> {
            Ok(Self(FfiJson::new(payload)?.into_bytes()))
        }

        pub fn decode(&self) -> Result<BotEventPayload, serde_json::Error> {
            FfiJson::<BotEventPayload>::from(self.0.clone()).decode()
        }

        pub fn from_twilight(event: &Event) -> Result<Option<Self>, serde_json::Error> {
            let payload = match event {
                Event::MessageCreate(e) => BotEventPayload::MessageCreate(e.clone()),
                Event::MessageUpdate(e) => BotEventPayload::MessageUpdate(e.clone()),
                Event::MessageDelete(e) => BotEventPayload::MessageDelete(Box::new(e.clone())),
                Event::InteractionCreate(e) => BotEventPayload::InteractionCreate(e.clone()),
                Event::ReactionAdd(e) => BotEventPayload::ReactionAdd(e.clone()),
                Event::ReactionRemove(e) => BotEventPayload::ReactionRemove(e.clone()),
                Event::MemberAdd(e) => BotEventPayload::MemberAdd(e.clone()),
                Event::MemberRemove(e) => BotEventPayload::MemberRemove(Box::new(e.clone())),
                _ => return Ok(None),
            };
            Self::new(&payload).map(Some)
        }

        pub fn custom<T: Serialize>(
            name: impl Into<String>,
            data: &T,
        ) -> Result<Self, serde_json::Error> {
            Self::new(&BotEventPayload::custom(name, data)?)
        }
    }

    #[repr(u8)]
    #[derive(StableAbi, Clone, Copy, Debug, PartialEq, Eq)]
    #[allow(unsafe_code)]
    pub enum FfiCommandScope {
        Global,
        Guild(u64),
    }

    #[repr(C)]
    #[derive(StableAbi, Clone, Debug)]
    #[allow(unsafe_code)]
    pub struct FfiCommandDef {
        pub name: RString,
        pub scope: FfiCommandScope,
        pub command: FfiBytes,
        pub has_autocomplete: bool,
    }

    pub type CommandFuture = Pin<Box<dyn Future<Output = Result<(), String>> + Send>>;

    pub struct PluginCommand {
        pub name: &'static str,
        pub scope: FfiCommandScope,
        pub builder: fn() -> Command,
        pub run: fn(InteractionCreate, CommandData) -> CommandFuture,
        pub autocomplete: Option<fn(InteractionCreate, CommandData) -> CommandFuture>,
    }

    impl PluginCommand {
        pub fn into_ffi(self) -> Result<FfiCommandDef, serde_json::Error> {
            let cmd = (self.builder)();
            Ok(FfiCommandDef {
                name: self.name.into(),
                scope: self.scope,
                command: FfiJson::new(&cmd)?.into_bytes(),
                has_autocomplete: self.autocomplete.is_some(),
            })
        }
    }
}
