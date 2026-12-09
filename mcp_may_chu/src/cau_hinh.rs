//! Nạp cấu hình TOML và thực thi lớp Policy Sandbox (allow/deny thư mục, mẫu tệp, lệnh và audit log).

use serde::Deserialize;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

const PLACEHOLDER_KEY: &str = "THAY-BANG-CHUOI-BI-MAT-DAI-IT-NHAT-32-KY-TU";

#[derive(Debug, Clone, Deserialize)]
pub struct CauHinhMcp {
    #[serde(default = "mac_dinh_bind")]
    pub bind_addr: String,
    pub secure_key: String,
    pub allow_dirs: Vec<PathBuf>,
    #[serde(default)]
    pub deny_dirs: Vec<PathBuf>,
    #[serde(default)]
    pub deny_globs: Vec<String>,
    #[serde(default = "mac_dinh_tools")]
    pub enabled_tools: Vec<String>,
    #[serde(default)]
    pub allow_commands: Vec<String>,
    #[serde(default)]
    pub deny_commands: Vec<String>,
    #[serde(default = "mac_dinh_max_read")]
    pub max_read_bytes: usize,
    #[serde(default = "mac_dinh_audit_log")]
    pub audit_log_path: PathBuf,
}

fn mac_dinh_bind() -> String {
    "127.0.0.1:8787".to_string()
}

fn mac_dinh_max_read() -> usize {
    262_144
}

fn mac_dinh_audit_log() -> PathBuf {
    PathBuf::from("mcp_audit.log")
}

fn mac_dinh_tools() -> Vec<String> {
    vec![
        "trang_thai_chi_muc".into(),
        "liet_ke_thu_muc".into(),
        "tim_tep".into(),
        "doc_tep".into(),
        "tim_noi_dung".into(),
    ]
}

pub struct PolicyEngine {
    pub cau_hinh: CauHinhMcp,
    allow_canon: Vec<PathBuf>,
    deny_canon: Vec<PathBuf>,
    audit_lock: Mutex<()>,
}

impl PolicyEngine {
    pub fn tu_tep(duong_dan: &Path) -> Result<Self, String> {
        let noi_dung = std::fs::read_to_string(duong_dan)
            .map_err(|e| format!("Không đọc được tệp cấu hình '{}': {e}", duong_dan.display()))?;
        let mut cau_hinh: CauHinhMcp = toml::from_str(&noi_dung)
            .map_err(|e| format!("Lỗi cú pháp TOML trong '{}': {e}", duong_dan.display()))?;

        // Cho phép ghi đè secure_key qua biến môi trường MCP_SECURE_KEY
        if let Ok(env_key) = std::env::var("MCP_SECURE_KEY") {
            if !env_key.trim().is_empty() {
                cau_hinh.secure_key = env_key;
            }
        }

        // Chặn khởi động nếu khóa yếu hoặc chưa đổi mẫu
        if cau_hinh.secure_key.trim().is_empty()
            || cau_hinh.secure_key == PLACEHOLDER_KEY
            || cau_hinh.secure_key.len() < 24
        {
            return Err(
                "Từ chối khởi động: `secure_key` đang rỗng, là khóa mẫu hoặc ngắn hơn 24 ký tự."
                    .into(),
            );
        }

        if cau_hinh.allow_dirs.is_empty() {
            return Err("Từ chối khởi động: `allow_dirs` không được để trống.".into());
        }

        let mut allow_canon = Vec::new();
        for dir in &cau_hinh.allow_dirs {
            let c = chuan_hoa_ton_tai(dir).map_err(|e| {
                format!(
                    "Thư mục trong `allow_dirs` không hợp lệ ('{}'): {e}",
                    dir.display()
                )
            })?;
            if !c.is_dir() {
                return Err(format!("'{}' không phải thư mục.", dir.display()));
            }
            allow_canon.push(c);
        }

        let deny_canon = cau_hinh
            .deny_dirs
            .iter()
            .filter_map(|d| chuan_hoa_ton_tai(d).ok())
            .collect();

        Ok(Self {
            cau_hinh,
            allow_canon,
            deny_canon,
            audit_lock: Mutex::new(()),
        })
    }

    pub fn cac_goc_cho_phep(&self) -> Vec<PathBuf> {
        self.allow_canon.clone()
    }

    pub fn kiem_tra_tool(&self, ten_tool: &str) -> Result<(), String> {
        if self.cau_hinh.enabled_tools.iter().any(|t| t == ten_tool) {
            Ok(())
        } else {
            Err(format!("Tool '{ten_tool}' đang bị tắt trong cấu hình."))
        }
    }

