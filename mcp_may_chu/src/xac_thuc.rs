//! Middleware xác thực OAuth 2.1 Bearer Access Token hoặc Secure Key tĩnh (so sánh hằng thời gian).

use crate::oauth::OAuthState;
use axum::{
    extract::{Request, State},
    http::{
        header::{AUTHORIZATION, HOST, WWW_AUTHENTICATE},
        HeaderValue, StatusCode,
    },
    middleware::Next,
    response::{IntoResponse, Response},
};
use std::sync::Arc;
use subtle::ConstantTimeEq;

#[derive(Clone)]
pub struct TrangThaiXacThuc {
    pub secure_key: Arc<String>,
    pub public_base_url: Arc<String>,
    pub oauth: Arc<OAuthState>,
}

pub async fn kiem_tra_khoa(
    State(state): State<TrangThaiXacThuc>,
    mut req: Request,
    next: Next,
) -> Response {
    let token_gui_len = req
        .headers()
        .get(AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.strip_prefix("Bearer "))
        .or_else(|| req.headers().get("x-mcp-key").and_then(|v| v.to_str().ok()));

    if let Some(token) = token_gui_len {
        let expected = state.secure_key.as_bytes();
        let got = token.as_bytes();
        let khop_static = expected.len() == got.len() && bool::from(expected.ct_eq(got));
        if khop_static || state.oauth.kiem_tra_access_token(token) {
            // Cho phép Host header khớp public_base_url (ví dụ Tailscale Funnel) qua lớp DNS Rebinding check của rmcp
            let allowed_host = state
                .public_base_url
                .strip_prefix("https://")
                .or_else(|| state.public_base_url.strip_prefix("http://"))
                .unwrap_or(&state.public_base_url)
                .split('/')
                .next()
                .unwrap_or("");
            if !allowed_host.is_empty() {
                if let Some(req_host) = req.headers().get(HOST).and_then(|v| v.to_str().ok()) {
                    if req_host.eq_ignore_ascii_case(allowed_host) {
                        req.headers_mut()
                            .insert(HOST, HeaderValue::from_static("127.0.0.1:8787"));
                    }
                }
            }
            return next.run(req).await;
        }
    }

    let www_auth = format!(
        "Bearer resource_metadata=\"{}/.well-known/oauth-protected-resource\"",
        state.public_base_url.trim_end_matches('/')
    );
    let mut res = StatusCode::UNAUTHORIZED.into_response();
    if let Ok(val) = HeaderValue::from_str(&www_auth) {
        res.headers_mut().insert(WWW_AUTHENTICATE, val);
    }
    res
}
