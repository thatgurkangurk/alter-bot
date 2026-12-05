use crate::abi::HOST;
use abi_stable::{StableAbi, sabi_trait, std_types::RStr};

#[sabi_trait]
pub trait PluginHostApi: Send + Sync + 'static {
    fn log(&self, level: host::LogLevel, msg: RStr<'_>);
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
    use twilight_model::gateway::payload::incoming::MessageCreate;

    #[repr(C)]
    #[derive(StableAbi, Clone, Debug)]
    pub enum BotEvent {
        MessageCreate(FfiBytes),
        Other(RString),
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
                Self::Other(_) => None,
            }
        }
    }
}
