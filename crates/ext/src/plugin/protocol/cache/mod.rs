mod types;

use alterbot_abi::FfiBytes;
pub use types::*;

use crate::{
    abi::{FfiJson, HOST},
    plugin::protocol::{HostRequest, HostResponse, SyncHostCall},
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    collections::{HashSet, VecDeque},
    marker::PhantomData,
};
use twilight_model::{
    channel::{Channel, StageInstance},
    guild::{GuildIntegration, Role, scheduled_event::GuildScheduledEvent},
    id::{
        Id,
        marker::{
            ChannelMarker, EmojiMarker, GuildMarker, IntegrationMarker, MessageMarker, RoleMarker,
            ScheduledEventMarker, StageMarker, StickerMarker, UserMarker,
        },
    },
    user::{CurrentUser, User},
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum CacheResponse {
    Value(serde_json::Value),
    #[serde(other)]
    Unsupported,
}

pub struct CacheCall<T>(CacheRequest, PhantomData<fn() -> T>);

impl<T: DeserializeOwned> SyncHostCall for CacheCall<T> {
    type Response = Option<T>;

    fn into_request(self) -> HostRequest {
        HostRequest::Cache(self.0)
    }

    fn from_response(resp: HostResponse) -> Result<Self::Response, String> {
        match resp {
            HostResponse::Cache(CacheResponse::Value(val)) => {
                serde_json::from_value(val).map_err(|e| e.to_string())
            }
            HostResponse::Cache(CacheResponse::Unsupported) | HostResponse::Unsupported => {
                Err("unsupported cache response from host".to_string())
            }
            other => Err(format!("unexpected host response: {other:?}")),
        }
    }
}

macro_rules! define_cache_ops {
    (
        ref_ops {
            $( $ref_var:ident => $ref_fn:ident ( $( $ref_arg:ident : $ref_ty:ty ),* ) -> $ref_ret:ty ),* $(,)?
        }
        deref_ops {
            $( $deref_var:ident => $deref_fn:ident ( $( $deref_arg:ident : $deref_ty:ty ),* ) -> $deref_ret:ty ),* $(,)?
        }
        iter_ops {
            $( $iter_var:ident => $iter_fn:ident ( $( $iter_arg:ident : $iter_ty:ty ),* ) -> $iter_ret:ty ),* $(,)?
        }
        val_ops {
            $( $val_var:ident => $val_fn:ident ( $( $val_arg:ident : $val_ty:ty ),* ) -> $val_ret:ty ),* $(,)?
        }
    ) => {
        #[derive(Debug, Clone, Serialize, Deserialize)]
        pub enum CacheRequest {
            $( $ref_var( $( $ref_ty ),* ), )*
            $( $deref_var( $( $deref_ty ),* ), )*
            $( $iter_var( $( $iter_ty ),* ), )*
            $( $val_var( $( $val_ty ),* ), )*
            #[serde(other)]
            Unsupported,
        }

        pub struct RemoteCache;

        impl RemoteCache {
            $(
                pub fn $ref_fn( $( $ref_arg : $ref_ty ),* ) -> Result<Option<$ref_ret>, String> {
                    Self::call(CacheCall(CacheRequest::$ref_var( $( $ref_arg ),* ), PhantomData))
                }
            )*

            $(
                pub fn $deref_fn( $( $deref_arg : $deref_ty ),* ) -> Result<Option<$deref_ret>, String> {
                    Self::call(CacheCall(CacheRequest::$deref_var( $( $deref_arg ),* ), PhantomData))
                }
            )*

            $(
                pub fn $iter_fn( $( $iter_arg : $iter_ty ),* ) -> Result<Option<Vec<$iter_ret>>, String> {
                    Self::call(CacheCall(CacheRequest::$iter_var( $( $iter_arg ),* ), PhantomData))
                }
            )*

            $(
                pub fn $val_fn( $( $val_arg : $val_ty ),* ) -> Result<Option<$val_ret>, String> {
                    Self::call(CacheCall(CacheRequest::$val_var( $( $val_arg ),* ), PhantomData))
                }
            )*

            fn call<C: SyncHostCall>(call: C) -> Result<C::Response, String> {
                let bytes = FfiJson::new(&call.into_request())
                    .map_err(|e| e.to_string())?
                    .into_bytes();

                let ctx = HOST
                    .get()
                    .ok_or_else(|| "plugin host context not initialized".to_string())?;

                let std_res: Result<FfiBytes, stabby::string::String> = (ctx.call)(ctx.ctx, bytes).into();
                let resp_bytes = match std_res {
                    Ok(bytes) => bytes,
                    Err(err) => return Err(std::string::String::from(err)),
                };

                let resp = FfiJson::<HostResponse>::from(resp_bytes)
                    .decode()
                    .map_err(|e| e.to_string())?;

                C::from_response(resp)
            }
        }

        #[macro_export]
        macro_rules! handle_cache_request {
            ($cache:expr, $req:expr) => {{
                use $crate::plugin::protocol::cache::{CacheRequest, CacheResponse};

                match $req {
                    $(
                        CacheRequest::$ref_var( $( $ref_arg ),* ) => {
                            let val = $cache.$ref_fn( $( $ref_arg ),* );
                            serde_json::to_value(&val.as_deref())
                                .map(CacheResponse::Value)
                                .map_err(|e| e.to_string())
                        }
                    )*
                    $(
                        CacheRequest::$deref_var( $( $deref_arg ),* ) => {
                            let val = $cache.$deref_fn( $( $deref_arg ),* );
                            serde_json::to_value(&val.as_ref().map(|r| &**r.value()))
                                .map(CacheResponse::Value)
                                .map_err(|e| e.to_string())
                        }
                    )*
                    $(
                        CacheRequest::$iter_var( $( $iter_arg ),* ) => {
                            let val = $cache
                                .$iter_fn( $( $iter_arg ),* )
                                .map(|iter| iter.collect::<Vec<_>>());
                            serde_json::to_value(&val.as_ref().map(|v| v.iter().map(|r| r.value()).collect::<Vec<_>>()))
                                .map(CacheResponse::Value)
                                .map_err(|e| e.to_string())
                        }
                    )*
                    $(
                        CacheRequest::$val_var( $( $val_arg ),* ) => {
                            let val = $cache.$val_fn( $( $val_arg ),* );
                            serde_json::to_value(&val)
                                .map(CacheResponse::Value)
                                .map_err(|e| e.to_string())
                        }
                    )*
                    CacheRequest::Unsupported => Err("unsupported cache request".to_string()),
                }
            }};
        }
    };
}

define_cache_ops! {
    ref_ops {
        Guild => guild(id: Id<GuildMarker>) -> CachedGuild,
        Channel => channel(id: Id<ChannelMarker>) -> Channel,
        User => user(id: Id<UserMarker>) -> User,
        Member => member(guild_id: Id<GuildMarker>, user_id: Id<UserMarker>) -> CachedMember,
        Message => message(id: Id<MessageMarker>) -> CachedMessage,
        Presence => presence(guild_id: Id<GuildMarker>, user_id: Id<UserMarker>) -> CachedPresence,
        VoiceState => voice_state(user_id: Id<UserMarker>, guild_id: Id<GuildMarker>) -> CachedVoiceState,
        GuildChannels => guild_channels(id: Id<GuildMarker>) -> HashSet<Id<ChannelMarker>>,
        GuildRoles => guild_roles(id: Id<GuildMarker>) -> HashSet<Id<RoleMarker>>,
        GuildEmojis => guild_emojis(id: Id<GuildMarker>) -> HashSet<Id<EmojiMarker>>,
        GuildStickers => guild_stickers(id: Id<GuildMarker>) -> HashSet<Id<StickerMarker>>,
        GuildMembers => guild_members(id: Id<GuildMarker>) -> HashSet<Id<UserMarker>>,
        GuildPresences => guild_presences(id: Id<GuildMarker>) -> HashSet<Id<UserMarker>>,
        GuildVoiceStates => guild_voice_states(id: Id<GuildMarker>) -> HashSet<Id<UserMarker>>,
        GuildStageInstances => guild_stage_instances(id: Id<GuildMarker>) -> HashSet<Id<StageMarker>>,
        GuildIntegrations => guild_integrations(id: Id<GuildMarker>) -> HashSet<Id<IntegrationMarker>>,
        UserGuilds => user_guilds(id: Id<UserMarker>) -> HashSet<Id<GuildMarker>>,
        ChannelMessages => channel_messages(id: Id<ChannelMarker>) -> VecDeque<Id<MessageMarker>>,
    }
    deref_ops {
        Role => role(id: Id<RoleMarker>) -> Role,
        Emoji => emoji(id: Id<EmojiMarker>) -> CachedEmoji,
        Sticker => sticker(id: Id<StickerMarker>) -> CachedSticker,
        StageInstance => stage_instance(id: Id<StageMarker>) -> StageInstance,
        ScheduledEvent => scheduled_event(id: Id<ScheduledEventMarker>) -> GuildScheduledEvent,
        Integration => integration(guild_id: Id<GuildMarker>, integration_id: Id<IntegrationMarker>) -> GuildIntegration,
    }
    iter_ops {
        VoiceChannelStates => voice_channel_states(id: Id<ChannelMarker>) -> CachedVoiceState,
    }
    val_ops {
        CurrentUser => current_user() -> CurrentUser,
    }
}
