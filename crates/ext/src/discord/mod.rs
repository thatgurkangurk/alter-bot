pub mod channels;
pub mod guilds;
pub mod interactions;
pub mod messages;
pub mod users;

use std::sync::OnceLock;

static HTTP_CLIENT: OnceLock<crate::twilight_http::Client> = OnceLock::new();

pub fn http_client() -> Result<&'static crate::twilight_http::Client, String> {
    if let Some(client) = HTTP_CLIENT.get() {
        return Ok(client);
    }

    let token: String = crate::config::get_config()?.bot.token.into();
    let client = crate::twilight_http::Client::new(token);

    Ok(HTTP_CLIENT.get_or_init(|| client))
}
