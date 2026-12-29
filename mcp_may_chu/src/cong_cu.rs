//! Khai báo các MCP Tools nối trực tiếp vào `loi` (liệt kê), `tim` (tìm tệp tức thì + đọc nội dung Office/PDF/text)
//! và `sao_luu` (tự sao lưu ngoài Git + hoàn tác 1 bước).

use crate::cau_hinh::PolicyEngine;
use crate::sao_luu;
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
use std::time::Duration;

const THU_MUC_BO_QUA_TONG_QUAN: [&str; 10] = [
    ".git",
    "node_modules",
    "target",
    "dist",
    "build",
    "__pycache__",
    ".venv",
    ".next",
    ".cache",
    "out",
];

const TEP_TOM_TAT_DU_AN: [&str; 6] = [
    "README.md",
    "Cargo.toml",
    "package.json",
    "pyproject.toml",
    "AGENTS.md",
    "CLAUDE.md",
];

#[derive(Clone)]
pub struct McpFileServer {
    policy: Arc<PolicyEngine>,
    chi_muc: Arc<tim::ChiMuc>,
    chi_muc_noi_dung: Arc<tim::fts5::ChiMucNoiDung>,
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
pub struct ThamSoDocNhieuTep {
    /// Danh sách đường dẫn tuyệt đối các tệp cần đọc song song (tối đa 20 tệp mỗi lượt, nằm trong allow_dirs).
    pub duong_dan: Vec<String>,
    /// Dòng bắt đầu cho mỗi tệp (tính từ 1, mặc định: 1).
    #[serde(default = "mac_dinh_1")]
    pub tu_dong: usize,
    /// Số dòng tối đa đọc cho mỗi tệp (mặc định: 120, tối đa: 300).
    #[serde(default = "mac_dinh_120")]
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
pub struct ThamSoTongQuanDuAn {
    /// Đường dẫn tuyệt đối tới thư mục dự án (phải nằm trong allow_dirs).
    pub duong_dan: String,
    /// Độ sâu tối đa khi dựng cây thư mục (mặc định: 2, tối đa: 4).
    #[serde(default = "mac_dinh_2")]
    pub do_sau: usize,
    /// Số mục tối đa trong cây thư mục (mặc định: 120, tối đa: 300).
    #[serde(default = "mac_dinh_120")]
    pub gioi_han_muc: usize,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ThamSoXemGit {
    /// Thư mục kho Git cần kiểm tra (phải nằm trong allow_dirs, hoạt động ngay cả ở chế độ Chỉ đọc).
    pub thu_muc: String,
    /// Lệnh Git chỉ đọc: "status", "diff", "diff_staged", "log", "branch", "show" (mặc định: "status").
    #[serde(default = "mac_dinh_status")]
    pub lenh: String,
    /// Số commit gần nhất khi dùng `lenh = "log"` (mặc định: 15, tối đa: 50).
    #[serde(default = "mac_dinh_15")]
    pub so_luong: usize,
    /// Đường dẫn tệp (cho `diff`/`diff_staged`/`log`) hoặc mã commit (cho `show`).
    #[serde(default)]
    pub doi_tuong: Option<String>,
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

#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct MucVa {
    /// Đoạn văn bản gốc cần tìm để thay thế.
    pub doan_cu: String,
    /// Đoạn văn bản mới thay thế vào.
    pub doan_moi: String,
    /// Thay tất cả vị trí khớp hay chỉ cho phép khớp duy nhất 1 vị trí (mặc định: false).
    #[serde(default)]
    pub thay_tat_ca: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ThamSoVaTep {
    /// Đường dẫn tuyệt đối tới tệp cần vá (phải nằm trong writable_dirs).
    pub duong_dan: String,
    /// Đoạn văn bản gốc cần tìm (dùng cho chế độ vá 1 đoạn).
    #[serde(default)]
    pub doan_cu: Option<String>,
    /// Đoạn văn bản mới thay thế vào (dùng cho chế độ vá 1 đoạn).
    #[serde(default)]
    pub doan_moi: Option<String>,
    /// Thay tất cả vị trí khớp hay chỉ cho phép khớp duy nhất 1 vị trí (mặc định: false).
    #[serde(default)]
    pub thay_tat_ca: bool,
    /// Danh sách nhiều đoạn vá nguyên tử trong 1 lượt (nếu bất kỳ đoạn nào lỗi sẽ hủy toàn bộ, không ghi dở dang).
    #[serde(default)]
    pub danh_sach_va: Option<Vec<MucVa>>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ThamSoHoanTacSua {
    /// Hành động: "hoan_tac" (mặc định) để khôi phục tệp, hoặc "liet_ke" để xem các bản sao lưu gần nhất.
    #[serde(default = "mac_dinh_hoan_tac")]
    pub hanh_dong: String,
    /// Mã bản sao lưu cụ thể muốn khôi phục (để trống để lấy bản mới nhất).
    #[serde(default)]
    pub backup_id: Option<String>,
    /// Lọc theo đường dẫn tệp cụ thể (tùy chọn).
    #[serde(default)]
    pub duong_dan: Option<String>,
    /// Số bản sao lưu tối đa trả về khi `hanh_dong = "liet_ke"` (mặc định: 10).
    #[serde(default = "mac_dinh_10")]
    pub gioi_han: usize,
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
fn mac_dinh_2() -> usize {
    2
}
fn mac_dinh_10() -> usize {
    10
}
fn mac_dinh_15() -> usize {
    15
}
fn mac_dinh_30() -> usize {
    30
}
fn mac_dinh_50() -> usize {
    50
}
fn mac_dinh_120() -> usize {
    120
}
fn mac_dinh_200() -> usize {
    200
}
fn mac_dinh_status() -> String {
    "status".to_string()
}
fn mac_dinh_hoan_tac() -> String {
    "hoan_tac".to_string()
}

fn tra_loi_loi(msg: impl Into<String>) -> CallToolResult {
    CallToolResult::error(vec![ContentBlock::text(msg.into())])
}

fn tra_loi_ok(msg: impl Into<String>) -> CallToolResult {
    CallToolResult::success(vec![ContentBlock::text(msg.into())])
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
    out.push_str("\n...[ĐÃ CẮT NGẮN DO VƯỢT GIỚI HẠN DUNG LƯỢNG]...");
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

/// Áp dụng danh sách các đoạn vá nguyên tử trên RAM; hỗ trợ tự khớp LF/CRLF trên Windows.
fn ap_dung_danh_sach_va(goc: &str, cac_muc: &[MucVa]) -> Result<(String, usize), String> {
    if cac_muc.is_empty() {
        return Err("Danh sách đoạn vá không được để trống.".into());
    }
    let mut hien_tai = goc.to_string();
    let mut tong_so_thay = 0usize;

    for (idx, muc) in cac_muc.iter().enumerate() {
        if muc.doan_cu.is_empty() {
            return Err(format!("Mục vá #{}: `doan_cu` không được để trống.", idx + 1));
        }

        let (cu_khop, moi_khop, so_khop) = {
            let dem_truc_tiep = hien_tai.matches(&muc.doan_cu).count();
            if dem_truc_tiep > 0 {
                (muc.doan_cu.clone(), muc.doan_moi.clone(), dem_truc_tiep)
            } else if hien_tai.contains("\r\n")
                && !muc.doan_cu.contains("\r\n")
                && muc.doan_cu.contains('\n')
            {
                let cu_crlf = muc.doan_cu.replace('\n', "\r\n");
                let dem_crlf = hien_tai.matches(&cu_crlf).count();
                let moi_crlf = muc.doan_moi.replace("\r\n", "\n").replace('\n', "\r\n");
                (cu_crlf, moi_crlf, dem_crlf)
            } else {
                (muc.doan_cu.clone(), muc.doan_moi.clone(), 0)
            }
        };

        if so_khop == 0 {
            return Err(format!(
                "Mục vá #{}: không tìm thấy `doan_cu` trong tệp (đã hủy toàn bộ lượt vá).",
                idx + 1
            ));
        }
        if !muc.thay_tat_ca && so_khop > 1 {
            return Err(format!(
                "Mục vá #{}: tìm thấy {so_khop} vị trí khớp `doan_cu` (yêu cầu duy nhất 1 vị trí khi `thay_tat_ca = false`; đã hủy toàn bộ lượt vá).",
                idx + 1
            ));
        }

        hien_tai = if muc.thay_tat_ca {
            hien_tai.replace(&cu_khop, &moi_khop)
        } else {
            hien_tai.replacen(&cu_khop, &moi_khop, 1)
        };
        tong_so_thay += so_khop;
    }

    Ok((hien_tai, tong_so_thay))
}

fn kiem_tra_doi_tuong_git(raw: &str) -> Result<String, String> {
    let s = raw.trim();
    if s.is_empty() {
        return Err("`doi_tuong` không được để trống.".into());
    }
    if s.starts_with('-') {
        return Err("`doi_tuong` không được bắt đầu bằng dấu '-'.".into());
    }
    const CAM: [&str; 8] = ["\0", "&&", "||", ";", "|", "`", "$(", ">"];
    if CAM.iter().any(|k| s.contains(k)) {
        return Err(format!("`doi_tuong` chứa ký tự không hợp lệ: '{s}'"));
    }
    Ok(s.to_string())
}

fn xay_dung_cay_thu_muc(
    policy: &PolicyEngine,
    goc: &Path,
    do_sau_toi_da: usize,
    gioi_han_muc: usize,
) -> Vec<String> {
    let mut ket_qua = Vec::new();
    fn duyet(
        policy: &PolicyEngine,
        dir: &Path,
        do_sau_hien_tai: usize,
        do_sau_toi_da: usize,
        gioi_han_muc: usize,
        out: &mut Vec<String>,
    ) {
        if do_sau_hien_tai > do_sau_toi_da || out.len() >= gioi_han_muc {
            return;
        }
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        let mut muc: Vec<(String, PathBuf, bool)> = entries
            .flatten()
            .filter_map(|e| {
                let p = e.path();
                let ten = e.file_name().to_string_lossy().to_string();
                let is_dir = p.is_dir();
                if is_dir
                    && THU_MUC_BO_QUA_TONG_QUAN
                        .iter()
                        .any(|b| b.eq_ignore_ascii_case(&ten))
                {
                    return None;
                }
                if policy.la_duong_dan_bi_chan(&p) {
                    return None;
                }
                Some((ten, p, is_dir))
            })
            .collect();

        muc.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| a.0.to_lowercase().cmp(&b.0.to_lowercase())));

        let thut = "  ".repeat(do_sau_hien_tai.saturating_sub(1));
        for (ten, p, is_dir) in muc {
            if out.len() >= gioi_han_muc {
                break;
            }
            if is_dir {
                out.push(format!("{thut}{ten}/"));
                duyet(policy, &p, do_sau_hien_tai + 1, do_sau_toi_da, gioi_han_muc, out);
            } else {
                out.push(format!("{thut}{ten}"));
            }
        }
    }

    duyet(policy, goc, 1, do_sau_toi_da, gioi_han_muc, &mut ket_qua);
    ket_qua
}

async fn chay_git_chi_doc(
    cwd: &Path,
    args: &[String],
    timeout_secs: u64,
    max_out: usize,
) -> Result<(i32, String, String), String> {
    let fut = tokio::process::Command::new("git")
        .args(args)
        .current_dir(cwd)
        .output();
    match tokio::time::timeout(Duration::from_secs(timeout_secs), fut).await {
        Ok(Ok(out)) => {
            let (stdout, _) = cat_chuoi_theo_byte(&String::from_utf8_lossy(&out.stdout), max_out);
            let (stderr, _) = cat_chuoi_theo_byte(&String::from_utf8_lossy(&out.stderr), max_out);
            Ok((out.status.code().unwrap_or(-1), stdout, stderr))
        }
        Ok(Err(e)) => Err(format!("Không chạy được `git`: {e}")),
        Err(_) => Err(format!("Lệnh `git` quá thời gian chờ ({timeout_secs}s).")),
    }
}

#[tool_router]
impl McpFileServer {
    pub fn new(
        policy: Arc<PolicyEngine>,
        chi_muc: Arc<tim::ChiMuc>,
        chi_muc_noi_dung: Arc<tim::fts5::ChiMucNoiDung>,
    ) -> Self {
        Self {
            policy,
            chi_muc,
            chi_muc_noi_dung,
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
                "fts5_san_sang": self.chi_muc_noi_dung.da_san_sang(),
                "fts5_so_tep": self.chi_muc_noi_dung.so_tep(),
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

    #[tool(description = "Đọc song song tối đa 20 tệp trong 1 lượt gọi (hỗ trợ code/text, DOCX, XLSX, PPTX, PDF...) để giảm độ trễ mạng.")]
    async fn doc_nhieu_tep(&self, Parameters(p): Parameters<ThamSoDocNhieuTep>) -> CallToolResult {
        if let Err(e) = self.policy.kiem_tra_tool("doc_nhieu_tep") {
            return tra_loi_loi(e);
        }
        if p.duong_dan.is_empty() {
            return tra_loi_loi("Danh sách `duong_dan` không được để trống.");
        }
        if p.duong_dan.len() > 20 {
            return tra_loi_loi("Chỉ hỗ trợ đọc tối đa 20 tệp mỗi lượt gọi `doc_nhieu_tep`.");
        }

        let tu_dong = p.tu_dong.max(1);
        let so_dong = p.so_dong.clamp(1, 300);
        let tong_gioi_han = (self.policy.cau_hinh.max_read_bytes.saturating_mul(2)).min(524_288);
        let gioi_han_moi_tep = (tong_gioi_han / p.duong_dan.len().max(1)).clamp(8_192, self.policy.cau_hinh.max_read_bytes);

        let mut join_set = tokio::task::JoinSet::new();
        for (idx, raw) in p.duong_dan.iter().cloned().enumerate() {
            let policy = self.policy.clone();
            join_set.spawn_blocking(move || {
                let canon = match policy.kiem_tra_duong_dan(&raw) {
                    Ok(d) => d,
                    Err(e) => {
                        return (
                            idx,
                            serde_json::json!({
                                "duong_dan": raw,
                                "trang_thai": "loi",
                                "loi": e,
                            }),
                        );
                    }
                };
                let Some(chu) = tim::noi_dung::doc_chu(&canon) else {
                    return (
                        idx,
                        serde_json::json!({
                            "duong_dan": canon.display().to_string(),
                            "trang_thai": "loi",
                            "loi": "Không thể trích xuất văn bản (tệp nhị phân hoặc không đọc được).",
                        }),
                    );
                };

                let tat_ca_dong: Vec<&str> = chu.lines().collect();
                let tong_dong = tat_ca_dong.len();
                let bat_dau = (tu_dong - 1).min(tong_dong);
                let ket_thuc = (bat_dau + so_dong).min(tong_dong);
                let mut out = String::new();
                for (line_idx, line) in tat_ca_dong[bat_dau..ket_thuc].iter().enumerate() {
                    let dong_so = bat_dau + line_idx + 1;
                    let them = format!("{dong_so}: {line}\n");
                    if out.len() + them.len() > gioi_han_moi_tep {
                        out.push_str("\n...[ĐÃ CẮT NGẮN]...");
                        break;
                    }
                    out.push_str(&them);
                }
                (
                    idx,
                    serde_json::json!({
                        "duong_dan": canon.display().to_string(),
                        "trang_thai": "ok",
                        "tu_dong": bat_dau + 1,
                        "den_dong": ket_thuc,
                        "tong_dong": tong_dong,
                        "noi_dung": out,
                    }),
                )
            });
        }

        let mut ket_qua_tam: Vec<(usize, serde_json::Value)> = Vec::with_capacity(p.duong_dan.len());
        while let Some(res) = join_set.join_next().await {
            if let Ok(item) = res {
                ket_qua_tam.push(item);
            }
        }
        ket_qua_tam.sort_by_key(|(idx, _)| *idx);
        let ket_qua: Vec<serde_json::Value> = ket_qua_tam.into_iter().map(|(_, v)| v).collect();

        self.policy.ghi_nhat_ky(
            "doc_nhieu_tep",
            &format!("{} tep", p.duong_dan.len()),
            "ok",
        );
        tra_loi_ok(
            serde_json::json!({
                "so_tep": ket_qua.len(),
                "ket_qua": ket_qua,
            })
            .to_string(),
        )
    }

    #[tool(description = "Tìm tệp chứa từ khóa trong nội dung (dùng chỉ mục SQLite FTS5 + BM25 có snippet, hỗ trợ tiếng Việt có/không dấu và Office/code) bên trong một thư mục được phép.")]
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
        let fts5 = self.chi_muc_noi_dung.clone();
        let tu_khoa_goc = p.tu_khoa.clone();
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
            // Ưu tiên truy vấn SQLite FTS5 + BM25 nếu chỉ mục đã sẵn sàng hoặc đã có dữ liệu cho thư mục
            if let Ok((ds, tong_tep, elapsed)) = fts5.tim(&dir_clone, &tu_khoa_goc, gioi_han.saturating_mul(2)) {
                if fts5.da_san_sang() || tong_tep > 0 {
                    let mut khop: Vec<String> = Vec::new();
                    let mut chi_tiet: Vec<serde_json::Value> = Vec::new();
                    for item in ds {
                        if policy.la_duong_dan_bi_chan(Path::new(&item.duong_dan)) {
                            continue;
                        }
                        khop.push(item.duong_dan.clone());
                        chi_tiet.push(serde_json::json!({
                            "duong_dan": item.duong_dan,
                            "diem_bm25": item.diem_bm25,
                            "tang": item.tang,
                            "tieu_de": item.tieu_de,
                            "dong_dau": item.dong_dau,
                            "snippet": item.snippet,
                        }));
                        if khop.len() >= gioi_han {
                            break;
                        }
                    }
                    return (
                        khop,
                        chi_tiet,
                        tong_tep,
                        "fts5",
                        elapsed.as_secs_f64() * 1000.0,
                    );
                }
            }

            // Fallback quét trực tiếp khi chỉ mục FTS5 đang dựng lần đầu (chặn thư mục rác, không cắt cứng 2.000 tệp)
            let t0 = std::time::Instant::now();
            let mut ngan_xep: Vec<PathBuf> = vec![dir_clone];
            let mut khop: Vec<String> = Vec::new();
            let mut da_quet: usize = 0;

            while let Some(dir) = ngan_xep.pop() {
                if khop.len() >= gioi_han {
                    break;
                }
                let Ok(entries) = std::fs::read_dir(&dir) else {
                    continue;
                };
                for entry in entries.flatten() {
                    let Ok(ft) = entry.file_type() else { continue };
                    if ft.is_symlink() {
                        continue;
                    }
                    let path = entry.path();
                    if policy.la_duong_dan_bi_chan(&path) {
                        continue;
                    }
                    if ft.is_dir() {
                        if entry
                            .file_name()
                            .to_str()
                            .is_some_and(tim::fts5::ten_la_thu_muc_rac)
                        {
                            continue;
                        }
                        ngan_xep.push(path);
                    } else if ft.is_file() {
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
            (
                khop,
                Vec::new(),
                da_quet,
                "fallback_quet",
                t0.elapsed().as_secs_f64() * 1000.0,
            )
        })
        .await;

        match res {
            Ok((khop, chi_tiet, da_quet, nguon, thoi_gian_ms)) => {
                self.policy.ghi_nhat_ky(
                    "tim_noi_dung",
                    &format!("{} :: {}", thu_muc.display(), p.tu_khoa),
                    "ok",
                );
                tra_loi_ok(
                    serde_json::json!({
                        "thu_muc": thu_muc.display().to_string(),
                        "tu_khoa": p.tu_khoa,
                        "nguon": nguon,
                        "thoi_gian_ms": (thoi_gian_ms * 100.0).round() / 100.0,
                        "so_tep_da_quet": da_quet,
                        "ket_qua": khop,
                        "chi_tiet": chi_tiet,
                    })
                    .to_string(),
                )
            }
            Err(e) => tra_loi_loi(format!("Lỗi luồng quét nội dung: {e}")),
        }
    }

    #[tool(description = "Lấy tổng quan dự án trong 1 lượt gọi (chỉ đọc): cây thư mục gọn, tóm tắt README/Cargo.toml/package.json/AGENTS.md và trạng thái Git gần nhất.")]
    async fn tong_quan_du_an(&self, Parameters(p): Parameters<ThamSoTongQuanDuAn>) -> CallToolResult {
        if let Err(e) = self.policy.kiem_tra_tool("tong_quan_du_an") {
            return tra_loi_loi(e);
        }
        let duong_dan = match self.policy.kiem_tra_duong_dan(&p.duong_dan) {
            Ok(d) => d,
            Err(e) => {
                self.policy.ghi_nhat_ky("tong_quan_du_an", &p.duong_dan, "denied");
                return tra_loi_loi(e);
            }
        };
        if !duong_dan.is_dir() {
            return tra_loi_loi(format!("'{}' không phải thư mục.", duong_dan.display()));
        }

        let policy = self.policy.clone();
        let do_sau = p.do_sau.clamp(1, 4);
        let gioi_han = p.gioi_han_muc.clamp(10, 300);
        let dir_clone = duong_dan.clone();

        let scan_res = tokio::task::spawn_blocking(move || {
            let cay = xay_dung_cay_thu_muc(&policy, &dir_clone, do_sau, gioi_han);
            let mut tom_tat = serde_json::Map::new();

            for ten in TEP_TOM_TAT_DU_AN {
                let candidate = dir_clone.join(ten);
                if candidate.is_file() && !policy.la_duong_dan_bi_chan(&candidate) {
                    if let Ok(raw) = std::fs::read_to_string(&candidate) {
                        let trich: String = raw.lines().take(40).collect::<Vec<_>>().join("\n");
                        let (gon, _) = cat_chuoi_theo_byte(&trich, 4_096);
                        tom_tat.insert(ten.to_string(), serde_json::Value::String(gon));
                    }
                }
            }
            (cay, serde_json::Value::Object(tom_tat))
        })
        .await;

        let (cay, tom_tat) = match scan_res {
            Ok(v) => v,
            Err(e) => return tra_loi_loi(format!("Lỗi quét tổng quan dự án: {e}")),
        };

        // Đọc trạng thái Git nhanh (chỉ đọc, bỏ qua êm nếu không phải repo Git)
        let mut git_info = serde_json::Value::Null;
        if let Ok((0, status_out, _)) = chay_git_chi_doc(
            &duong_dan,
            &["status".into(), "--short".into(), "--branch".into()],
            5,
            8_192,
        )
        .await
        {
            let log_out = chay_git_chi_doc(
                &duong_dan,
                &["log".into(), "-n".into(), "5".into(), "--oneline".into()],
                5,
                4_096,
            )
            .await
            .ok()
            .filter(|(code, _, _)| *code == 0)
            .map(|(_, out, _)| out)
            .unwrap_or_default();

            git_info = serde_json::json!({
                "status": status_out.trim(),
                "recent_commits": log_out.trim(),
            });
        }

        self.policy
            .ghi_nhat_ky("tong_quan_du_an", &duong_dan.display().to_string(), "ok");
        tra_loi_ok(
            serde_json::json!({
                "duong_dan": duong_dan.display().to_string(),
                "cay_thu_muc": cay,
                "tom_tat_tep_goc": tom_tat,
                "git": git_info,
            })
            .to_string(),
        )
    }

    #[tool(description = "Kiểm tra Git ở chế độ CHỈ ĐỌC (status, diff, diff_staged, log, branch, show) trong allow_dirs mà không cần mở chay_lenh.")]
    async fn xem_git(&self, Parameters(p): Parameters<ThamSoXemGit>) -> CallToolResult {
        if let Err(e) = self.policy.kiem_tra_tool("xem_git") {
            return tra_loi_loi(e);
        }
        let thu_muc = match self.policy.kiem_tra_duong_dan(&p.thu_muc) {
            Ok(d) => d,
            Err(e) => {
                self.policy.ghi_nhat_ky("xem_git", &p.thu_muc, "denied");
                return tra_loi_loi(e);
            }
        };
        if !thu_muc.is_dir() {
            return tra_loi_loi(format!("'{}' không phải thư mục.", thu_muc.display()));
        }

        let doi_tuong = match p.doi_tuong.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(dt) => match kiem_tra_doi_tuong_git(dt) {
                Ok(ok) => Some(ok),
                Err(e) => return tra_loi_loi(e),
            },
            None => None,
        };

        let so_luong = p.so_luong.clamp(1, 50);
        let lenh_norm = p.lenh.trim().to_ascii_lowercase();
        let mut args: Vec<String> = match lenh_norm.as_str() {
            "status" => vec!["status".into(), "--short".into(), "--branch".into()],
            "diff" => {
                let mut v = vec!["diff".into(), "--no-ext-diff".into()];
                if let Some(dt) = &doi_tuong {
                    v.push("--".into());
                    v.push(dt.clone());
                }
                v
            }
            "diff_staged" => {
                let mut v = vec!["diff".into(), "--cached".into(), "--no-ext-diff".into()];
                if let Some(dt) = &doi_tuong {
                    v.push("--".into());
                    v.push(dt.clone());
                }
                v
            }
            "log" => {
                let mut v = vec![
                    "log".into(),
                    "-n".into(),
                    so_luong.to_string(),
                    "--oneline".into(),
                    "--decorate".into(),
                ];
                if let Some(dt) = &doi_tuong {
                    v.push("--".into());
                    v.push(dt.clone());
                }
                v
            }
            "branch" => vec!["branch".into(), "-a".into(), "-v".into()],
            "show" => {
                let target = doi_tuong.unwrap_or_else(|| "HEAD".into());
                vec!["show".into(), "--stat".into(), target]
            }
            khac => {
                return tra_loi_loi(format!(
                    "Lệnh Git chỉ đọc không hợp lệ: '{khac}'. Chỉ hỗ trợ: status, diff, diff_staged, log, branch, show."
                ));
            }
        };

        // Chặn git pager mở tương tác trên Windows
        args.insert(0, "--no-pager".into());

        let max_out = self.policy.cau_hinh.max_command_output_bytes;
        match chay_git_chi_doc(&thu_muc, &args, 15, max_out).await {
            Ok((code, stdout, stderr)) => {
                self.policy.ghi_nhat_ky(
                    "xem_git",
                    &format!("{lenh_norm} @ {}", thu_muc.display()),
                    &format!("exit={code}"),
                );
                tra_loi_ok(format!(
                    "lenh: git {lenh_norm}\nexit_code: {code}\n--- stdout ---\n{stdout}\n--- stderr ---\n{stderr}"
                ))
            }
            Err(e) => tra_loi_loi(e),
        }
    }

    #[tool(description = "Ghi toàn bộ nội dung văn bản UTF-8 vào tệp trong vùng writable_dirs (tự sao lưu bản cũ + ghi atomic qua tệp tạm).")]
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
            self.policy
                .ghi_nhat_ky("ghi_tep", &duong_dan.display().to_string(), "denied_size");
            return tra_loi_loi(format!(
                "Nội dung vượt quá giới hạn `max_write_bytes` ({} > {max_bytes} bytes).",
                p.noi_dung.len()
            ));
        }

        let tao_cha = p.tao_thu_muc_cha;
        let bytes = p.noi_dung.into_bytes();
        let path_clone = duong_dan.clone();
        let backup_dir = self.policy.thu_muc_sao_luu();
        let max_backups = self.policy.so_ban_sao_luu_toi_da();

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
            let backup_id =
                sao_luu::sao_luu_truoc_khi_sua(&backup_dir, max_backups, &path_clone, "ghi_tep")?;
            sao_luu::ghi_tep_atomic(&path_clone, &bytes)?;
            Ok::<_, String>((bytes.len(), backup_id))
        })
        .await;

        match res {
            Ok(Ok((so_byte, backup_id))) => {
                self.policy
                    .ghi_nhat_ky("ghi_tep", &duong_dan.display().to_string(), "ok");
                tra_loi_ok(
                    serde_json::json!({
                        "duong_dan": duong_dan.display().to_string(),
                        "so_byte_da_ghi": so_byte,
                        "backup_id": backup_id,
                    })
                    .to_string(),
                )
            }
            Ok(Err(e)) => tra_loi_loi(e),
            Err(e) => tra_loi_loi(format!("Lỗi luồng ghi tệp: {e}")),
        }
    }

