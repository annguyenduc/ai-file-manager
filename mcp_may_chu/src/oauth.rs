//! Triển khai OAuth 2.1 + PKCE (S256) trong bộ nhớ phục vụ kết nối Gemini Web / MCP clients.

use axum::{
    extract::{Query, State},
    http::{header::AUTHORIZATION, HeaderMap, StatusCode},
    response::{Html, IntoResponse, Redirect, Response},
    routing::{get, post},
    Form, Json, Router,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use rand::{rngs::OsRng, RngCore};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};
use subtle::ConstantTimeEq;

const CODE_TTL_SECS: u64 = 300;
const ACCESS_TTL_SECS: u64 = 86_400;
const REFRESH_TTL_SECS: u64 = 2_592_000;

#[derive(Clone)]
struct RegisteredClient {
    redirect_uris: Vec<String>,
    client_secret: Option<String>,
}

#[derive(Clone)]
struct AuthCodeEntry {
    client_id: String,
    redirect_uri: String,
    code_challenge: Option<String>,
    expires_at: u64,
}

#[derive(Clone)]
struct TokenEntry {
    expires_at: u64,
}

pub struct OAuthState {
    public_base_url: String,
    secure_key: String,
    static_client_id: Option<String>,
    static_client_secret: Option<String>,
    clients: Mutex<HashMap<String, RegisteredClient>>,
    codes: Mutex<HashMap<String, AuthCodeEntry>>,
    access_tokens: Mutex<HashMap<String, TokenEntry>>,
    refresh_tokens: Mutex<HashMap<String, TokenEntry>>,
}

impl OAuthState {
    pub fn new(
        public_base_url: String,
        secure_key: String,
        static_client_id: Option<String>,
        static_client_secret: Option<String>,
    ) -> Self {
        Self {
            public_base_url: public_base_url.trim_end_matches('/').to_string(),
            secure_key,
            static_client_id,
            static_client_secret,
            clients: Mutex::new(HashMap::new()),
            codes: Mutex::new(HashMap::new()),
            access_tokens: Mutex::new(HashMap::new()),
            refresh_tokens: Mutex::new(HashMap::new()),
        }
    }

    pub fn kiem_tra_access_token(&self, token: &str) -> bool {
        let now = now_secs();
        let mut map = self.access_tokens.lock().unwrap_or_else(|e| e.into_inner());
        map.retain(|_, v| v.expires_at > now);
        map.get(token).is_some_and(|v| v.expires_at > now)
    }

    fn kiem_tra_secure_key(&self, key: &str) -> bool {
        let expected = self.secure_key.as_bytes();
        let got = key.as_bytes();
        expected.len() == got.len() && bool::from(expected.ct_eq(got))
    }

    fn tao_code(&self, client_id: String, redirect_uri: String, code_challenge: Option<String>) -> String {
        let code = random_token(24);
        let entry = AuthCodeEntry {
            client_id,
            redirect_uri,
            code_challenge,
            expires_at: now_secs() + CODE_TTL_SECS,
        };
        let mut map = self.codes.lock().unwrap_or_else(|e| e.into_inner());
        map.insert(code.clone(), entry);
        code
    }

    fn doi_code_lay_token(
        &self,
        code: &str,
        client_id: Option<&str>,
        redirect_uri: Option<&str>,
        code_verifier: Option<&str>,
    ) -> Result<(String, String), &'static str> {
        let now = now_secs();
        let entry = {
            let mut map = self.codes.lock().unwrap_or_else(|e| e.into_inner());
            map.remove(code)
        }
        .ok_or("invalid_grant")?;

        if entry.expires_at <= now {
            return Err("invalid_grant");
        }
        if let Some(cid) = client_id {
            if cid != entry.client_id {
                return Err("invalid_client");
            }
        }
        if let Some(ruri) = redirect_uri {
            if ruri != entry.redirect_uri {
                return Err("invalid_grant");
            }
        }
        if let Some(expected_challenge) = entry.code_challenge.as_deref() {
            let verifier = code_verifier.ok_or("invalid_grant")?;
            if !kiem_tra_pkce_s256(verifier, expected_challenge) {
                return Err("invalid_grant");
            }
        }

