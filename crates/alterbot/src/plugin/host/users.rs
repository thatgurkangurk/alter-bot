use super::util::{encode_model, err_str, parse_id};
use abi_stable::std_types::RString;
use alterbot_ext::abi::FfiBytes;
use twilight_http::Client as HttpClient;
use twilight_model::id::marker::{GuildMarker, UserMarker};

use alterbot_ext::plugin::protocol::discord::users::{UserRequest, UserResponse};

use super::decode_bytes;

pub async fn handle(http: &'static HttpClient, req: UserRequest) -> Result<UserResponse, RString> {
    match req {
        UserRequest::Get(v) => {
            let bytes = get(http, v.user_id).await?;
            Ok(UserResponse::User(Box::new(decode_bytes(bytes)?)))
        }
        UserRequest::Current(_) => {
            let bytes = current(http).await?;
            Ok(UserResponse::CurrentUser(Box::new(decode_bytes(bytes)?)))
        }
        UserRequest::GetMember(v) => {
            let bytes = get_member(http, v.guild_id, v.user_id).await?;
            Ok(UserResponse::Member(Box::new(decode_bytes(bytes)?)))
        }
        UserRequest::Unsupported => Err(RString::from("Unsupported user operation")),
    }
}

pub(super) async fn get(http: &'static HttpClient, uid: String) -> Result<FfiBytes, RString> {
    let user_id = parse_id::<UserMarker>(&uid, "user")?;
    let u = http
        .user(user_id)
        .await
        .map_err(err_str)?
        .model()
        .await
        .map_err(err_str)?;
    encode_model(&u)
}

pub(super) async fn current(http: &'static HttpClient) -> Result<FfiBytes, RString> {
    let u = http
        .current_user()
        .await
        .map_err(err_str)?
        .model()
        .await
        .map_err(err_str)?;
    encode_model(&u)
}

pub(super) async fn get_member(
    http: &'static HttpClient,
    gid: String,
    uid: String,
) -> Result<FfiBytes, RString> {
    let guild_id = parse_id::<GuildMarker>(&gid, "guild")?;
    let user_id = parse_id::<UserMarker>(&uid, "user")?;
    let m = http
        .guild_member(guild_id, user_id)
        .await
        .map_err(err_str)?
        .model()
        .await
        .map_err(err_str)?;
    encode_model(&m)
}