    #[tool(description = "Vá (tìm và thay thế) 1 hoặc nhiều đoạn nguyên tử trong vùng writable_dirs (tự sao lưu bản cũ, tự khớp CRLF/LF, ghi atomic).")]
    async fn va_tep(&self, Parameters(p): Parameters<ThamSoVaTep>) -> CallToolResult {
        if let Err(e) = self.policy.kiem_tra_tool("va_tep") {
            return tra_loi_loi(e);
        }

        let cac_muc: Vec<MucVa> = if let Some(ds) = p.danh_sach_va {
            if ds.is_empty() {
                return tra_loi_loi("`danh_sach_va` không được để trống.");
            }
            ds
        } else {
            let Some(cu) = p.doan_cu else {
                return tra_loi_loi("Cần truyền `doan_cu` + `doan_moi` hoặc `danh_sach_va`.");
            };
            let Some(moi) = p.doan_moi else {
                return tra_loi_loi("Thiếu `doan_moi` tương ứng với `doan_cu`.");
            };
            vec![MucVa {
                doan_cu: cu,
                doan_moi: moi,
                thay_tat_ca: p.thay_tat_ca,
            }]
        };

        let duong_dan = match self.policy.kiem_tra_duong_dan_ghi(&p.duong_dan) {
            Ok(d) => d,
            Err(e) => {
                self.policy.ghi_nhat_ky("va_tep", &p.duong_dan, "denied");
                return tra_loi_loi(e);
            }
        };

        let max_bytes = self.policy.cau_hinh.max_write_bytes;
        let path_clone = duong_dan.clone();
        let backup_dir = self.policy.thu_muc_sao_luu();
        let max_backups = self.policy.so_ban_sao_luu_toi_da();
        let so_muc = cac_muc.len();

        let res = tokio::task::spawn_blocking(move || {
            let goc = std::fs::read_to_string(&path_clone)
                .map_err(|e| format!("Không đọc được tệp '{}': {e}", path_clone.display()))?;
            let (moi, tong_so_thay) = ap_dung_danh_sach_va(&goc, &cac_muc)?;
            if moi.len() > max_bytes {
                return Err(format!(
                    "Tệp sau khi vá vượt quá `max_write_bytes` ({} > {max_bytes} bytes).",
                    moi.len()
                ));
            }
            let backup_id =
                sao_luu::sao_luu_truoc_khi_sua(&backup_dir, max_backups, &path_clone, "va_tep")?;
            sao_luu::ghi_tep_atomic(&path_clone, moi.as_bytes())?;
            Ok::<_, String>((tong_so_thay, moi.len(), backup_id))
        })
        .await;

        match res {
            Ok(Ok((so_thay, so_byte, backup_id))) => {
                self.policy
                    .ghi_nhat_ky("va_tep", &duong_dan.display().to_string(), "ok");
                tra_loi_ok(
                    serde_json::json!({
                        "duong_dan": duong_dan.display().to_string(),
                        "so_muc_va": so_muc,
                        "so_vi_tri_da_thay": so_thay,
                        "so_byte_sau_va": so_byte,
                        "backup_id": backup_id,
                    })
                    .to_string(),
                )
            }
            Ok(Err(e)) => tra_loi_loi(e),
            Err(e) => tra_loi_loi(format!("Lỗi luồng vá tệp: {e}")),
        }
    }

