use super::util::{err_str, parse_id};
use abi_stable::std_types::RString;
use twilight_http::Client as HttpClient;
use twilight_model::{
    id::marker::{GuildMarker, UserMarker},
    util::Timestamp,
};

pub(super) async fn timeout_member(
    http: &'static HttpClient,
    guild_id: String,
    user_id: String,
    until_unix_secs: Option<i64>,
) -> Result<(), RString> {
    let guild_id = parse_id::<GuildMarker>(&guild_id, "guild")?;
    let user_id = parse_id::<UserMarker>(&user_id, "user")?;
    let timestamp = until_unix_secs
        .map(Timestamp::from_secs)
        .transpose()
        .map_err(err_str)?;

    http.update_guild_member(guild_id, user_id)
        .communication_disabled_until(timestamp)
        .await
        .map_err(err_str)?;

    Ok(())
}
