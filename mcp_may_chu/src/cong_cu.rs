//! Khai báo các MCP Tools nối trực tiếp vào `loi` (liệt kê) và `tim` (tìm tệp tức thì + đọc nội dung Office/PDF/text).

use crate::cau_hinh::PolicyEngine;
use rmcp::{
    handler::server::{router::tool::ToolRouter, wrapper::Parameters},
    model::{CallToolResult, Content, Implementation, ServerCapabilities, ServerInfo},
    tool, tool_handler, tool_router, ServerHandler,
};
use schemars::JsonSchema;
use serde::Deserialize;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

#[derive(Clone)]
pub struct McpFileServer {
    policy: Arc<PolicyEngine>,
    chi_muc: Arc<tim::ChiMuc>,
    tool_router: ToolRouter<Self>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ThamSoLietKe {
    /// Đường dẫn tuyệt đối tới thư mục cần liệt kê (phải nằm trong allow_dirs).
    pub duong_dan: String,
    /// Có hiện tệp ẩn hay không (mặc định: false).
    #[serde(default)]
    pub hien_an: bool,
    /// Số mục tối đa trả về (mặc định: 200).
    #[serde(default = "mac_dinh_200")]
    pub gioi_han: usize,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ThamSoTimTep {
    /// Từ khóa tìm theo tên tệp/thư mục (hỗ trợ không dấu kiểu Everything).
    pub truy_van: String,
    /// Giới hạn trong một thư mục cụ thể (tùy chọn). Để trống để tìm trên toàn bộ allow_dirs.
    pub thu_muc: Option<String>,
    /// Số kết quả tối đa (mặc định: 50, tối đa: 200).
    #[serde(default = "mac_dinh_50")]
    pub gioi_han: usize,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ThamSoDocTep {
    /// Đường dẫn tuyệt đối tới tệp cần đọc (hỗ trợ code/text, DOCX, XLSX, PPTX, PDF, RTF...).
    pub duong_dan: String,
    /// Dòng bắt đầu (tính từ 1, mặc định: 1).
    #[serde(default = "mac_dinh_1")]
    pub tu_dong: usize,
    /// Số dòng tối đa muốn đọc mỗi lượt (mặc định: 200).
    #[serde(default = "mac_dinh_200")]
    pub so_dong: usize,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ThamSoTimNoiDung {
    /// Đường dẫn thư mục cần quét nội dung (phải nằm trong allow_dirs).
    pub thu_muc: String,
    /// Chuỗi cần tìm bên trong nội dung tệp (không phân biệt hoa/thường và dấu).
    pub tu_khoa: String,
    /// Số tệp khớp tối đa trả về (mặc định: 30).
    #[serde(default = "mac_dinh_30")]
    pub gioi_han: usize,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ThamSoChayLenh {
    /// Tên chương trình trong allow_commands (ví dụ: "git", "cargo", "rg").
    pub chuong_trinh: String,
    /// Danh sách tham số truyền trực tiếp (không chạy qua cmd/powershell).
    #[serde(default)]
    pub tham_so: Vec<String>,
    /// Thư mục làm việc (phải nằm trong allow_dirs).
    pub thu_muc_lam_viec: String,
}

fn mac_dinh_1() -> usize {
    1
}
fn mac_dinh_30() -> usize {
    30
}
fn mac_dinh_50() -> usize {
    50
}
fn mac_dinh_200() -> usize {
    200
}

fn tra_loi_loi(msg: impl Into<String>) -> CallToolResult {
    CallToolResult::error(vec![Content::text(msg.into())])
}

fn tra_loi_ok(msg: impl Into<String>) -> CallToolResult {
    CallToolResult::success(vec![Content::text(msg.into())])
}

#[tool_router]
impl McpFileServer {
    pub fn new(policy: Arc<PolicyEngine>, chi_muc: Arc<tim::ChiMuc>) -> Self {
        Self {
            policy,
            chi_muc,
            tool_router: Self::tool_router(),
        }
    }

    #[tool(description = "Kiểm tra trạng thái chỉ mục tìm kiếm tức thì và danh sách thư mục được phép truy cập.")]
    async fn trang_thai_chi_muc(&self) -> CallToolResult {
        if let Err(e) = self.policy.kiem_tra_tool("trang_thai_chi_muc") {
            return tra_loi_loi(e);
        }
        let trang_thai = format!("{:?}", self.chi_muc.trang_thai());
        let allow_dirs: Vec<String> = self
            .policy
            .cac_goc_cho_phep()
            .iter()
            .map(|p| p.display().to_string())
            .collect();
        self.policy.ghi_nhat_ky("trang_thai_chi_muc", "", "ok");
        tra_loi_ok(
            serde_json::json!({
                "trang_thai_chi_muc": trang_thai,
                "allow_dirs": allow_dirs,
                "enabled_tools": self.policy.cau_hinh.enabled_tools,
            })
            .to_string(),
        )
    }

    #[tool(description = "Liệt kê tệp và thư mục con trong một thư mục được phép (chỉ đọc, dùng lõi `loi::liet_ke`).")]
    async fn liet_ke_thu_muc(&self, Parameters(p): Parameters<ThamSoLietKe>) -> CallToolResult {
        if let Err(e) = self.policy.kiem_tra_tool("liet_ke_thu_muc") {
            return tra_loi_loi(e);
        }
        let duong_dan = match self.policy.kiem_tra_duong_dan(&p.duong_dan) {
            Ok(d) => d,
            Err(e) => {
                self.policy.ghi_nhat_ky("liet_ke_thu_muc", &p.duong_dan, "denied");
                return tra_loi_loi(e);
            }
        };

        let policy = self.policy.clone();
        let hien_an = p.hien_an;
        let gioi_han = p.gioi_han.clamp(1, 1000);
        let dir_clone = duong_dan.clone();

        let res = tokio::task::spawn_blocking(move || {
            let ds = loi::liet_ke(&dir_clone).map_err(|e| e.to_string())?;
            let mut muc_ra = Vec::new();
            for m in ds {
                if !hien_an && m.an {
                    continue;
                }
                let day_du = dir_clone.join(&m.ten);
                if policy.la_duong_dan_bi_chan(&day_du) {
                    continue;
                }
                muc_ra.push(serde_json::json!({
                    "ten": m.ten,
                    "la_thu_muc": m.la_thu_muc,
                    "kich_thuoc": m.kich_thuoc,
                    "ngay_sua": m.ngay_sua,
                    "loai": m.loai,
                }));
                if muc_ra.len() >= gioi_han {
                    break;
                }
            }
            Ok::<_, String>(muc_ra)
        })
        .await;

        match res {
            Ok(Ok(muc_ra)) => {
                self.policy
                    .ghi_nhat_ky("liet_ke_thu_muc", &duong_dan.display().to_string(), "ok");
                tra_loi_ok(
                    serde_json::json!({
                        "thu_muc": duong_dan.display().to_string(),
                        "so_luong": muc_ra.len(),
                        "muc": muc_ra,
                    })
                    .to_string(),
                )
            }
            Ok(Err(e)) => tra_loi_loi(e),
            Err(e) => tra_loi_loi(format!("Lỗi luồng nền: {e}")),
        }
    }

    #[tool(description = "Tìm kiếm tệp và thư mục tức thì theo tên (kiểu Everything) trong phạm vi allow_dirs.")]
    async fn tim_tep(&self, Parameters(p): Parameters<ThamSoTimTep>) -> CallToolResult {
        if let Err(e) = self.policy.kiem_tra_tool("tim_tep") {
            return tra_loi_loi(e);
        }

        let thu_muc_loc = match &p.thu_muc {
            Some(tm) if !tm.trim().is_empty() => match self.policy.kiem_tra_duong_dan(tm) {
                Ok(d) => Some(d),
                Err(e) => {
                    self.policy.ghi_nhat_ky("tim_tep", tm, "denied");
                    return tra_loi_loi(e);
                }
            },
            _ => None,
        };

        let chi_muc = self.chi_muc.clone();
        let policy = self.policy.clone();
        let truy_van = p.truy_van.clone();
        let gioi_han = p.gioi_han.clamp(1, 200);

        let res = tokio::task::spawn_blocking(move || {
            let kq = if let Some(tm) = &thu_muc_loc {
                chi_muc
                    .tim_trong(&truy_van, gioi_han * 2, tm, false)
                    .unwrap_or_else(|| chi_muc.tim(&truy_van, gioi_han * 2))
            } else {
                chi_muc.tim(&truy_van, gioi_han * 2)
            };

            let mut hop_le = Vec::new();
            for m in kq.muc {
                if !policy.la_duong_dan_bi_chan(&m.duong_dan) {
                    hop_le.push(serde_json::json!({
                        "duong_dan": m.duong_dan.display().to_string(),
                        "la_thu_muc": m.la_thu_muc,
                    }));
                    if hop_le.len() >= gioi_han {
                        break;
                    }
                }
            }
            (hop_le, kq.tong_so, kq.thoi_gian.as_millis())
        })
        .await;

        match res {
            Ok((hop_le, tong_so, ms)) => {
                self.policy.ghi_nhat_ky("tim_tep", &p.truy_van, "ok");
                tra_loi_ok(
                    serde_json::json!({
                        "truy_van": p.truy_van,
                        "so_ket_qua_tra_ve": hop_le.len(),
                        "tong_so_khop": tong_so,
                        "thoi_gian_ms": ms,
                        "ket_qua": hop_le,
                    })
                    .to_string(),
                )
            }
            Err(e) => tra_loi_loi(format!("Lỗi luồng tìm kiếm: {e}")),
        }
    }

    #[tool(description = "Đọc nội dung văn bản của tệp (mã nguồn, Markdown, DOCX, XLSX, PPTX, PDF...) có phân trang theo dòng.")]
    async fn doc_tep(&self, Parameters(p): Parameters<ThamSoDocTep>) -> CallToolResult {
        if let Err(e) = self.policy.kiem_tra_tool("doc_tep") {
            return tra_loi_loi(e);
        }
        let duong_dan = match self.policy.kiem_tra_duong_dan(&p.duong_dan) {
            Ok(d) => d,
            Err(e) => {
                self.policy.ghi_nhat_ky("doc_tep", &p.duong_dan, "denied");
                return tra_loi_loi(e);
            }
        };

        let max_bytes = self.policy.cau_hinh.max_read_bytes;
        let tu_dong = p.tu_dong.max(1);
        let so_dong = p.so_dong.clamp(1, 500);
        let path_clone = duong_dan.clone();

        let res = tokio::task::spawn_blocking(move || {
            let chu = tim::noi_dung::doc_chu(&path_clone).ok_or_else(|| {
                "Không thể trích xuất văn bản (tệp nhị phân hoặc không đọc được).".to_string()
            })?;

            let tat_ca_dong: Vec<&str> = chu.lines().collect();
            let tong_dong = tat_ca_dong.len();
            let bat_dau = (tu_dong - 1).min(tong_dong);
            let ket_thuc = (bat_dau + so_dong).min(tong_dong);

            let mut out = String::new();
            for (idx, line) in tat_ca_dong[bat_dau..ket_thuc].iter().enumerate() {
                let dong_so = bat_dau + idx + 1;
                let them = format!("{dong_so}: {line}\n");
                if out.len() + them.len() > max_bytes {
                    out.push_str("\n...[ĐÃ CẮT DO VƯỢT GIỚI HẠN max_read_bytes]...");
                    break;
                }
                out.push_str(&them);
            }

            Ok::<_, String>((out, tong_dong, bat_dau + 1, ket_thuc))
        })
        .await;

        match res {
            Ok(Ok((noi_dung, tong_dong, tu, den))) => {
                self.policy
                    .ghi_nhat_ky("doc_tep", &duong_dan.display().to_string(), "ok");
                tra_loi_ok(format!(
                    "Tệp: {}\nHiển thị dòng {tu}..{den} / tổng {tong_dong} dòng:\n\n{noi_dung}",
                    duong_dan.display()
                ))
            }
            Ok(Err(e)) => tra_loi_loi(e),
            Err(e) => tra_loi_loi(format!("Lỗi luồng đọc tệp: {e}")),
        }
    }

    #[tool(description = "Tìm tệp chứa từ khóa trong nội dung (hỗ trợ cả Office/PDF/code) bên trong một thư mục được phép.")]
    async fn tim_noi_dung(&self, Parameters(p): Parameters<ThamSoTimNoiDung>) -> CallToolResult {
        if let Err(e) = self.policy.kiem_tra_tool("tim_noi_dung") {
            return tra_loi_loi(e);
        }
        let thu_muc = match self.policy.kiem_tra_duong_dan(&p.thu_muc) {
            Ok(d) => d,
            Err(e) => {
                self.policy.ghi_nhat_ky("tim_noi_dung", &p.thu_muc, "denied");
                return tra_loi_loi(e);
            }
        };

        let policy = self.policy.clone();
        let tu_khoa_gap: Vec<String> = p
            .tu_khoa
            .split_whitespace()
            .map(loi::bo_dau::gap)
            .filter(|s| !s.is_empty())
            .collect();
        if tu_khoa_gap.is_empty() {
            return tra_loi_loi("Từ khóa tìm kiếm không được để trống.");
        }

        let gioi_han = p.gioi_han.clamp(1, 100);
        let dir_clone = thu_muc.clone();

        let res = tokio::task::spawn_blocking(move || {
            let mut ngan_xep: Vec<PathBuf> = vec![dir_clone];
            let mut khop: Vec<String> = Vec::new();
            let mut da_quet: usize = 0;

            while let Some(dir) = ngan_xep.pop() {
                if khop.len() >= gioi_han || da_quet >= 2000 {
                    break;
                }
                let Ok(entries) = std::fs::read_dir(&dir) else {
                    continue;
                };
                for entry in entries.flatten() {
                    let path = entry.path();
                    if policy.la_duong_dan_bi_chan(&path) {
                        continue;
                    }
                    if path.is_dir() {
                        ngan_xep.push(path);
                    } else {
                        da_quet += 1;
                        if tim::noi_dung::tep_chua(&path, &tu_khoa_gap) {
                            khop.push(path.display().to_string());
                            if khop.len() >= gioi_han {
                                break;
                            }
                        }
                    }
                }
            }
            (khop, da_quet)
        })
        .await;

        match res {
            Ok((khop, da_quet)) => {
                self.policy.ghi_nhat_ky(
                    "tim_noi_dung",
                    &format!("{} :: {}", thu_muc.display(), p.tu_khoa),
                    "ok",
                );
                tra_loi_ok(
                    serde_json::json!({
                        "thu_muc": thu_muc.display().to_string(),
                        "tu_khoa": p.tu_khoa,
                        "so_tep_da_quet": da_quet,
                        "ket_qua": khop,
                    })
                    .to_string(),
                )
            }
            Err(e) => tra_loi_loi(format!("Lỗi luồng quét nội dung: {e}")),
        }
    }

    #[tool(description = "Chạy lệnh CLI trong danh sách allow_commands (tắt mặc định, không dùng shell trung gian, timeout 15s).")]
    async fn chay_lenh(&self, Parameters(p): Parameters<ThamSoChayLenh>) -> CallToolResult {
        if let Err(e) = self.policy.kiem_tra_tool("chay_lenh") {
            return tra_loi_loi(e);
        }
        if let Err(e) = self.policy.kiem_tra_lenh(&p.chuong_trinh, &p.tham_so) {
            self.policy.ghi_nhat_ky("chay_lenh", &p.chuong_trinh, "denied");
            return tra_loi_loi(e);
        }
        let cwd = match self.policy.kiem_tra_duong_dan(&p.thu_muc_lam_viec) {
            Ok(d) => d,
            Err(e) => {
                self.policy.ghi_nhat_ky("chay_lenh", &p.thu_muc_lam_viec, "denied");
                return tra_loi_loi(e);
            }
        };

        let fut = tokio::process::Command::new(&p.chuong_trinh)
            .args(&p.tham_so)
            .current_dir(&cwd)
            .output();

        match tokio::time::timeout(Duration::from_secs(15), fut).await {
            Ok(Ok(out)) => {
                let stdout = String::from_utf8_lossy(&out.stdout);
                let stderr = String::from_utf8_lossy(&out.stderr);
                let status = out.status.code().unwrap_or(-1);
                self.policy.ghi_nhat_ky(
                    "chay_lenh",
                    &format!("{} {:?} @ {}", p.chuong_trinh, p.tham_so, cwd.display()),
                    &format!("exit={status}"),
                );
                tra_loi_ok(format!(
                    "exit_code: {status}\n--- stdout ---\n{stdout}\n--- stderr ---\n{stderr}"
                ))
            }
            Ok(Err(e)) => tra_loi_loi(format!("Không chạy được lệnh '{}': {e}", p.chuong_trinh)),
            Err(_) => tra_loi_loi("Lệnh bị hủy do vượt quá thời gian chờ 15 giây."),
        }
    }
}

#[tool_handler]
impl ServerHandler for McpFileServer {
    fn get_info(&self) -> ServerInfo {
        ServerInfo {
            instructions: Some(
                "Remote MCP server tích hợp trực tiếp lõi ai-file-manager (loi + tim). \
                 Mọi truy cập bị giới hạn trong allow_dirs và ghi nhật ký kiểm toán."
                    .into(),
            ),
            capabilities: ServerCapabilities::builder().enable_tools().build(),
            server_info: Implementation {
                name: "ai-file-manager-mcp".into(),
                version: env!("CARGO_PKG_VERSION").into(),
            },
            ..Default::default()
        }
    }
}
