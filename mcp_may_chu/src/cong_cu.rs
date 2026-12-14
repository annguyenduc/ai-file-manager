//! Khai báo các MCP Tools nối trực tiếp vào `loi` (liệt kê) và `tim` (tìm tệp tức thì + đọc nội dung Office/PDF/text).

use crate::cau_hinh::PolicyEngine;
use base64::Engine as _;
use rmcp::{
    handler::server::{router::tool::ToolRouter, wrapper::Parameters},
    model::{CallToolResult, ContentBlock, Implementation, ServerCapabilities, ServerConfig},
    tool, tool_handler, tool_router, ServerHandler,
};
use schemars::JsonSchema;
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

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
    /// Thư mục làm việc (phải nằm trong writable_dirs).
    pub thu_muc_lam_viec: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ThamSoGhiTep {
    /// Đường dẫn tuyệt đối tới tệp cần ghi (phải nằm trong writable_dirs).
    pub duong_dan: String,
    /// Nội dung văn bản UTF-8 cần ghi.
    pub noi_dung: String,
    /// Tự động tạo thư mục cha nếu chưa tồn tại (mặc định: false).
    #[serde(default)]
    pub tao_thu_muc_cha: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ThamSoVaTep {
    /// Đường dẫn tuyệt đối tới tệp cần vá (phải nằm trong writable_dirs).
    pub duong_dan: String,
    /// Đoạn văn bản gốc cần tìm để thay thế.
    pub doan_cu: String,
    /// Đoạn văn bản mới thay thế vào.
    pub doan_moi: String,
    /// Thay tất cả vị trí khớp hay chỉ cho phép khớp duy nhất 1 vị trí (mặc định: false).
    #[serde(default)]
    pub thay_tat_ca: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ThamSoTaoThuMuc {
    /// Đường dẫn tuyệt đối tới thư mục cần tạo (phải nằm trong writable_dirs).
    pub duong_dan: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ThamSoDiChuyen {
    /// Đường dẫn nguồn cần di chuyển/đổi tên (phải nằm trong writable_dirs, không phải thư mục gốc).
    pub nguon: String,
    /// Đường dẫn đích (phải nằm trong writable_dirs).
    pub dich: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ThamSoXoaTep {
    /// Đường dẫn tệp hoặc thư mục cần xóa (phải nằm trong writable_dirs, không phải thư mục gốc).
    pub duong_dan: String,
    /// Cho phép xóa đệ quy thư mục con (mặc định: false).
    #[serde(default)]
    pub de_quy: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ThamSoDocAnh {
    /// Đường dẫn tuyệt đối tới tệp ảnh PNG/JPEG/WebP/GIF (phải nằm trong allow_dirs, tối đa 5 MB).
    pub duong_dan: String,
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
    CallToolResult::error(vec![ContentBlock::text(msg.into())])
}

fn tra_loi_ok(msg: impl Into<String>) -> CallToolResult {
    CallToolResult::success(vec![ContentBlock::text(msg.into())])
}

/// Ghi tệp an toàn (atomic) qua tệp tạm nằm cùng thư mục rồi rename.
fn ghi_tep_atomic(dich: &Path, du_lieu: &[u8]) -> Result<(), String> {
    let parent = dich
        .parent()
        .ok_or_else(|| format!("Không xác định được thư mục cha của '{}'.", dich.display()))?;
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp = parent.join(format!(".mcp_tmp_{}_{}.tmp", std::process::id(), nanos));

    if let Err(e) = std::fs::write(&tmp, du_lieu) {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("Không ghi được tệp tạm: {e}"));
    }
    if let Err(e) = std::fs::rename(&tmp, dich) {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("Không thể đổi tên tệp tạm sang đích: {e}"));
    }
    Ok(())
}

/// Cắt chuỗi theo giới hạn byte tối đa, giữ nguyên ranh giới ký tự UTF-8.
fn cat_chuoi_theo_byte(s: &str, max_bytes: usize) -> (String, bool) {
    if s.len() <= max_bytes {
        return (s.to_string(), false);
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    let mut out = s[..end].to_string();
    out.push_str("\n...[ĐÃ CẮT NGẮN DO VƯỢT max_command_output_bytes]...");
    (out, true)
}

/// Xác thực định dạng ảnh theo magic bytes (PNG/JPEG/WebP/GIF).
fn nhan_dien_mime_anh(bytes: &[u8]) -> Option<&'static str> {
    if bytes.len() >= 8 && &bytes[0..8] == b"\x89PNG\r\n\x1a\n" {
        return Some("image/png");
    }
    if bytes.len() >= 3 && bytes[0] == 0xFF && bytes[1] == 0xD8 && bytes[2] == 0xFF {
        return Some("image/jpeg");
    }
    if bytes.len() >= 6 && (&bytes[0..6] == b"GIF87a" || &bytes[0..6] == b"GIF89a") {
        return Some("image/gif");
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Some("image/webp");
    }
    None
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

    #[tool(description = "Ghi toàn bộ nội dung văn bản UTF-8 vào tệp trong vùng writable_dirs (ghi atomic qua tệp tạm).")]
    async fn ghi_tep(&self, Parameters(p): Parameters<ThamSoGhiTep>) -> CallToolResult {
        if let Err(e) = self.policy.kiem_tra_tool("ghi_tep") {
            return tra_loi_loi(e);
        }
        let duong_dan = match self.policy.kiem_tra_duong_dan_ghi(&p.duong_dan) {
            Ok(d) => d,
            Err(e) => {
                self.policy.ghi_nhat_ky("ghi_tep", &p.duong_dan, "denied");
                return tra_loi_loi(e);
            }
        };
        let max_bytes = self.policy.cau_hinh.max_write_bytes;
        if p.noi_dung.len() > max_bytes {
            self.policy.ghi_nhat_ky("ghi_tep", &duong_dan.display().to_string(), "denied_size");
            return tra_loi_loi(format!(
                "Nội dung vượt quá giới hạn `max_write_bytes` ({} > {max_bytes} bytes).",
                p.noi_dung.len()
            ));
        }

        let tao_cha = p.tao_thu_muc_cha;
        let bytes = p.noi_dung.into_bytes();
        let path_clone = duong_dan.clone();
        let res = tokio::task::spawn_blocking(move || {
            if let Some(parent) = path_clone.parent() {
                if !parent.exists() {
                    if tao_cha {
                        std::fs::create_dir_all(parent)
                            .map_err(|e| format!("Không tạo được thư mục cha: {e}"))?;
                    } else {
                        return Err(format!(
                            "Thư mục cha chưa tồn tại ('{}'). Hãy bật `tao_thu_muc_cha = true`.",
                            parent.display()
                        ));
                    }
                }
            }
            ghi_tep_atomic(&path_clone, &bytes)?;
            Ok::<_, String>(bytes.len())
        })
        .await;

        match res {
            Ok(Ok(so_byte)) => {
                self.policy
                    .ghi_nhat_ky("ghi_tep", &duong_dan.display().to_string(), "ok");
                tra_loi_ok(
                    serde_json::json!({
                        "duong_dan": duong_dan.display().to_string(),
                        "so_byte_da_ghi": so_byte,
                    })
                    .to_string(),
                )
            }
            Ok(Err(e)) => tra_loi_loi(e),
            Err(e) => tra_loi_loi(format!("Lỗi luồng ghi tệp: {e}")),
        }
    }

    #[tool(description = "Vá (tìm và thay thế) nội dung tệp trong vùng writable_dirs (ghi atomic, mặc định yêu cầu khớp duy nhất 1 vị trí).")]
    async fn va_tep(&self, Parameters(p): Parameters<ThamSoVaTep>) -> CallToolResult {
        if let Err(e) = self.policy.kiem_tra_tool("va_tep") {
            return tra_loi_loi(e);
        }
        if p.doan_cu.is_empty() {
            return tra_loi_loi("`doan_cu` không được để trống.");
        }
        let duong_dan = match self.policy.kiem_tra_duong_dan_ghi(&p.duong_dan) {
            Ok(d) => d,
            Err(e) => {
                self.policy.ghi_nhat_ky("va_tep", &p.duong_dan, "denied");
                return tra_loi_loi(e);
            }
        };

        let max_bytes = self.policy.cau_hinh.max_write_bytes;
        let path_clone = duong_dan.clone();
        let doan_cu = p.doan_cu;
        let doan_moi = p.doan_moi;
        let thay_tat_ca = p.thay_tat_ca;

        let res = tokio::task::spawn_blocking(move || {
            let goc = std::fs::read_to_string(&path_clone)
                .map_err(|e| format!("Không đọc được tệp '{}': {e}", path_clone.display()))?;
            let so_khop = goc.matches(&doan_cu).count();
            if so_khop == 0 {
                return Err("Không tìm thấy `doan_cu` trong tệp.".into());
            }
            if !thay_tat_ca && so_khop > 1 {
                return Err(format!(
                    "Tìm thấy {so_khop} vị trí khớp `doan_cu` (yêu cầu duy nhất 1 vị trí khi `thay_tat_ca = false`)."
                ));
            }
            let moi = if thay_tat_ca {
                goc.replace(&doan_cu, &doan_moi)
            } else {
                goc.replacen(&doan_cu, &doan_moi, 1)
            };
            if moi.len() > max_bytes {
                return Err(format!(
                    "Tệp sau khi vá vượt quá `max_write_bytes` ({} > {max_bytes} bytes).",
                    moi.len()
                ));
            }
            ghi_tep_atomic(&path_clone, moi.as_bytes())?;
            Ok::<_, String>((so_khop, moi.len()))
        })
        .await;

        match res {
            Ok(Ok((so_thay, so_byte))) => {
                self.policy
                    .ghi_nhat_ky("va_tep", &duong_dan.display().to_string(), "ok");
                tra_loi_ok(
                    serde_json::json!({
                        "duong_dan": duong_dan.display().to_string(),
                        "so_vi_tri_da_thay": so_thay,
                        "so_byte_sau_va": so_byte,
                    })
                    .to_string(),
                )
            }
            Ok(Err(e)) => tra_loi_loi(e),
            Err(e) => tra_loi_loi(format!("Lỗi luồng vá tệp: {e}")),
        }
    }

    #[tool(description = "Tạo thư mục (đệ quy) bên trong vùng writable_dirs.")]
    async fn tao_thu_muc(&self, Parameters(p): Parameters<ThamSoTaoThuMuc>) -> CallToolResult {
        if let Err(e) = self.policy.kiem_tra_tool("tao_thu_muc") {
            return tra_loi_loi(e);
        }
        let duong_dan = match self.policy.kiem_tra_duong_dan_ghi(&p.duong_dan) {
            Ok(d) => d,
            Err(e) => {
                self.policy.ghi_nhat_ky("tao_thu_muc", &p.duong_dan, "denied");
                return tra_loi_loi(e);
            }
        };

        let path_clone = duong_dan.clone();
        let res = tokio::task::spawn_blocking(move || {
            std::fs::create_dir_all(&path_clone)
                .map_err(|e| format!("Không tạo được thư mục '{}': {e}", path_clone.display()))
        })
        .await;

        match res {
            Ok(Ok(())) => {
                self.policy
                    .ghi_nhat_ky("tao_thu_muc", &duong_dan.display().to_string(), "ok");
                tra_loi_ok(
                    serde_json::json!({
                        "thu_muc": duong_dan.display().to_string(),
                        "trang_thai": "da_tao",
                    })
                    .to_string(),
                )
            }
            Ok(Err(e)) => tra_loi_loi(e),
            Err(e) => tra_loi_loi(format!("Lỗi luồng tạo thư mục: {e}")),
        }
    }

    #[tool(description = "Di chuyển hoặc đổi tên tệp/thư mục trong vùng writable_dirs (cấm di chuyển thư mục gốc).")]
    async fn di_chuyen(&self, Parameters(p): Parameters<ThamSoDiChuyen>) -> CallToolResult {
        if let Err(e) = self.policy.kiem_tra_tool("di_chuyen") {
            return tra_loi_loi(e);
        }
        let nguon = match self.policy.kiem_tra_duong_dan_ghi(&p.nguon) {
            Ok(d) => d,
            Err(e) => {
                self.policy.ghi_nhat_ky("di_chuyen", &p.nguon, "denied");
                return tra_loi_loi(e);
            }
        };
        if self.policy.la_goc_ghi(&nguon) {
            self.policy.ghi_nhat_ky("di_chuyen", &nguon.display().to_string(), "denied_root");
            return tra_loi_loi("Từ chối di chuyển chính thư mục gốc trong `writable_dirs`.");
        }
        let dich = match self.policy.kiem_tra_duong_dan_ghi(&p.dich) {
            Ok(d) => d,
            Err(e) => {
                self.policy.ghi_nhat_ky("di_chuyen", &p.dich, "denied");
                return tra_loi_loi(e);
            }
        };

        let n_clone = nguon.clone();
        let d_clone = dich.clone();
        let res = tokio::task::spawn_blocking(move || {
            std::fs::rename(&n_clone, &d_clone).map_err(|e| {
                format!(
                    "Không di chuyển được '{}' sang '{}': {e}",
                    n_clone.display(),
                    d_clone.display()
                )
            })
        })
        .await;

        match res {
            Ok(Ok(())) => {
                self.policy.ghi_nhat_ky(
                    "di_chuyen",
                    &format!("{} -> {}", nguon.display(), dich.display()),
                    "ok",
                );
                tra_loi_ok(
                    serde_json::json!({
                        "nguon": nguon.display().to_string(),
                        "dich": dich.display().to_string(),
                        "trang_thai": "da_di_chuyen",
                    })
                    .to_string(),
                )
            }
            Ok(Err(e)) => tra_loi_loi(e),
            Err(e) => tra_loi_loi(format!("Lỗi luồng di chuyển: {e}")),
        }
    }

    #[tool(description = "Xóa tệp, symlink hoặc thư mục trong vùng writable_dirs (cấm xóa thư mục gốc).")]
    async fn xoa_tep(&self, Parameters(p): Parameters<ThamSoXoaTep>) -> CallToolResult {
        if let Err(e) = self.policy.kiem_tra_tool("xoa_tep") {
            return tra_loi_loi(e);
        }
        let duong_dan = match self.policy.kiem_tra_duong_dan_ghi(&p.duong_dan) {
            Ok(d) => d,
            Err(e) => {
                self.policy.ghi_nhat_ky("xoa_tep", &p.duong_dan, "denied");
                return tra_loi_loi(e);
            }
        };
        if self.policy.la_goc_ghi(&duong_dan) {
            self.policy.ghi_nhat_ky("xoa_tep", &duong_dan.display().to_string(), "denied_root");
            return tra_loi_loi("Từ chối xóa chính thư mục gốc trong `writable_dirs`.");
        }

        // Dùng đường dẫn gốc để kiểm tra symlink_metadata nhằm xóa chính symlink chứ không đi theo đích
        let raw_path = PathBuf::from(&p.duong_dan);
        let de_quy = p.de_quy;
        let path_clone = duong_dan.clone();
        let res = tokio::task::spawn_blocking(move || {
            let meta_target = if raw_path.symlink_metadata().is_ok() {
                raw_path
            } else {
                path_clone
            };
            let meta = std::fs::symlink_metadata(&meta_target)
                .map_err(|e| format!("Không đọc được metadata '{}': {e}", meta_target.display()))?;
            if meta.file_type().is_symlink() {
                std::fs::remove_file(&meta_target)
                    .or_else(|_| std::fs::remove_dir(&meta_target))
                    .map_err(|e| format!("Không xóa được symlink: {e}"))?;
            } else if meta.is_dir() {
                if !de_quy {
                    return Err("Đường dẫn là thư mục; hãy đặt `de_quy = true` để xóa đệ quy.".into());
                }
                std::fs::remove_dir_all(&meta_target)
                    .map_err(|e| format!("Không xóa được thư mục: {e}"))?;
            } else {
                std::fs::remove_file(&meta_target)
                    .map_err(|e| format!("Không xóa được tệp: {e}"))?;
            }
            Ok::<_, String>(())
        })
        .await;

        match res {
            Ok(Ok(())) => {
                self.policy
                    .ghi_nhat_ky("xoa_tep", &duong_dan.display().to_string(), "ok");
                tra_loi_ok(
                    serde_json::json!({
                        "duong_dan": duong_dan.display().to_string(),
                        "trang_thai": "da_xoa",
                    })
                    .to_string(),
                )
            }
            Ok(Err(e)) => tra_loi_loi(e),
            Err(e) => tra_loi_loi(format!("Lỗi luồng xóa tệp: {e}")),
        }
    }

    #[tool(description = "Đọc tệp ảnh (PNG/JPEG/WebP/GIF, tối đa 5 MB) trong vùng allow_dirs và trả về dạng ảnh base64.")]
    async fn doc_anh(&self, Parameters(p): Parameters<ThamSoDocAnh>) -> CallToolResult {
        if let Err(e) = self.policy.kiem_tra_tool("doc_anh") {
            return tra_loi_loi(e);
        }
        let duong_dan = match self.policy.kiem_tra_duong_dan(&p.duong_dan) {
            Ok(d) => d,
            Err(e) => {
                self.policy.ghi_nhat_ky("doc_anh", &p.duong_dan, "denied");
                return tra_loi_loi(e);
            }
        };

        const MAX_IMAGE_BYTES: u64 = 5 * 1024 * 1024;
        let path_clone = duong_dan.clone();
        let res = tokio::task::spawn_blocking(move || {
            let meta = std::fs::metadata(&path_clone)
                .map_err(|e| format!("Không đọc được thông tin tệp ảnh: {e}"))?;
            if meta.len() > MAX_IMAGE_BYTES {
                return Err(format!(
                    "Tệp ảnh quá lớn ({} bytes > giới hạn 5 MB).",
                    meta.len()
                ));
            }
            let bytes = std::fs::read(&path_clone)
                .map_err(|e| format!("Không đọc được tệp ảnh: {e}"))?;
            let mime = nhan_dien_mime_anh(&bytes).ok_or_else(|| {
                "Định dạng ảnh không hợp lệ (chỉ hỗ trợ PNG, JPEG, WebP, GIF theo magic bytes)."
                    .to_string()
            })?;
            let data = base64::engine::general_purpose::STANDARD.encode(&bytes);
            Ok::<_, String>((data, mime))
        })
        .await;

        match res {
            Ok(Ok((data, mime))) => {
                self.policy
                    .ghi_nhat_ky("doc_anh", &duong_dan.display().to_string(), "ok");
                CallToolResult::success(vec![ContentBlock::image(data, mime)])
            }
            Ok(Err(e)) => tra_loi_loi(e),
            Err(e) => tra_loi_loi(format!("Lỗi luồng đọc ảnh: {e}")),
        }
    }

    #[tool(description = "Chạy lệnh CLI trong danh sách allow_commands bên trong vùng writable_dirs (tắt mặc định, không dùng shell trung gian).")]
    async fn chay_lenh(&self, Parameters(p): Parameters<ThamSoChayLenh>) -> CallToolResult {
        if let Err(e) = self.policy.kiem_tra_tool("chay_lenh") {
            return tra_loi_loi(e);
        }
        if let Err(e) = self.policy.kiem_tra_lenh(&p.chuong_trinh, &p.tham_so) {
            self.policy.ghi_nhat_ky("chay_lenh", &p.chuong_trinh, "denied");
            return tra_loi_loi(e);
        }
        let cwd = match self.policy.kiem_tra_duong_dan_ghi(&p.thu_muc_lam_viec) {
            Ok(d) => d,
            Err(e) => {
                self.policy.ghi_nhat_ky("chay_lenh", &p.thu_muc_lam_viec, "denied");
                return tra_loi_loi(e);
            }
        };
        if !cwd.is_dir() {
            return tra_loi_loi(format!(
                "Thư mục làm việc không tồn tại hoặc không phải thư mục: {}",
                cwd.display()
            ));
        }

        let timeout_secs = self.policy.cau_hinh.command_timeout_secs.clamp(1, 180);
        let max_out = self.policy.cau_hinh.max_command_output_bytes;

        let fut = tokio::process::Command::new(&p.chuong_trinh)
            .args(&p.tham_so)
            .current_dir(&cwd)
            .output();

        match tokio::time::timeout(Duration::from_secs(timeout_secs), fut).await {
            Ok(Ok(out)) => {
                let raw_stdout = String::from_utf8_lossy(&out.stdout);
                let raw_stderr = String::from_utf8_lossy(&out.stderr);
                let (stdout, _) = cat_chuoi_theo_byte(&raw_stdout, max_out);
                let (stderr, _) = cat_chuoi_theo_byte(&raw_stderr, max_out);
                let status = out.status.code().unwrap_or(-1);
                self.policy.ghi_nhat_ky(
                    "chay_lenh",
                    &format!("{} {:?} @ {}", p.chuong_trinh, p.tham_so, cwd.display()),
                    &format!("exit={status}"),
                );
                tra_loi_ok(format!(
                    "exit_code: {status}\ntimed_out: false\n--- stdout ---\n{stdout}\n--- stderr ---\n{stderr}"
                ))
            }
            Ok(Err(e)) => tra_loi_loi(format!("Không chạy được lệnh '{}': {e}", p.chuong_trinh)),
            Err(_) => {
                self.policy.ghi_nhat_ky(
                    "chay_lenh",
                    &format!("{} {:?} @ {}", p.chuong_trinh, p.tham_so, cwd.display()),
                    "timeout",
                );
                tra_loi_loi(format!(
                    "exit_code: -1\ntimed_out: true\nLệnh bị hủy do vượt quá thời gian chờ {timeout_secs} giây."
                ))
            }
        }
    }
}

#[tool_handler]
impl ServerHandler for McpFileServer {
    fn get_info(&self) -> ServerConfig {
        let mut info = ServerConfig::default();
        info.instructions = Some(
            "Remote MCP server tích hợp trực tiếp lõi ai-file-manager (loi + tim). \
             Mọi truy cập bị giới hạn trong allow_dirs và ghi nhật ký kiểm toán."
                .into(),
        );
        info.capabilities = ServerCapabilities::builder().enable_tools().build();
        info.server_info = Implementation::new("ai-file-manager-mcp", env!("CARGO_PKG_VERSION"));
        info
    }
}
