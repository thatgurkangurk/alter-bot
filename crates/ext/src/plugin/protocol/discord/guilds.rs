use serde::{Deserialize, Serialize};

use super::impl_discord_subcall;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", content = "data")]
pub enum GuildRequest {
    TimeoutMember(TimeoutMember),
    #[serde(other)]
    Unsupported,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", content = "data")]
pub enum GuildResponse {
    Unit,
    #[serde(other)]
    Unsupported,
}

impl GuildResponse {
    #[must_use]
    pub const fn is_unit(&self) -> bool {
        matches!(self, Self::Unit)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimeoutMember {
    pub guild_id: String,
    pub user_id: String,
    pub until_unix_secs: Option<i64>,
}
impl From<TimeoutMember> for GuildRequest {
    fn from(v: TimeoutMember) -> Self {
        Self::TimeoutMember(v)
    }
}
impl_discord_subcall!(TimeoutMember, Guilds => Unit);