    #[tool(description = "Hoàn tác lần ghi/vá/xóa gần nhất (hoặc liệt kê các bản sao lưu tự động ngoài Git) trong vùng writable_dirs.")]
    async fn hoan_tac_sua(&self, Parameters(p): Parameters<ThamSoHoanTacSua>) -> CallToolResult {
        if let Err(e) = self.policy.kiem_tra_tool("hoan_tac_sua") {
            return tra_loi_loi(e);
        }

        let backup_dir = self.policy.thu_muc_sao_luu();
        let max_backups = self.policy.so_ban_sao_luu_toi_da();
        let hanh_dong = p.hanh_dong.trim().to_ascii_lowercase();

        let duong_dan_loc = match p.duong_dan.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(raw) => match self.policy.kiem_tra_duong_dan_ghi(raw) {
                Ok(d) => Some(d),
                Err(e) => {
                    self.policy.ghi_nhat_ky("hoan_tac_sua", raw, "denied");
                    return tra_loi_loi(e);
                }
            },
            None => None,
        };

        if hanh_dong == "liet_ke" {
            let gioi_han = p.gioi_han.clamp(1, 50);
            let res = tokio::task::spawn_blocking(move || {
                sao_luu::liet_ke_sao_luu(&backup_dir, duong_dan_loc.as_deref(), gioi_han)
            })
            .await;
            return match res {
                Ok(Ok(ds)) => {
                    self.policy.ghi_nhat_ky("hoan_tac_sua", "liet_ke", "ok");
                    tra_loi_ok(
                        serde_json::json!({
                            "so_ban_sao_luu": ds.len(),
                            "danh_sach": ds,
                        })
                        .to_string(),
                    )
                }
                Ok(Err(e)) => tra_loi_loi(e),
                Err(e) => tra_loi_loi(format!("Lỗi liệt kê sao lưu: {e}")),
            };
        }

