pub mod channels;
pub mod guilds;
pub mod interactions;
pub mod messages;
pub mod users;

use serde::{Deserialize, Serialize};

use self::{
    channels::{ChannelRequest, ChannelResponse},
    guilds::{GuildRequest, GuildResponse},
    interactions::{InteractionRequest, InteractionResponseData},
    messages::{MessageRequest, MessageResponse},
    users::{UserRequest, UserResponse},
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "sub", content = "payload")]
pub enum AsyncDiscordRequest {
    Messages(MessageRequest),
    Channels(ChannelRequest),
    Users(UserRequest),
    Interactions(InteractionRequest),
    Guilds(GuildRequest),
    #[serde(other)]
    Unsupported,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "sub", content = "payload")]
pub enum AsyncDiscordResponse {
    Messages(MessageResponse),
    Channels(ChannelResponse),
    Users(UserResponse),
    Interactions(InteractionResponseData),
    Guilds(GuildResponse),
    #[serde(other)]
    Unsupported,
}

macro_rules! impl_discord_subcall {
    ($call:ty, $sub:ident => Unit) => {
        impl crate::plugin::protocol::AsyncHostCall for $call {
            type Response = ();

            fn into_request(self) -> crate::plugin::protocol::AsyncHostRequest {
                crate::plugin::protocol::AsyncHostRequest::Discord(
                    crate::plugin::protocol::discord::AsyncDiscordRequest::$sub(self.into()),
                )
            }

            fn from_response(
                resp: crate::plugin::protocol::AsyncHostResponse,
            ) -> Result<(), String> {
                use crate::plugin::protocol::{AsyncHostResponse, discord::AsyncDiscordResponse};
                match resp {
                    AsyncHostResponse::Discord(AsyncDiscordResponse::$sub(sub))
                        if sub.is_unit() =>
                    {
                        Ok(())
                    }
                    AsyncHostResponse::Discord(AsyncDiscordResponse::Unsupported)
                    | AsyncHostResponse::Unsupported => {
                        Err(concat!("Host does not support ", stringify!($call)).into())
                    }
                    _ => Err("Mismatched Discord host response type".into()),
                }
            }
        }
    };
    ($call:ty, $sub:ident, $resp_ty:ident :: $variant:ident($ret:ty)) => {
        impl crate::plugin::protocol::AsyncHostCall for $call {
            type Response = $ret;

            fn into_request(self) -> crate::plugin::protocol::AsyncHostRequest {
                crate::plugin::protocol::AsyncHostRequest::Discord(
                    crate::plugin::protocol::discord::AsyncDiscordRequest::$sub(self.into()),
                )
            }

            fn from_response(
                resp: crate::plugin::protocol::AsyncHostResponse,
            ) -> Result<$ret, String> {
                use crate::plugin::protocol::{AsyncHostResponse, discord::AsyncDiscordResponse};
                match resp {
                    AsyncHostResponse::Discord(AsyncDiscordResponse::$sub($resp_ty::$variant(
                        val,
                    ))) => Ok(*val),
                    AsyncHostResponse::Discord(AsyncDiscordResponse::$sub(
                        $resp_ty::Unsupported,
                    ))
                    | AsyncHostResponse::Discord(AsyncDiscordResponse::Unsupported)
                    | AsyncHostResponse::Unsupported => {
                        Err(concat!("Host does not support ", stringify!($call)).into())
                    }
                    _ => Err("Mismatched Discord host response type".into()),
                }
            }
        }
    };
}

pub(crate) use impl_discord_subcall;
