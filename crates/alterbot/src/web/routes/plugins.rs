use crate::web::error::{AppError, AppResult};
use alterbot_ext::{
    abi::FfiJson,
    plugin::protocol::http::{PluginHttpRequest, PluginHttpResponse},
};
use anyhow::anyhow;
use axum::{
    Router,
    body::{Body, Bytes},
    extract::Path,
    http::{HeaderMap, HeaderName, HeaderValue, Method, StatusCode, Uri},
    response::Response,
    routing::any,
};

pub fn router() -> Router {
    Router::new()
        .route("/{plugin_name}", any(dispatch_root))
        .route("/{plugin_name}/{*rest}", any(dispatch_subpath))
}

async fn dispatch_root(
    Path(plugin_name): Path<String>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> AppResult<Response> {
    let forward_uri = match uri.query() {
        Some(q) => format!("/?{q}"),
        None => "/".to_owned(),
    };
    forward(&plugin_name, method, forward_uri, headers, body).await
}

async fn dispatch_subpath(
    Path((plugin_name, rest)): Path<(String, String)>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> AppResult<Response> {
    let forward_uri = match uri.query() {
        Some(q) => format!("/{rest}?{q}"),
        None => format!("/{rest}"),
    };
    forward(&plugin_name, method, forward_uri, headers, body).await
}

async fn forward(
    plugin_name: &str,
    method: Method,
    uri: String,
    headers: HeaderMap,
    body: Bytes,
) -> AppResult<Response> {
    let plugin = crate::module_manager::MANAGER
        .plugin(plugin_name)
        .await
        .ok_or_else(|| AppError::NotFound(format!("plugin `{plugin_name}` not found")))?;

    let req = PluginHttpRequest {
        method: method.as_str().to_owned(),
        uri,
        headers: headers
            .iter()
            .map(|(k, v)| (k.as_str().to_owned(), v.as_bytes().to_vec()))
            .collect(),
        body: body.to_vec(),
    };

    let payload = FfiJson::new(&req)
        .map(FfiJson::into_bytes)
        .map_err(|e| AppError::Internal(anyhow!("failed to encode plugin http request: {e}")))?;

    let resp_bytes = plugin
        .handle_http(payload)
        .await
        .map_err(|err| AppError::Internal(anyhow!("plugin `{plugin_name}` http error: {err}")))?;

    let plugin_resp = FfiJson::<PluginHttpResponse>::from(resp_bytes)
        .decode()
        .map_err(|e| AppError::Internal(anyhow!("invalid response from `{plugin_name}`: {e}")))?;

    let status = StatusCode::from_u16(plugin_resp.status).unwrap_or(StatusCode::OK);
    let mut builder = Response::builder().status(status);
    for (name, val) in &plugin_resp.headers {
        if let (Ok(k), Ok(v)) = (
            HeaderName::from_bytes(name.as_bytes()),
            HeaderValue::from_bytes(val),
        ) {
            builder = builder.header(k, v);
        }
    }

    builder
        .body(Body::from(plugin_resp.body))
        .map_err(|e| AppError::Internal(anyhow!("failed to build response: {e}")))
}