        if hanh_dong != "hoan_tac" {
            return tra_loi_loi("`hanh_dong` chỉ hỗ trợ \"hoan_tac\" hoặc \"liet_ke\".");
        }

        let backup_id = p.backup_id.clone();
        let policy = self.policy.clone();
        let res = tokio::task::spawn_blocking(move || {
            let ban =
                sao_luu::tim_ban_sao_luu(&backup_dir, backup_id.as_deref(), duong_dan_loc.as_deref())?;
            let dich_hop_le = policy.kiem_tra_duong_dan_ghi(&ban.duong_dan_goc)?;
            sao_luu::thuc_hien_hoan_tac(&backup_dir, max_backups, &ban, &dich_hop_le)
        })
        .await;

        match res {
            Ok(Ok(kq)) => {
                self.policy.ghi_nhat_ky(
                    "hoan_tac_sua",
                    &format!("{} <- {}", kq.duong_dan_goc, kq.backup_id_da_phuc_hoi),
                    "ok",
                );
                tra_loi_ok(serde_json::to_string(&kq).unwrap_or_else(|_| "ok".into()))
            }
            Ok(Err(e)) => tra_loi_loi(e),
            Err(e) => tra_loi_loi(format!("Lỗi luồng hoàn tác: {e}")),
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
            self.policy
                .ghi_nhat_ky("di_chuyen", &nguon.display().to_string(), "denied_root");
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

    #[tool(description = "Xóa tệp, symlink hoặc thư mục trong vùng writable_dirs (tự sao lưu tệp đơn trước khi xóa, cấm xóa thư mục gốc).")]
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
            self.policy
                .ghi_nhat_ky("xoa_tep", &duong_dan.display().to_string(), "denied_root");
            return tra_loi_loi("Từ chối xóa chính thư mục gốc trong `writable_dirs`.");
        }

