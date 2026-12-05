use super::util::{err_str, parse_id};
use abi_stable::std_types::RString;
use alterbot_ext::abi::{FfiBytes, FfiJson};
use twilight_http::Client as HttpClient;
use twilight_model::{
    http::interaction::InteractionResponse,
    id::{Id, marker::ApplicationMarker},
};

pub(super) async fn create_response(
    http: &'static HttpClient,
    application_id: Id<ApplicationMarker>,
    interaction_id: String,
    token: String,
    response_bytes: FfiBytes,
) -> Result<(), RString> {
    let id = parse_id(&interaction_id, "interaction")?;
    let response: InteractionResponse = FfiJson::from(response_bytes).decode().map_err(err_str)?;
    http.interaction(application_id)
        .create_response(id, &token, &response)
        .await
        .map_err(err_str)?;
    Ok(())
}
