use serde::{Deserialize, Serialize};
use twilight_model::http::interaction::InteractionResponse;

use super::impl_discord_subcall;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", content = "data")]
pub enum InteractionRequest {
    CreateResponse(CreateInteractionResponse),
    #[serde(other)]
    Unsupported,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", content = "data")]
pub enum InteractionResponseData {
    Unit,
    #[serde(other)]
    Unsupported,
}

impl InteractionResponseData {
    #[must_use]
    pub const fn is_unit(&self) -> bool {
        matches!(self, Self::Unit)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateInteractionResponse {
    pub interaction_id: String,
    pub token: String,
    pub response: Box<InteractionResponse>,
}
impl From<CreateInteractionResponse> for InteractionRequest {
    fn from(v: CreateInteractionResponse) -> Self {
        Self::CreateResponse(v)
    }
}
impl_discord_subcall!(CreateInteractionResponse, Interactions => Unit);