        // Dùng đường dẫn gốc để kiểm tra symlink_metadata nhằm xóa chính symlink chứ không đi theo đích
        let raw_path = PathBuf::from(&p.duong_dan);
        let de_quy = p.de_quy;
        let path_clone = duong_dan.clone();
        let backup_dir = self.policy.thu_muc_sao_luu();
        let max_backups = self.policy.so_ban_sao_luu_toi_da();

        let res = tokio::task::spawn_blocking(move || {
            let meta_target = if raw_path.symlink_metadata().is_ok() {
                raw_path
            } else {
                path_clone.clone()
            };
            let meta = std::fs::symlink_metadata(&meta_target)
                .map_err(|e| format!("Không đọc được metadata '{}': {e}", meta_target.display()))?;
            let backup_id = if meta.file_type().is_symlink() {
                std::fs::remove_file(&meta_target)
                    .or_else(|_| std::fs::remove_dir(&meta_target))
                    .map_err(|e| format!("Không xóa được symlink: {e}"))?;
                None
            } else if meta.is_dir() {
                if !de_quy {
                    return Err(
                        "Đường dẫn là thư mục; hãy đặt `de_quy = true` để xóa đệ quy.".into(),
                    );
                }
                std::fs::remove_dir_all(&meta_target)
                    .map_err(|e| format!("Không xóa được thư mục: {e}"))?;
                None
            } else {
                let id = sao_luu::sao_luu_truoc_khi_sua(
                    &backup_dir,
                    max_backups,
                    &path_clone,
                    "xoa_tep",
                )?;
                std::fs::remove_file(&meta_target)
                    .map_err(|e| format!("Không xóa được tệp: {e}"))?;
                id
            };
            Ok::<_, String>(backup_id)
        })
        .await;

