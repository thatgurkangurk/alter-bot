use super::util::{err_str, parse_id};
use abi_stable::std_types::RString;
use alterbot_ext::abi::{FfiBytes, FfiJson};
use twilight_http::Client as HttpClient;
use twilight_model::{
    http::interaction::InteractionResponse,
    id::{Id, marker::ApplicationMarker},
};

use alterbot_ext::plugin::protocol::discord::interactions::{
    InteractionRequest, InteractionResponseData,
};

pub async fn handle(
    http: &'static HttpClient,
    application_id: Id<ApplicationMarker>,
    req: InteractionRequest,
) -> Result<InteractionResponseData, RString> {
    match req {
        InteractionRequest::CreateResponse(v) => {
            let payload = FfiJson::new(&v.response)
                .map(FfiJson::into_bytes)
                .map_err(|e| RString::from(format!("Failed to encode response: {e}")))?;
            create_response(http, application_id, v.interaction_id, v.token, payload).await?;
            Ok(InteractionResponseData::Unit)
        }
        InteractionRequest::Unsupported => Err(RString::from("Unsupported interaction operation")),
    }
}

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