        Ok(self.cap_cap_token())
    }

    fn lam_moi_token(&self, refresh_token: &str) -> Result<(String, String), &'static str> {
        let now = now_secs();
        let valid = {
            let mut map = self.refresh_tokens.lock().unwrap_or_else(|e| e.into_inner());
            map.retain(|_, v| v.expires_at > now);
            map.remove(refresh_token).is_some_and(|v| v.expires_at > now)
        };
        if !valid {
            return Err("invalid_grant");
        }
        Ok(self.cap_cap_token())
    }

    fn cap_cap_token(&self) -> (String, String) {
        let now = now_secs();
        let access = random_token(32);
        let refresh = random_token(32);
        {
            let mut a = self.access_tokens.lock().unwrap_or_else(|e| e.into_inner());
            a.insert(
                access.clone(),
                TokenEntry {
                    expires_at: now + ACCESS_TTL_SECS,
                },
            );
        }
        {
            let mut r = self.refresh_tokens.lock().unwrap_or_else(|e| e.into_inner());
            r.insert(
                refresh.clone(),
                TokenEntry {
                    expires_at: now + REFRESH_TTL_SECS,
                },
            );
        }
        (access, refresh)
    }

    fn kiem_tra_client_secret(&self, client_id: Option<&str>, secret: Option<&str>) -> bool {
        if let (Some(scid), Some(ssec)) = (&self.static_client_id, &self.static_client_secret) {
            if client_id == Some(scid.as_str()) {
                let got = secret.unwrap_or("").as_bytes();
                let exp = ssec.as_bytes();
                return exp.len() == got.len() && bool::from(exp.ct_eq(got));
            }
        }
        if let Some(cid) = client_id {
            let clients = self.clients.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(c) = clients.get(cid) {
                if let Some(exp_sec) = &c.client_secret {
                    let got = secret.unwrap_or("").as_bytes();
                    let exp = exp_sec.as_bytes();
                    return exp.len() == got.len() && bool::from(exp.ct_eq(got));
                }
            }
        }
        true
    }
}

pub fn router(state: Arc<OAuthState>) -> Router {
    Router::new()
        .route("/.well-known/oauth-protected-resource", get(protected_resource))
        .route("/.well-known/oauth-protected-resource/mcp", get(protected_resource))
        .route("/.well-known/oauth-authorization-server", get(auth_server_metadata))
        .route("/oauth/register", post(register_client))
        .route("/oauth/authorize", get(authorize_get).post(authorize_post))
        .route("/oauth/token", post(token_post))
        .with_state(state)
}

#[derive(Serialize)]
struct ProtectedResourceMetadata {
    resource: String,
    authorization_servers: Vec<String>,
    bearer_methods_supported: Vec<&'static str>,
}

async fn protected_resource(State(state): State<Arc<OAuthState>>) -> Json<ProtectedResourceMetadata> {
    Json(ProtectedResourceMetadata {
        resource: format!("{}/mcp", state.public_base_url),
        authorization_servers: vec![state.public_base_url.clone()],
        bearer_methods_supported: vec!["header"],
    })
}

#[derive(Serialize)]
struct AuthServerMetadata {
    issuer: String,
    authorization_endpoint: String,
    token_endpoint: String,
    registration_endpoint: String,
    response_types_supported: Vec<&'static str>,
    grant_types_supported: Vec<&'static str>,
    code_challenge_methods_supported: Vec<&'static str>,
    token_endpoint_auth_methods_supported: Vec<&'static str>,
}

async fn auth_server_metadata(State(state): State<Arc<OAuthState>>) -> Json<AuthServerMetadata> {
    Json(AuthServerMetadata {
        issuer: state.public_base_url.clone(),
        authorization_endpoint: format!("{}/oauth/authorize", state.public_base_url),
        token_endpoint: format!("{}/oauth/token", state.public_base_url),
        registration_endpoint: format!("{}/oauth/register", state.public_base_url),
        response_types_supported: vec!["code"],
        grant_types_supported: vec!["authorization_code", "refresh_token"],
        code_challenge_methods_supported: vec!["S256"],
        token_endpoint_auth_methods_supported: vec!["none", "client_secret_post", "client_secret_basic"],
    })
}

#[derive(Deserialize)]
struct RegisterRequest {
    #[serde(default)]
    redirect_uris: Vec<String>,
    #[serde(default)]
    client_name: Option<String>,
}

#[derive(Serialize)]
struct RegisterResponse {
    client_id: String,
    redirect_uris: Vec<String>,
    token_endpoint_auth_method: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    client_name: Option<String>,
}

async fn register_client(
    State(state): State<Arc<OAuthState>>,
    Json(req): Json<RegisterRequest>,
) -> (StatusCode, Json<RegisterResponse>) {
    let client_id = format!("mcp_{}", random_token(16));
    let redirect_uris = req.redirect_uris.clone();
    {
        let mut clients = state.clients.lock().unwrap_or_else(|e| e.into_inner());
        clients.insert(
            client_id.clone(),
            RegisteredClient {
                redirect_uris: redirect_uris.clone(),
                client_secret: None,
            },
        );
    }
    (
        StatusCode::CREATED,
        Json(RegisterResponse {
            client_id,
            redirect_uris,
            token_endpoint_auth_method: "none",
            client_name: req.client_name,
        }),
    )
}

