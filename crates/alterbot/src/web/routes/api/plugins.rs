use crate::{module::manager::MANAGER, web::error::AppResult};
use axum::{
    Json, Router,
    routing::{get, post},
};
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct ReloadResponse {
    pub status: &'static str,
    pub plugins: Vec<String>,
}

pub fn router() -> Router {
    Router::new()
        .route("/reload", post(reload_plugins))
        .route("/", get(list_loaded_plugins))
}

async fn reload_plugins() -> AppResult<Json<ReloadResponse>> {
    MANAGER.reload().await?;

    let plugins = MANAGER
        .loaded_plugins()
        .await
        .into_iter()
        .map(|(name, _)| name)
        .collect();

    Ok(Json(ReloadResponse {
        status: "ok",
        plugins,
    }))
}

async fn list_loaded_plugins() -> AppResult<Json<Vec<String>>> {
    let plugins = MANAGER
        .loaded_plugins()
        .await
        .into_iter()
        .map(|(name, _)| name)
        .collect();

    Ok(Json(plugins))
}
