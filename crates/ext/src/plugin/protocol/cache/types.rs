use serde::{Deserialize, Serialize};
use twilight_model::{
    channel::message::{
        MessageFlags, MessageType,
        sticker::{StickerFormatType, StickerType},
    },
    gateway::presence::{Activity, ClientStatus, Status},
    guild::{MemberFlags, NSFWLevel, PremiumTier},
    id::{
        Id,
        marker::{
            ChannelMarker, EmojiMarker, GuildMarker, MessageMarker, RoleMarker, StickerMarker,
            StickerPackMarker, UserMarker, WebhookMarker,
        },
    },
    user::AvatarDecorationData,
    util::{ImageHash, Timestamp},
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CachedGuild {
    pub id: Id<GuildMarker>,
    pub name: String,
    pub icon: Option<ImageHash>,
    pub owner_id: Id<UserMarker>,
    pub member_count: Option<u64>,
    pub large: bool,
    pub unavailable: Option<bool>,
    pub vanity_url_code: Option<String>,
    pub description: Option<String>,
    pub banner: Option<ImageHash>,
    pub premium_tier: PremiumTier,
    pub premium_subscription_count: Option<u64>,
    pub preferred_locale: String,
    pub nsfw_level: NSFWLevel,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CachedMember {
    pub avatar: Option<ImageHash>,
    pub avatar_decoration_data: Option<AvatarDecorationData>,
    pub banner: Option<ImageHash>,
    pub communication_disabled_until: Option<Timestamp>,
    pub deaf: Option<bool>,
    pub flags: MemberFlags,
    pub joined_at: Option<Timestamp>,
    pub mute: Option<bool>,
    pub nick: Option<String>,
    pub pending: bool,
    pub premium_since: Option<Timestamp>,
    pub roles: Vec<Id<RoleMarker>>,
    pub user_id: Id<UserMarker>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CachedMessage {
    pub id: Id<MessageMarker>,
    pub channel_id: Id<ChannelMarker>,
    pub guild_id: Option<Id<GuildMarker>>,
    pub author: Id<UserMarker>,
    pub content: String,
    pub timestamp: Timestamp,
    pub edited_timestamp: Option<Timestamp>,
    pub tts: bool,
    pub mention_everyone: bool,
    pub mentions: Vec<Id<UserMarker>>,
    pub mention_roles: Vec<Id<RoleMarker>>,
    pub pinned: bool,
    pub webhook_id: Option<Id<WebhookMarker>>,
    pub kind: MessageType,
    pub flags: Option<MessageFlags>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[allow(clippy::struct_excessive_bools)]
pub struct CachedEmoji {
    pub id: Id<EmojiMarker>,
    pub name: String,
    pub roles: Vec<Id<RoleMarker>>,
    pub user_id: Option<Id<UserMarker>>,
    pub require_colons: bool,
    pub managed: bool,
    pub animated: bool,
    pub available: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CachedSticker {
    pub id: Id<StickerMarker>,
    pub pack_id: Option<Id<StickerPackMarker>>,
    pub name: String,
    pub description: String,
    pub tags: String,
    pub kind: StickerType,
    pub format_type: StickerFormatType,
    pub available: bool,
    pub guild_id: Option<Id<GuildMarker>>,
    pub user_id: Option<Id<UserMarker>>,
    pub sort_value: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CachedPresence {
    pub user_id: Id<UserMarker>,
    pub guild_id: Id<GuildMarker>,
    pub status: Status,
    pub client_status: ClientStatus,
    pub activities: Vec<Activity>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[allow(clippy::struct_excessive_bools)]
pub struct CachedVoiceState {
    pub user_id: Id<UserMarker>,
    pub guild_id: Id<GuildMarker>,
    pub channel_id: Id<ChannelMarker>,
    pub session_id: String,
    pub deaf: bool,
    pub mute: bool,
    pub self_deaf: bool,
    pub self_mute: bool,
    pub self_stream: bool,
    pub self_video: bool,
    pub suppress: bool,
    pub request_to_speak_timestamp: Option<Timestamp>,
}