#[derive(Deserialize)]
struct AuthorizeQuery {
    client_id: String,
    redirect_uri: String,
    #[serde(default)]
    state: Option<String>,
    #[serde(default)]
    code_challenge: Option<String>,
    #[serde(default)]
    code_challenge_method: Option<String>,
}

async fn authorize_get(Query(q): Query<AuthorizeQuery>) -> Html<String> {
    let html = render_authorize_html(
        &q.client_id,
        &q.redirect_uri,
        q.state.as_deref().unwrap_or(""),
        q.code_challenge.as_deref().unwrap_or(""),
        q.code_challenge_method.as_deref().unwrap_or("S256"),
        None,
    );
    Html(html)
}

#[derive(Deserialize)]
struct AuthorizeForm {
    client_id: String,
    redirect_uri: String,
    #[serde(default)]
    state: String,
    #[serde(default)]
    code_challenge: String,
    #[serde(default)]
    code_challenge_method: String,
    secure_key: String,
}

async fn authorize_post(
    State(state): State<Arc<OAuthState>>,
    Form(form): Form<AuthorizeForm>,
) -> Response {
    if !state.kiem_tra_secure_key(form.secure_key.trim()) {
        let html = render_authorize_html(
            &form.client_id,
            &form.redirect_uri,
            &form.state,
            &form.code_challenge,
            &form.code_challenge_method,
            Some("Secure Key không đúng. Vui lòng kiểm tra lại mcp_config.toml."),
        );
        return (StatusCode::UNAUTHORIZED, Html(html)).into_response();
    }

    let challenge = if form.code_challenge.trim().is_empty() {
        None
    } else {
        Some(form.code_challenge.trim().to_string())
    };
    let code = state.tao_code(form.client_id, form.redirect_uri.clone(), challenge);

    let sep = if form.redirect_uri.contains('?') { '&' } else { '?' };
    let mut dest = format!("{}{}code={}", form.redirect_uri, sep, url_encode(&code));
    if !form.state.is_empty() {
        dest.push_str("&state=");
        dest.push_str(&url_encode(&form.state));
    }
    Redirect::to(&dest).into_response()
}

#[derive(Deserialize)]
struct TokenForm {
    grant_type: String,
    #[serde(default)]
    code: Option<String>,
    #[serde(default)]
    redirect_uri: Option<String>,
    #[serde(default)]
    client_id: Option<String>,
    #[serde(default)]
    client_secret: Option<String>,
    #[serde(default)]
    code_verifier: Option<String>,
    #[serde(default)]
    refresh_token: Option<String>,
}

#[derive(Serialize)]
struct TokenResponse {
    access_token: String,
    token_type: &'static str,
    expires_in: u64,
    refresh_token: String,
}

#[derive(Serialize)]
struct TokenError {
    error: &'static str,
}

async fn token_post(
    State(state): State<Arc<OAuthState>>,
    headers: HeaderMap,
    Form(form): Form<TokenForm>,
) -> Response {
    let (basic_id, basic_secret) = parse_basic_auth(&headers);
    let cid = form.client_id.as_deref().or(basic_id.as_deref());
    let csec = form.client_secret.as_deref().or(basic_secret.as_deref());

    if !state.kiem_tra_client_secret(cid, csec) {
        return (StatusCode::UNAUTHORIZED, Json(TokenError { error: "invalid_client" })).into_response();
    }

    let res = match form.grant_type.as_str() {
        "authorization_code" => {
            let Some(code) = form.code.as_deref() else {
                return (StatusCode::BAD_REQUEST, Json(TokenError { error: "invalid_request" })).into_response();
            };
            state.doi_code_lay_token(
                code,
                cid,
                form.redirect_uri.as_deref(),
                form.code_verifier.as_deref(),
            )
        }
        "refresh_token" => {
            let Some(rt) = form.refresh_token.as_deref() else {
                return (StatusCode::BAD_REQUEST, Json(TokenError { error: "invalid_request" })).into_response();
            };
            state.lam_moi_token(rt)
        }
        _ => Err("unsupported_grant_type"),
    };

    match res {
        Ok((access_token, refresh_token)) => (
            StatusCode::OK,
            Json(TokenResponse {
                access_token,
                token_type: "Bearer",
                expires_in: ACCESS_TTL_SECS,
                refresh_token,
            }),
        )
            .into_response(),
        Err(err) => (StatusCode::BAD_REQUEST, Json(TokenError { error: err })).into_response(),
    }
}

