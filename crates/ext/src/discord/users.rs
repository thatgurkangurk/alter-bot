use crate::{
    discord::http_client,
    twilight_model::{
        guild::Member,
        id::{Id, marker::UserMarker},
        user::{CurrentUser, User},
    },
};

fn parse_user_id(user_id: &str) -> Result<Id<UserMarker>, String> {
    user_id
        .parse::<u64>()
        .map(Id::new)
        .map_err(|e| format!("invalid user id `{user_id}`: {e}"))
}

pub async fn get(user_id: &str) -> Result<User, String> {
    let uid = parse_user_id(user_id)?;
    let resp = http_client()?
        .user(uid)
        .await
        .map_err(|e| format!("discord get_user error: {e}"))?;

    resp.model()
        .await
        .map_err(|e| format!("failed to decode user model: {e}"))
}

pub async fn current() -> Result<CurrentUser, String> {
    let resp = http_client()?
        .current_user()
        .await
        .map_err(|e| format!("discord current_user error: {e}"))?;

    resp.model()
        .await
        .map_err(|e| format!("failed to decode current user model: {e}"))
}

pub async fn get_member(guild_id: &str, user_id: &str) -> Result<Member, String> {
    let gid = guild_id
        .parse::<u64>()
        .map(Id::new)
        .map_err(|e| format!("invalid guild id `{guild_id}`: {e}"))?;
    let uid = parse_user_id(user_id)?;

    let resp = http_client()?
        .guild_member(gid, uid)
        .await
        .map_err(|e| format!("discord get_member error: {e}"))?;

    resp.model()
        .await
        .map_err(|e| format!("failed to decode member model: {e}"))
}
