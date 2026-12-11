use crate::{
    discord::http_client,
    twilight_model::{id::Id, util::Timestamp},
};

pub async fn timeout_member(
    guild_id: &str,
    user_id: &str,
    until: Option<Timestamp>,
) -> Result<(), String> {
    let gid = guild_id
        .parse::<u64>()
        .map(Id::new)
        .map_err(|e| format!("invalid guild id `{guild_id}`: {e}"))?;
    let uid = user_id
        .parse::<u64>()
        .map(Id::new)
        .map_err(|e| format!("invalid user id `{user_id}`: {e}"))?;

    let req = http_client()?.update_guild_member(gid, uid);
    let req = match until {
        Some(ts) => req.communication_disabled_until(Some(ts)),
        None => req.communication_disabled_until(None),
    };

    req.await
        .map_err(|e| format!("discord timeout_member error: {e}"))?;

    Ok(())
}
