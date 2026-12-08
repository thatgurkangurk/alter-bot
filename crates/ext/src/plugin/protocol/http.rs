use crate::abi::{FfiBytes, FfiJson};
use abi_stable::std_types::RString;
use axum::{
    Router,
    body::Body,
    http::{HeaderName, HeaderValue, Method, Request},
};
use http_body_util::BodyExt;
use serde::{Deserialize, Serialize};
use tower::ServiceExt;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginHttpRequest {
    pub method: String,
    /// relative path + query after `/plugins/{plugin_name}`, e.g. `"/users/123?active=true"`
    pub uri: String,
    pub headers: Vec<(String, Vec<u8>)>,
    pub body: Vec<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginHttpResponse {
    pub status: u16,
    pub headers: Vec<(String, Vec<u8>)>,
    pub body: Vec<u8>,
}

pub async fn dispatch_router(router: Router, payload: FfiBytes) -> Result<FfiBytes, RString> {
    let req = FfiJson::<PluginHttpRequest>::from(payload)
        .decode()
        .map_err(|e| RString::from(format!("Invalid HTTP request payload: {e}")))?;

    let method = Method::from_bytes(req.method.as_bytes())
        .map_err(|e| RString::from(format!("Invalid HTTP method: {e}")))?;

    let mut builder = Request::builder().method(method).uri(&req.uri);
    for (name, val) in &req.headers {
        if let (Ok(k), Ok(v)) = (
            HeaderName::from_bytes(name.as_bytes()),
            HeaderValue::from_bytes(val),
        ) {
            builder = builder.header(k, v);
        }
    }

    let http_req = builder
        .body(Body::from(req.body))
        .map_err(|e| RString::from(format!("Failed to build HTTP request: {e}")))?;

    let resp = router.oneshot(http_req).await.unwrap();

    let status = resp.status().as_u16();
    let headers = resp
        .headers()
        .iter()
        .map(|(k, v)| (k.as_str().to_owned(), v.as_bytes().to_vec()))
        .collect();

    let body = resp
        .into_body()
        .collect()
        .await
        .map_err(|e| RString::from(format!("Failed to read response body: {e}")))?
        .to_bytes()
        .to_vec();

    let plugin_resp = PluginHttpResponse {
        status,
        headers,
        body,
    };

    FfiJson::new(&plugin_resp)
        .map(FfiJson::into_bytes)
        .map_err(|e| RString::from(format!("Failed to serialise HTTP response: {e}")))
}
