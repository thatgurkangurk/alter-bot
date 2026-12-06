use crate::abi::HOST;
use abi_stable::{
    StableAbi, sabi_trait,
    std_types::{RResult, RStr, RString},
};

#[sabi_trait]
pub trait PluginHostApi: Send + Sync + 'static {
    fn log(&self, level: host::LogLevel, msg: RStr<'_>);
    fn get_plugin_data_dir(&self) -> RResult<RString, RString>;
}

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

pub mod host {
    use super::*;

    #[repr(u8)]
    #[derive(StableAbi, Copy, Clone, Debug, PartialEq, Eq)]
    pub enum LogLevel {
        Debug,
        Info,
        Warn,
        Error,
    }

    pub fn log(level: LogLevel, msg: &str) {
        if let Some(ctx) = HOST.get() {
            ctx.plugin.log(level, msg.into());
        }
    }
}

pub mod types {
    use crate::abi::{FfiBytes, FfiJson};
    use abi_stable::{StableAbi, std_types::RString};
    use std::{future::Future, pin::Pin};
    use twilight_model::{
        application::{command::Command, interaction::application_command::CommandData},
        gateway::payload::incoming::{InteractionCreate, MessageCreate},
    };

    #[repr(C)]
    #[derive(StableAbi, Clone, Debug)]
    pub enum BotEvent {
        MessageCreate(FfiBytes),
        InteractionCreate(FfiBytes),
        Other(RString),
    }

    #[repr(u8)]
    #[derive(StableAbi, Clone, Copy, Debug, PartialEq, Eq)]
    pub enum FfiCommandScope {
        Global,
        Guild(u64),
    }

    #[repr(C)]
    #[derive(StableAbi, Clone, Debug)]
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

    impl BotEvent {
        pub fn from_message_create(event: &MessageCreate) -> Result<Self, serde_json::Error> {
            Ok(Self::MessageCreate(FfiJson::new(event)?.into_bytes()))
        }

        pub fn decode_message_create(&self) -> Option<Result<MessageCreate, serde_json::Error>> {
            match self {
                Self::MessageCreate(bytes) => {
                    Some(FfiJson::<MessageCreate>::from(bytes.clone()).decode())
                }
                _ => None,
            }
        }

        pub fn from_interaction_create(
            event: &InteractionCreate,
        ) -> Result<Self, serde_json::Error> {
            Ok(Self::InteractionCreate(FfiJson::new(event)?.into_bytes()))
        }

        pub fn decode_interaction_create(
            &self,
        ) -> Option<Result<InteractionCreate, serde_json::Error>> {
            match self {
                Self::InteractionCreate(bytes) => {
                    Some(FfiJson::<InteractionCreate>::from(bytes.clone()).decode())
                }
                _ => None,
            }
        }
    }
}
