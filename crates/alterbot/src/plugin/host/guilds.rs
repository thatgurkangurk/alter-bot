use super::util::{err_str, parse_id};
use abi_stable::std_types::RString;
use twilight_http::Client as HttpClient;
use twilight_model::{
    id::marker::{GuildMarker, UserMarker},
    util::Timestamp,
};

use alterbot_ext::plugin::protocol::discord::guilds::{GuildRequest, GuildResponse};

pub async fn handle(
    http: &'static HttpClient,
    req: GuildRequest,
) -> Result<GuildResponse, RString> {
    match req {
        GuildRequest::TimeoutMember(v) => {
            timeout_member(http, v.guild_id, v.user_id, v.until_unix_secs).await?;
            Ok(GuildResponse::Unit)
        }
        GuildRequest::Unsupported => Err(RString::from("Unsupported guild operation")),
    }
}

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