    /// Kiểm tra đường dẫn có nằm trong `allow_dirs`, không thuộc `deny_dirs`,
    /// và không khớp `deny_globs` hay không.
    pub fn kiem_tra_duong_dan(&self, raw: &str) -> Result<PathBuf, String> {
        let path = Path::new(raw);
        let canon = chuan_hoa_ton_tai(path)
            .map_err(|e| format!("Đường dẫn không tồn tại hoặc không truy cập được: {e}"))?;

        if self.la_duong_dan_bi_chan(&canon) {
            return Err(format!(
                "Từ chối truy cập (vi phạm policy sandbox): {}",
                canon.display()
            ));
        }
        Ok(canon)
    }

    /// Kiểm tra nhanh một `Path` đã tồn tại (dùng để lọc kết quả liệt kê/tìm kiếm).
    pub fn la_duong_dan_bi_chan(&self, path: &Path) -> bool {
        let canon = match chuan_hoa_ton_tai(path) {
            Ok(p) => p,
            Err(_) => return true,
        };

        // 1. Phải nằm trong ít nhất một thư mục allow_dirs
        let trong_allow = self.allow_canon.iter().any(|g| bat_dau_bang(&canon, g));
        if !trong_allow {
            return true;
        }

        // 2. Không nằm trong deny_dirs
        if self.deny_canon.iter().any(|d| bat_dau_bang(&canon, d)) {
            return true;
        }

        // 3. Không khớp mẫu nhạy cảm trong deny_globs trên bất kỳ thành phần đường dẫn nào
        for comp in canon.components() {
            if let Component::Normal(os_name) = comp {
                let name = os_name.to_string_lossy().to_ascii_lowercase();
                for mau in &self.cau_hinh.deny_globs {
                    if khop_mau_don_gian(&name, &mau.to_ascii_lowercase()) {
                        return true;
                    }
                }
            }
        }
        false
    }

    /// Kiểm tra lệnh shell theo whitelist, chặn metacharacter nguy hiểm.
    pub fn kiem_tra_lenh(&self, chuong_trinh: &str, tham_so: &[String]) -> Result<(), String> {
        let ten = Path::new(chuong_trinh)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(chuong_trinh)
            .to_ascii_lowercase();

        if self
            .cau_hinh
            .deny_commands
            .iter()
            .any(|d| d.eq_ignore_ascii_case(&ten))
        {
            return Err(format!("Lệnh '{chuong_trinh}' nằm trong danh sách cấm."));
        }

        if !self
            .cau_hinh
            .allow_commands
            .iter()
            .any(|a| a.eq_ignore_ascii_case(&ten))
        {
            return Err(format!(
                "Lệnh '{chuong_trinh}' không nằm trong danh sách `allow_commands`."
            ));
        }

        const KY_TU_CAM: [&str; 7] = ["&&", "||", ";", "|", "`", "$(", ">"];
        for arg in tham_so {
            if KY_TU_CAM.iter().any(|k| arg.contains(k)) {
                return Err(format!("Tham số chứa ký tự điều hướng bị chặn: '{arg}'"));
            }
        }
        Ok(())
    }

    pub fn ghi_nhat_ky(&self, tool: &str, chi_tiet: &str, ket_qua: &str) {
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let dong = serde_json::json!({
            "ts": ts,
            "tool": tool,
            "detail": chi_tiet,
            "status": ket_qua,
        });

        let _guard = self.audit_lock.lock().unwrap_or_else(|e| e.into_inner());
        if let Ok(mut f) = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.cau_hinh.audit_log_path)
        {
            let _ = writeln!(f, "{dong}");
        }
    }
}

/// Canonicalize và bỏ tiền tố verbatim `\\?\` trên Windows để so sánh tiền tố đồng nhất.
fn chuan_hoa_ton_tai(p: &Path) -> std::io::Result<PathBuf> {
    let c = std::fs::canonicalize(p)?;
    let s = c.to_string_lossy();
    if let Some(stripped) = s.strip_prefix(r"\\?\") {
        Ok(PathBuf::from(stripped))
    } else {
        Ok(c)
    }
}

fn bat_dau_bang(duong_dan: &Path, goc: &Path) -> bool {
    #[cfg(windows)]
    {
        let a = duong_dan.to_string_lossy().to_ascii_lowercase();
        let b = goc.to_string_lossy().to_ascii_lowercase();
        let b_trim = b.trim_end_matches(['\\', '/']);
        a == b_trim || a.starts_with(&format!("{b_trim}\\")) || a.starts_with(&format!("{b_trim}/"))
    }
    #[cfg(not(windows))]
    {
        duong_dan.starts_with(goc)
    }
}

/// Khớp glob đơn giản hỗ trợ `*` ở đầu/cuối (ví dụ `*.pem`, `.env.*`, `.env`).
fn khop_mau_don_gian(ten: &str, mau: &str) -> bool {
    if mau == "*" {
        return true;
    }
    if let Some(duoi) = mau.strip_prefix('*') {
        return ten.ends_with(duoi);
    }
    if let Some(dau) = mau.strip_suffix('*') {
        return ten.starts_with(dau);
    }
    ten == mau
}
