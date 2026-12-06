use serde::{Deserialize, Serialize};
use twilight_model::{
    guild::Member,
    user::{CurrentUser, User},
};

use super::impl_discord_subcall;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", content = "data")]
pub enum UserRequest {
    Get(GetUser),
    Current(GetCurrentUser),
    GetMember(GetMember),
    #[serde(other)]
    Unsupported,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", content = "data")]
pub enum UserResponse {
    User(Box<User>),
    CurrentUser(Box<CurrentUser>),
    Member(Box<Member>),
    #[serde(other)]
    Unsupported,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GetUser {
    pub user_id: String,
}
impl From<GetUser> for UserRequest {
    fn from(v: GetUser) -> Self {
        Self::Get(v)
    }
}
impl_discord_subcall!(GetUser, Users, UserResponse::User(User));

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GetCurrentUser;
impl From<GetCurrentUser> for UserRequest {
    fn from(v: GetCurrentUser) -> Self {
        Self::Current(v)
    }
}
impl_discord_subcall!(
    GetCurrentUser,
    Users,
    UserResponse::CurrentUser(CurrentUser)
);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GetMember {
    pub guild_id: String,
    pub user_id: String,
}
impl From<GetMember> for UserRequest {
    fn from(v: GetMember) -> Self {
        Self::GetMember(v)
    }
}
impl_discord_subcall!(GetMember, Users, UserResponse::Member(Member));
