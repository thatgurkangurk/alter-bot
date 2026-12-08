pub mod api;
pub mod health;
pub mod plugins;

use axum::Router;
use tower_http::{
    cors::{AllowHeaders, Any, CorsLayer},
    trace::TraceLayer,
};

pub fn create_router() -> Router {
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(AllowHeaders::mirror_request());

    Router::new()
        .nest("/health", health::router())
        .nest("/api", api::router())
        .nest("/plugins", plugins::router())
        .layer(TraceLayer::new_for_http())
        .layer(cors)
}