        match res {
            Ok(Ok(backup_id)) => {
                self.policy
                    .ghi_nhat_ky("xoa_tep", &duong_dan.display().to_string(), "ok");
                tra_loi_ok(
                    serde_json::json!({
                        "duong_dan": duong_dan.display().to_string(),
                        "trang_thai": "da_xoa",
                        "backup_id": backup_id,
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
                self.policy
                    .ghi_nhat_ky("chay_lenh", &p.thu_muc_lam_viec, "denied");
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
            "Remote MCP server tích hợp trực tiếp lõi ai-file-manager (loi + tim + sao_luu). \
             Mọi truy cập bị giới hạn trong allow_dirs/writable_dirs và ghi nhật ký kiểm toán."
                .into(),
        );
        info.capabilities = ServerCapabilities::builder().enable_tools().build();
        info.server_info = Implementation::new("ai-file-manager-mcp", env!("CARGO_PKG_VERSION"));
        info
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_va_da_doan_nguyen_tu_thanh_cong() {
        let goc = "dong 1\ndong 2\ndong 3\n";
        let ds = vec![
            MucVa {
                doan_cu: "dong 1".into(),
                doan_moi: "DONG_MOT".into(),
                thay_tat_ca: false,
            },
            MucVa {
                doan_cu: "dong 3".into(),
                doan_moi: "DONG_BA".into(),
                thay_tat_ca: false,
            },
        ];
        let (moi, so_thay) = ap_dung_danh_sach_va(goc, &ds).unwrap();
        assert_eq!(so_thay, 2);
        assert_eq!(moi, "DONG_MOT\ndong 2\nDONG_BA\n");
    }

    #[test]
    fn test_va_da_doan_huy_toan_bo_khi_muc_2_loi() {
        let goc = "alpha\nbeta\n";
        let ds = vec![
            MucVa {
                doan_cu: "alpha".into(),
                doan_moi: "ALPHA".into(),
                thay_tat_ca: false,
            },
            MucVa {
                doan_cu: "khong_ton_tai".into(),
                doan_moi: "X".into(),
                thay_tat_ca: false,
            },
        ];
        assert!(ap_dung_danh_sach_va(goc, &ds).is_err());
    }

    #[test]
    fn test_va_tu_khop_crlf_tren_windows() {
        let goc = "dong A\r\ndong B\r\ndong C\r\n";
        let ds = vec![MucVa {
            doan_cu: "dong A\ndong B".into(),
            doan_moi: "A_MOI\nB_MOI".into(),
            thay_tat_ca: false,
        }];
        let (moi, so_thay) = ap_dung_danh_sach_va(goc, &ds).unwrap();
        assert_eq!(so_thay, 1);
        assert_eq!(moi, "A_MOI\r\nB_MOI\r\ndong C\r\n");
    }

    #[test]
    fn test_kiem_tra_doi_tuong_git_chan_injection() {
        assert!(kiem_tra_doi_tuong_git("--exec=calc").is_err());
        assert!(kiem_tra_doi_tuong_git("HEAD && whoami").is_err());
        assert!(kiem_tra_doi_tuong_git("src/cong_cu.rs").is_ok());
    }
}
