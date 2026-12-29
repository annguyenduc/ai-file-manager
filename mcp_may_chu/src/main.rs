//! Điểm vào của `mcp_may_chu`: khởi chạy chỉ mục `tim::ChiMuc` trong phạm vi `allow_dirs`
//! và phục vụ Streamable HTTP MCP tại `/mcp` phía sau middleware xác thực Secure Key.

mod cau_hinh;
mod cong_cu;
mod oauth;
mod sao_luu;
mod xac_thuc;

use axum::{middleware, routing::get, Router};
use cau_hinh::PolicyEngine;
use cong_cu::McpFileServer;
use oauth::OAuthState;
use rmcp::transport::streamable_http_server::{
    session::local::LocalSessionManager, StreamableHttpServerConfig, StreamableHttpService,
};
use std::path::PathBuf;
use std::sync::Arc;
use tracing_subscriber::EnvFilter;
use xac_thuc::TrangThaiXacThuc;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_env_filter(EnvFilter::from_default_env().add_directive("info".parse()?))
        .init();

    let duong_dan_cau_hinh = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("mcp_config.toml"));

    let policy = Arc::new(PolicyEngine::tu_tep(&duong_dan_cau_hinh).map_err(|e| {
        eprintln!("[LỖI CẤU HÌNH] {e}");
        e
    })?);

    // Khởi chạy chỉ mục nội dung SQLite FTS5 cạnh TIMCAY01 và nối kênh sự kiện NTFS USN Journal
    let mut cau_hinh_tim = tim::CauHinh::default();
    let cac_goc = policy.cac_goc_cho_phep();
    let db_fts5 = cau_hinh_tim.thu_muc_luu.join("noi_dung_fts5.db");
    let (chi_muc_noi_dung, kenh_noi_dung) = tim::fts5::ChiMucNoiDung::mo(db_fts5.clone(), cac_goc.clone());
    let chi_muc_noi_dung = Arc::new(chi_muc_noi_dung);

    // Khởi chạy chỉ mục `tim::ChiMuc` CHỈ trên các thư mục được phép trong allow_dirs
    cau_hinh_tim.cac_goc = cac_goc;
    cau_hinh_tim.kenh_noi_dung = Some(kenh_noi_dung);
    let chi_muc = Arc::new(tim::ChiMuc::mo(cau_hinh_tim));

    let mcp_server = McpFileServer::new(policy.clone(), chi_muc.clone(), chi_muc_noi_dung.clone());

    // Stateless Streamable HTTP giúp tương thích mượt với Gemini Web / ChatGPT / nhiều client
    let http_config = StreamableHttpServerConfig::default()
        .with_legacy_session_mode(false)
        .with_json_response(true);

    let mcp_service = StreamableHttpService::new(
        move || Ok(mcp_server.clone()),
        LocalSessionManager::default().into(),
        http_config,
    );

    let public_base_url = policy.public_base_url();
    let oauth_state = Arc::new(OAuthState::new(
        public_base_url.clone(),
        policy.cau_hinh.secure_key.clone(),
        policy.cau_hinh.oauth_client_id.clone(),
        policy.cau_hinh.oauth_client_secret.clone(),
    ));

    let trang_thai_auth = TrangThaiXacThuc {
        secure_key: Arc::new(policy.cau_hinh.secure_key.clone()),
        public_base_url: Arc::new(public_base_url.clone()),
        oauth: oauth_state.clone(),
    };

    let mcp_router = Router::new()
        .nest_service("/mcp", mcp_service)
        .layer(middleware::from_fn_with_state(
            trang_thai_auth,
            xac_thuc::kiem_tra_khoa,
        ));

    let app = Router::new()
        .route("/health", get(|| async { "ok" }))
        .merge(oauth::router(oauth_state))
        .merge(mcp_router);

    let bind_addr = &policy.cau_hinh.bind_addr;
    tracing::info!("Đang lắng nghe MCP Streamable HTTP tại http://{bind_addr}/mcp");
    tracing::info!("Public Base URL (OAuth): {public_base_url}");
    tracing::info!("Thư mục cho phép: {:?}", policy.cac_goc_cho_phep());
    tracing::info!("Chỉ mục nội dung FTS5: {}", db_fts5.display());

    let listener = tokio::net::TcpListener::bind(bind_addr).await?;
    axum::serve(listener, app).await?;

    chi_muc.dong();
    chi_muc_noi_dung.dong();
    Ok(())
}
