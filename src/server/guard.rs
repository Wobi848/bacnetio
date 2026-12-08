//! Only pages bacnetio served itself may use its API. The server listens on loopback only, but a
//! web page elsewhere can still reach it: directly (the browser sends that page's `Origin`) or by
//! DNS rebinding, where a foreign name points to 127.0.0.1 and the browser sends that name as
//! `Host`. Both would let a foreign page write to the plant.

use std::net::SocketAddr;

use axum::extract::{Request, State};
use axum::http::{HeaderMap, Method, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

use super::plugins::FilesToken;
use super::session::Shared;

pub async fn same_origin_only(
    State(state): State<Shared>,
    request: Request,
    next: Next,
) -> Response {
    match state.web_address {
        Some(address)
            if !allowed(
                request.headers(),
                address,
                plugin_file(&request, &state.plugin_files),
            ) =>
        {
            (
                StatusCode::FORBIDDEN,
                axum::Json(
                    serde_json::json!({ "error": "only pages served by this bacnetio may use it" }),
                ),
            )
                .into_response()
        }
        _ => next.run(request).await,
    }
}

/// A plugin's page runs with an opaque origin (a sandbox), and some browsers send `Origin: null` when
/// it loads its own scripts, styles and fonts. Only reading those files may come from there, and
/// only with the token in their address, which pages elsewhere do not know (plugins.rs).
fn plugin_file(request: &Request, token: &FilesToken) -> bool {
    let mut parts = request.uri().path().split('/');
    request.method() == Method::GET
        && parts.next() == Some("")
        && parts.next() == Some("api")
        && parts.next() == Some("plugins")
        && parts.next().is_some()
        && parts.next() == Some("files")
        && parts.next().is_some_and(|given| token.is(given))
}

/// `Host` names this server, and `Origin`, when sent, is this server, or a plugin's sandbox where
/// `opaque_ok`.
fn allowed(headers: &HeaderMap, address: SocketAddr, opaque_ok: bool) -> bool {
    let text = |name| headers.get(name).and_then(|value| value.to_str().ok());
    let host_ok = text(header::HOST).is_some_and(|host| own_names(address).contains(&host.into()));
    let origin_ok = text(header::ORIGIN)
        .is_none_or(|origin| (opaque_ok && origin == "null") || is_own_origin(origin, address));
    host_ok && origin_ok
}

/// The names this server answers to.
fn own_names(address: SocketAddr) -> [String; 2] {
    let port = address.port();
    [format!("127.0.0.1:{port}"), format!("localhost:{port}")]
}

/// Whether `origin` is a page this server served.
pub(super) fn is_own_origin(origin: &str, address: SocketAddr) -> bool {
    own_names(address)
        .iter()
        .any(|name| origin == format!("http://{name}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::HeaderValue;
    use std::net::Ipv4Addr;

    fn headers(host: Option<&'static str>, origin: Option<&'static str>) -> HeaderMap {
        let mut headers = HeaderMap::new();
        if let Some(host) = host {
            headers.insert(header::HOST, HeaderValue::from_static(host));
        }
        if let Some(origin) = origin {
            headers.insert(header::ORIGIN, HeaderValue::from_static(origin));
        }
        headers
    }

    #[test]
    fn only_the_own_host_and_origin_pass() {
        let own = SocketAddr::from((Ipv4Addr::LOCALHOST, 18099));
        assert!(allowed(&headers(Some("127.0.0.1:18099"), None), own, false));
        assert!(allowed(
            &headers(Some("localhost:18099"), Some("http://localhost:18099")),
            own,
            false
        ));
        assert!(!allowed(
            &headers(Some("evil.example:18099"), None),
            own,
            false
        ));
        assert!(!allowed(
            &headers(Some("127.0.0.1:18099"), Some("http://evil.example:18099")),
            own,
            false
        ));
        assert!(!allowed(&headers(Some("127.0.0.1:9999"), None), own, false));
        assert!(!allowed(&headers(None, None), own, false));
        assert!(!allowed(
            &headers(Some("127.0.0.1:18099"), Some("null")),
            own,
            false
        ));
    }

    #[test]
    fn a_plugin_sandbox_may_only_read_its_files() {
        let own = SocketAddr::from((Ipv4Addr::LOCALHOST, 18099));
        assert!(allowed(
            &headers(Some("127.0.0.1:18099"), Some("null")),
            own,
            true
        ));
        // the host still has to be this server
        assert!(!allowed(
            &headers(Some("evil.example:18099"), Some("null")),
            own,
            true
        ));
        let token = FilesToken::default();
        let file = |method, uri: &str| {
            let request = Request::builder()
                .method(method)
                .uri(uri)
                .body(Body::empty())
                .unwrap();
            plugin_file(&request, &token)
        };
        let path = token.path_of("sample");
        assert!(file(Method::GET, &format!("{path}page.js")));
        assert!(!file(Method::POST, &format!("{path}page.js")));
        assert!(!file(Method::GET, "/api/plugins/sample/files/page.js"));
        assert!(!file(
            Method::GET,
            "/api/plugins/sample/files/00000000000000000000000000000000/page.js"
        ));
        assert!(!file(Method::GET, "/api/plugins/sample/store"));
        assert!(!file(Method::GET, "/api/info"));
    }
}
