pub mod middleware;
mod module;
pub mod routes;

use anyhow::Context;
use std::net::SocketAddr;
use tokio::net::TcpListener;

pub mod error {
    use axum::{
        Json,
        http::StatusCode,
        response::{IntoResponse, Response},
    };
    use serde::Serialize;
    use thiserror::Error;

    pub type AppResult<T> = Result<T, AppError>;

    #[derive(Debug, Serialize)]
    pub struct ErrorResponse {
        pub error: String,
    }

    #[derive(Debug, Error)]
    #[allow(dead_code)]
    pub enum AppError {
        #[error("twilight http error: {0}")]
        TwilightHttp(#[from] twilight_http::Error),

        #[error("twilight deserialization error: {0}")]
        TwilightDeserialize(#[from] twilight_http::response::DeserializeBodyError),

        #[error("bad request: {0}")]
        BadRequest(String),

        #[error("not found: {0}")]
        NotFound(String),

        #[error("unauthorized: {0}")]
        Unauthorized(String),

        #[error("internal server error: {0}")]
        Internal(#[from] anyhow::Error),
    }

    impl IntoResponse for AppError {
        fn into_response(self) -> Response {
            let (status, message) = match &self {
                Self::BadRequest(msg) => (StatusCode::BAD_REQUEST, msg.clone()),
                Self::NotFound(msg) => (StatusCode::NOT_FOUND, msg.clone()),
                Self::Unauthorized(msg) => (StatusCode::UNAUTHORIZED, msg.clone()),
                Self::TwilightHttp(err) => {
                    tracing::error!("discord api error: {:?}", err);
                    (
                        StatusCode::INTERNAL_SERVER_ERROR,
                        "failed to request from discord api".to_string(),
                    )
                }
                Self::TwilightDeserialize(err) => {
                    tracing::error!("discord response deserialization error: {:?}", err);
                    (
                        StatusCode::INTERNAL_SERVER_ERROR,
                        "failed to parse discord api response".to_string(),
                    )
                }
                Self::Internal(err) => {
                    tracing::error!("internal error: {:?}", err);
                    (
                        StatusCode::INTERNAL_SERVER_ERROR,
                        "an unexpected internal error occurred".to_string(),
                    )
                }
            };

            (status, Json(ErrorResponse { error: message })).into_response()
        }
    }
}

pub async fn run(addr: SocketAddr) -> anyhow::Result<()> {
    let app = routes::create_router();

    let listener = TcpListener::bind(addr)
        .await
        .with_context(|| format!("failed to bind web server to {addr}"))?;

    tracing::info!("web server listening on http://{addr}");

    axum::serve(listener, app)
        .await
        .context("axum server error")?;

    Ok(())
}
