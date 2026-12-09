//! Middleware xác thực Secure Key (Bearer Token hoặc X-MCP-Key) dùng so sánh hằng thời gian.

use axum::{
    extract::{Request, State},
    http::{header::AUTHORIZATION, StatusCode},
    middleware::Next,
    response::Response,
};
use std::sync::Arc;
use subtle::ConstantTimeEq;

#[derive(Clone)]
pub struct TrangThaiXacThuc {
    pub secure_key: Arc<String>,
}

pub async fn kiem_tra_khoa(
    State(state): State<TrangThaiXacThuc>,
    req: Request,
    next: Next,
) -> Result<Response, StatusCode> {
    let token_gui_len = req
        .headers()
        .get(AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.strip_prefix("Bearer "))
        .or_else(|| req.headers().get("x-mcp-key").and_then(|v| v.to_str().ok()));

    let Some(token) = token_gui_len else {
        return Err(StatusCode::UNAUTHORIZED);
    };

    let expected = state.secure_key.as_bytes();
    let got = token.as_bytes();
    let hop_le = expected.len() == got.len() && bool::from(expected.ct_eq(got));

    if hop_le {
        Ok(next.run(req).await)
    } else {
        Err(StatusCode::FORBIDDEN)
    }
}