fn kiem_tra_pkce_s256(verifier: &str, expected_challenge: &str) -> bool {
    let digest = Sha256::digest(verifier.as_bytes());
    let computed = URL_SAFE_NO_PAD.encode(digest);
    computed == expected_challenge
}

fn parse_basic_auth(headers: &HeaderMap) -> (Option<String>, Option<String>) {
    let Some(raw) = headers
        .get(AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.strip_prefix("Basic "))
    else {
        return (None, None);
    };
    let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(raw.trim()) else {
        return (None, None);
    };
    let Ok(text) = String::from_utf8(bytes) else {
        return (None, None);
    };
    match text.split_once(':') {
        Some((id, sec)) => (Some(id.to_string()), Some(sec.to_string())),
        None => (Some(text), None),
    }
}

fn random_token(num_bytes: usize) -> String {
    let mut buf = vec![0u8; num_bytes];
    OsRng.fill_bytes(&mut buf);
    URL_SAFE_NO_PAD.encode(buf)
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn render_authorize_html(
    client_id: &str,
    redirect_uri: &str,
    state: &str,
    code_challenge: &str,
    code_challenge_method: &str,
    error_msg: Option<&str>,
) -> String {
    let err_block = error_msg
        .map(|e| format!("<p style=\"color:#c62828;font-weight:600;\">{}</p>", html_escape(e)))
        .unwrap_or_default();

    format!(
        "<!doctype html><html lang=\"vi\"><head><meta charset=\"utf-8\"><title>Xác nhận kết nối MCP</title></head>\
        <body style=\"font-family:Arial,sans-serif;max-width:420px;margin:48px auto;padding:24px;border:1px solid #ddd;border-radius:8px;\">\
        <h2>Kết nối MCP Máy Chủ</h2>\
        <p>Nhập <code>secure_key</code> từ <code>mcp_config.toml</code> để cấp quyền truy cập cho client <b>{}</b>.</p>\
        {err_block}\
        <form method=\"post\" action=\"/oauth/authorize\">\
        <input type=\"hidden\" name=\"client_id\" value=\"{}\">\
        <input type=\"hidden\" name=\"redirect_uri\" value=\"{}\">\
        <input type=\"hidden\" name=\"state\" value=\"{}\">\
        <input type=\"hidden\" name=\"code_challenge\" value=\"{}\">\
        <input type=\"hidden\" name=\"code_challenge_method\" value=\"{}\">\
        <label style=\"display:block;margin-bottom:8px;\">Secure Key:</label>\
        <input type=\"password\" name=\"secure_key\" required autofocus style=\"width:100%;padding:8px;margin-bottom:12px;box-sizing:border-box;\">\
        <button type=\"submit\" style=\"width:100%;padding:10px;background:#1a365d;color:#fff;border:0;border-radius:4px;cursor:pointer;\">Cho phép kết nối</button>\
        </form></body></html>",
        html_escape(client_id),
        html_escape(client_id),
        html_escape(redirect_uri),
        html_escape(state),
        html_escape(code_challenge),
        html_escape(code_challenge_method),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_oauth_pkce_s256_va_cap_access_token() {
        let state = OAuthState::new(
            "https://ci.example.com".into(),
            "test-secret-key-du-dai-it-nhat-24-ky-tu".into(),
            None,
            None,
        );
        let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
        let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));

        let code = state.tao_code(
            "client_1".into(),
            "https://gemini.google.com/callback".into(),
            Some(challenge),
        );

        // Sai code_verifier bị từ chối (nhưng code đã bị tiêu hủy sau 1 lần thử)
        assert!(state
            .doi_code_lay_token(
                &code,
                Some("client_1"),
                Some("https://gemini.google.com/callback"),
                Some("wrong-verifier"),
            )
            .is_err());

        // Cấp code mới và đổi bằng đúng verifier -> nhận access_token + refresh_token
        let challenge2 = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
        let code2 = state.tao_code(
            "client_1".into(),
            "https://gemini.google.com/callback".into(),
            Some(challenge2),
        );
        let (access, refresh) = state
            .doi_code_lay_token(
                &code2,
                Some("client_1"),
                Some("https://gemini.google.com/callback"),
                Some(verifier),
            )
            .unwrap();

        assert!(state.kiem_tra_access_token(&access));
        assert!(!state.kiem_tra_access_token("token-gia"));

        // Kiểm tra refresh_token hoạt động
        let (access2, _) = state.lam_moi_token(&refresh).unwrap();
        assert!(state.kiem_tra_access_token(&access2));
    }
}
