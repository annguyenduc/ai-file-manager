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
    #[serde(default)]
    pub writable_dirs: Vec<PathBuf>,
    #[serde(default = "mac_dinh_max_write")]
    pub max_write_bytes: usize,
    #[serde(default = "mac_dinh_cmd_timeout")]
    pub command_timeout_secs: u64,
    #[serde(default = "mac_dinh_max_cmd_output")]
    pub max_command_output_bytes: usize,
    #[serde(default = "mac_dinh_audit_log")]
    pub audit_log_path: PathBuf,
    #[serde(default = "mac_dinh_backup_dir")]
    pub backup_dir: PathBuf,
    #[serde(default = "mac_dinh_max_backups")]
    pub max_backups: usize,
    #[serde(default)]
    pub public_base_url: Option<String>,
    #[serde(default)]
    pub oauth_client_id: Option<String>,
    #[serde(default)]
    pub oauth_client_secret: Option<String>,
}

fn mac_dinh_bind() -> String {
    "127.0.0.1:8787".to_string()
}

fn mac_dinh_max_read() -> usize {
    262_144
}

fn mac_dinh_max_write() -> usize {
    2_097_152
}

fn mac_dinh_cmd_timeout() -> u64 {
    60
}

fn mac_dinh_max_cmd_output() -> usize {
    262_144
}

fn mac_dinh_audit_log() -> PathBuf {
    PathBuf::from("mcp_audit.log")
}

fn mac_dinh_backup_dir() -> PathBuf {
    PathBuf::from("mcp_backups")
}

fn mac_dinh_max_backups() -> usize {
    50
}

fn mac_dinh_tools() -> Vec<String> {
    vec![
        "trang_thai_chi_muc".into(),
        "liet_ke_thu_muc".into(),
        "tim_tep".into(),
        "doc_tep".into(),
        "doc_nhieu_tep".into(),
        "tim_noi_dung".into(),
        "tong_quan_du_an".into(),
        "xem_git".into(),
    ]
}

pub struct PolicyEngine {
    pub cau_hinh: CauHinhMcp,
    allow_canon: Vec<PathBuf>,
    writable_canon: Vec<PathBuf>,
    deny_canon: Vec<PathBuf>,
    backup_dir_resolved: PathBuf,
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

        // Cho phép ghi đè public_base_url qua biến môi trường MCP_PUBLIC_URL
        if let Ok(env_url) = std::env::var("MCP_PUBLIC_URL") {
            let trimmed = env_url.trim().trim_end_matches('/').to_string();
            if !trimmed.is_empty() {
                cau_hinh.public_base_url = Some(trimmed);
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

        cau_hinh.command_timeout_secs = cau_hinh.command_timeout_secs.clamp(1, 180);
        cau_hinh.max_backups = cau_hinh.max_backups.clamp(1, 500);

        let mut writable_canon = Vec::new();
        for dir in &cau_hinh.writable_dirs {
            let c = chuan_hoa_ton_tai(dir).map_err(|e| {
                format!(
                    "Thư mục trong `writable_dirs` không hợp lệ ('{}'): {e}",
                    dir.display()
                )
            })?;
            if !c.is_dir() {
                return Err(format!(
                    "'{}' trong `writable_dirs` không phải thư mục.",
                    dir.display()
                ));
            }
            writable_canon.push(c);
        }

        let deny_canon = cau_hinh
            .deny_dirs
            .iter()
            .filter_map(|d| chuan_hoa_ton_tai(d).ok())
            .collect();

        // Đặt thư mục sao lưu ngoài Git: nếu là đường dẫn tương đối thì neo theo thư mục chứa tệp cấu hình
        let backup_dir_resolved = if cau_hinh.backup_dir.is_absolute() {
            cau_hinh.backup_dir.clone()
        } else if let Some(parent) = duong_dan.parent().filter(|p| !p.as_os_str().is_empty()) {
            parent.join(&cau_hinh.backup_dir)
        } else {
            cau_hinh.backup_dir.clone()
        };

        Ok(Self {
            cau_hinh,
            allow_canon,
            writable_canon,
            deny_canon,
            backup_dir_resolved,
            audit_lock: Mutex::new(()),
        })
    }

    pub fn cac_goc_cho_phep(&self) -> Vec<PathBuf> {
        self.allow_canon.clone()
    }

    pub fn cac_goc_ghi(&self) -> Vec<PathBuf> {
        self.writable_canon.clone()
    }

    pub fn thu_muc_sao_luu(&self) -> PathBuf {
        self.backup_dir_resolved.clone()
    }

    pub fn so_ban_sao_luu_toi_da(&self) -> usize {
        self.cau_hinh.max_backups
    }

    pub fn public_base_url(&self) -> String {
        self.cau_hinh
            .public_base_url
            .as_deref()
            .map(|s| s.trim().trim_end_matches('/'))
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .unwrap_or_else(|| format!("http://{}", self.cau_hinh.bind_addr))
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

    /// Kiểm tra đường dẫn có nằm trong `writable_dirs` (kể cả khi tệp/thư mục đích chưa tồn tại),
    /// chặn `..` và symlink/junction thoát vùng ghi, đồng thời áp dụng `deny_dirs` và `deny_globs`.
    pub fn kiem_tra_duong_dan_ghi(&self, raw: &str) -> Result<PathBuf, String> {
        if self.writable_canon.is_empty() {
            return Err("Từ chối ghi: `writable_dirs` đang rỗng trong cấu hình.".into());
        }
        if raw.trim().is_empty() {
            return Err("Đường dẫn ghi không được để trống.".into());
        }

        let path = Path::new(raw);
        let target_canon = if path.exists() {
            chuan_hoa_ton_tai(path)
                .map_err(|e| format!("Không chuẩn hóa được đường dẫn ghi: {e}"))?
        } else {
            // Tìm thư mục cha gần nhất đã tồn tại, thu thập các thành phần đuôi chưa tồn tại
            let mut duoi: Vec<std::ffi::OsString> = Vec::new();
            let mut cur = Some(path);
            let mut cha_ton_tai: Option<PathBuf> = None;

            while let Some(p) = cur {
                if p.exists() {
                    cha_ton_tai = Some(
                        chuan_hoa_ton_tai(p)
                            .map_err(|e| format!("Không chuẩn hóa được thư mục cha: {e}"))?,
                    );
                    break;
                }
                match p.components().next_back() {
                    Some(Component::Normal(name)) => {
                        duoi.push(name.to_os_string());
                        cur = p.parent();
                    }
                    Some(Component::CurDir) => {
                        cur = p.parent();
                    }
                    Some(Component::ParentDir) => {
                        return Err(
                            "Từ chối ghi: đường dẫn chứa `..` (path traversal không được phép)."
                                .into(),
                        );
                    }
                    _ => {
                        return Err(format!(
                            "Từ chối ghi: không tìm thấy thư mục cha tồn tại cho '{}'.",
                            path.display()
                        ));
                    }
                }
            }

            let mut base = cha_ton_tai.ok_or_else(|| {
                format!(
                    "Từ chối ghi: không tìm thấy thư mục cha tồn tại cho '{}'.",
                    path.display()
                )
            })?;
            for part in duoi.into_iter().rev() {
                base.push(part);
            }
            base
        };

        // 1. Phải nằm trong ít nhất một thư mục writable_dirs
        let trong_writable = self
            .writable_canon
            .iter()
            .any(|g| bat_dau_bang(&target_canon, g));
        if !trong_writable {
            return Err(format!(
                "Từ chối ghi (ngoài vùng `writable_dirs`): {}",
                target_canon.display()
            ));
        }

        // 2. Không nằm trong deny_dirs
        if self
            .deny_canon
            .iter()
            .any(|d| bat_dau_bang(&target_canon, d))
        {
            return Err(format!(
                "Từ chối ghi (nằm trong `deny_dirs`): {}",
                target_canon.display()
            ));
        }

        // 3. Không khớp mẫu nhạy cảm trong deny_globs
        for comp in target_canon.components() {
            if let Component::Normal(os_name) = comp {
                let name = os_name.to_string_lossy().to_ascii_lowercase();
                if la_tep_env_mau(&name) {
                    continue;
                }
                for mau in &self.cau_hinh.deny_globs {
                    if khop_mau_don_gian(&name, &mau.to_ascii_lowercase()) {
                        return Err(format!(
                            "Từ chối ghi (khớp `deny_globs` '{mau}'): {}",
                            target_canon.display()
                        ));
                    }
                }
            }
        }

        Ok(target_canon)
    }

    /// Kiểm tra xem đường dẫn có phải chính là một thư mục gốc trong `writable_dirs` hay không.
    pub fn la_goc_ghi(&self, path: &Path) -> bool {
        let chuan = chuan_hoa_ton_tai(path).unwrap_or_else(|_| path.to_path_buf());
        self.writable_canon.iter().any(|g| bang_duong_dan(&chuan, g))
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
                if la_tep_env_mau(&name) {
                    continue;
                }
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

/// Ngoại lệ an toàn: các tệp mẫu `.env.example`, `.env.sample`, `.env.template` không chứa bí mật thật.
fn la_tep_env_mau(ten_thuong: &str) -> bool {
    matches!(ten_thuong, ".env.example" | ".env.sample" | ".env.template")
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

fn bang_duong_dan(a: &Path, b: &Path) -> bool {
    #[cfg(windows)]
    {
        let sa = a.to_string_lossy().to_ascii_lowercase();
        let sb = b.to_string_lossy().to_ascii_lowercase();
        sa.trim_end_matches(['\\', '/']) == sb.trim_end_matches(['\\', '/'])
    }
    #[cfg(not(windows))]
    {
        a == b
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn tao_engine_tam(ten_test: &str) -> (PathBuf, PolicyEngine) {
        let goc = std::env::temp_dir().join(format!("mcp_test_{ten_test}_{}", std::process::id()));
        let allow_dir = goc.join("allow");
        let outside_dir = goc.join("outside");
        let _ = fs::remove_dir_all(&goc);
        fs::create_dir_all(&allow_dir).unwrap();
        fs::create_dir_all(&outside_dir).unwrap();

        fs::write(allow_dir.join("hop_le.txt"), "ok").unwrap();
        fs::write(allow_dir.join(".env"), "SECRET=1").unwrap();
        fs::write(allow_dir.join(".env.local"), "SECRET=2").unwrap();
        fs::write(allow_dir.join(".env.example"), "API_KEY=your_key_here").unwrap();
        fs::write(allow_dir.join("secret.key"), "KEY=1").unwrap();
        fs::write(outside_dir.join("ngoai.txt"), "outside").unwrap();

        let allow_str = allow_dir.to_string_lossy().replace('\\', "\\\\");
        let audit_str = goc.join("audit.log").to_string_lossy().replace('\\', "\\\\");
        let cfg_path = goc.join("config.toml");
        let toml_text = format!(
            "secure_key = \"test-key-du-dai-it-nhat-32-ky-tu-123456\"\n\
             allow_dirs = [\"{allow_str}\"]\n\
             deny_globs = [\".env\", \".env.*\", \"*.key\"]\n\
             allow_commands = [\"git\"]\n\
             audit_log_path = \"{audit_str}\"\n"
        );
        fs::write(&cfg_path, toml_text).unwrap();

        let engine = PolicyEngine::tu_tep(&cfg_path).unwrap();
        (goc, engine)
    }

    #[test]
    fn test_control_allow_dir_va_tool_hop_le() {
        let (goc, engine) = tao_engine_tam("control");
        let tep = goc.join("allow").join("hop_le.txt");
        assert!(engine.kiem_tra_duong_dan(&tep.to_string_lossy()).is_ok());
        assert!(engine.kiem_tra_tool("doc_tep").is_ok());
        let _ = fs::remove_dir_all(&goc);
    }

    #[test]
    fn test_edge_duong_dan_ngoai_allow_dirs_va_traversal() {
        let (goc, engine) = tao_engine_tam("edge_outside");
        let ngoai = goc.join("outside").join("ngoai.txt");
        let traversal = goc.join("allow").join("..").join("outside").join("ngoai.txt");
        assert!(engine.kiem_tra_duong_dan(&ngoai.to_string_lossy()).is_err());
        assert!(engine.kiem_tra_duong_dan(&traversal.to_string_lossy()).is_err());
        let _ = fs::remove_dir_all(&goc);
    }

    #[test]
    fn test_edge_deny_globs_env_va_key() {
        let (goc, engine) = tao_engine_tam("edge_globs");
        let env_file = goc.join("allow").join(".env");
        let env_local = goc.join("allow").join(".env.local");
        let env_example = goc.join("allow").join(".env.example");
        let key_file = goc.join("allow").join("secret.key");
        assert!(engine.kiem_tra_duong_dan(&env_file.to_string_lossy()).is_err());
        assert!(engine.kiem_tra_duong_dan(&env_local.to_string_lossy()).is_err());
        assert!(engine.kiem_tra_duong_dan(&env_example.to_string_lossy()).is_ok());
        assert!(engine.kiem_tra_duong_dan(&key_file.to_string_lossy()).is_err());
        let _ = fs::remove_dir_all(&goc);
    }

    #[test]
    fn test_handoff_chay_lenh_tat_mac_dinh() {
        let (goc, engine) = tao_engine_tam("handoff_tool");
        assert!(engine.kiem_tra_tool("chay_lenh").is_err());
        let _ = fs::remove_dir_all(&goc);
    }

    #[test]
    fn test_handoff_tham_so_chua_metacharacter() {
        let (goc, engine) = tao_engine_tam("handoff_meta");
        for arg in ["status && whoami", "status;dir", "status|findstr"] {
            assert!(
                engine.kiem_tra_lenh("git", &[arg.to_string()]).is_err(),
                "Phải chặn tham số chứa metacharacter: {arg}"
            );
        }
        let _ = fs::remove_dir_all(&goc);
    }

    fn tao_engine_ghi_tam(ten_test: &str) -> (PathBuf, PolicyEngine) {
        let goc = std::env::temp_dir().join(format!("mcp_write_test_{ten_test}_{}", std::process::id()));
        let allow_dir = goc.join("allow_readonly");
        let write_dir = goc.join("writable");
        let _ = fs::remove_dir_all(&goc);
        fs::create_dir_all(&allow_dir).unwrap();
        fs::create_dir_all(&write_dir).unwrap();

        let allow_str = allow_dir.to_string_lossy().replace('\\', "\\\\");
        let write_str = write_dir.to_string_lossy().replace('\\', "\\\\");
        let audit_str = goc.join("audit.log").to_string_lossy().replace('\\', "\\\\");
        let cfg_path = goc.join("config.toml");
        let toml_text = format!(
            "secure_key = \"test-key-du-dai-it-nhat-32-ky-tu-123456\"\n\
             allow_dirs = [\"{allow_str}\", \"{write_str}\"]\n\
             writable_dirs = [\"{write_str}\"]\n\
             deny_globs = [\".env\", \".env.*\", \"*.key\", \"mcp_config.toml\"]\n\
             allow_commands = [\"git\"]\n\
             audit_log_path = \"{audit_str}\"\n"
        );
        fs::write(&cfg_path, toml_text).unwrap();

        let engine = PolicyEngine::tu_tep(&cfg_path).unwrap();
        (goc, engine)
    }

    #[test]
    fn test_ghi_cho_phep_tep_moi_trong_writable_dirs() {
        let (goc, engine) = tao_engine_ghi_tam("allow_new");
        let tep_moi = goc.join("writable").join("sub").join("moi.txt");
        assert!(engine.kiem_tra_duong_dan_ghi(&tep_moi.to_string_lossy()).is_ok());
        let _ = fs::remove_dir_all(&goc);
    }

    #[test]
    fn test_ghi_chan_allow_dirs_khong_thuoc_writable_dirs() {
        let (goc, engine) = tao_engine_ghi_tam("block_readonly");
        let tep_ro = goc.join("allow_readonly").join("khong_duoc_ghi.txt");
        assert!(engine.kiem_tra_duong_dan_ghi(&tep_ro.to_string_lossy()).is_err());
        let _ = fs::remove_dir_all(&goc);
    }

    #[test]
    fn test_ghi_chan_path_traversal() {
        let (goc, engine) = tao_engine_ghi_tam("block_traversal");
        let trav = goc.join("writable").join("..").join("allow_readonly").join("evil.txt");
        assert!(engine.kiem_tra_duong_dan_ghi(&trav.to_string_lossy()).is_err());
        let _ = fs::remove_dir_all(&goc);
    }

    #[test]
    fn test_ghi_chan_deny_globs_env_va_config() {
        let (goc, engine) = tao_engine_ghi_tam("block_globs");
        let env_p = goc.join("writable").join(".env");
        let cfg_p = goc.join("writable").join("mcp_config.toml");
        assert!(engine.kiem_tra_duong_dan_ghi(&env_p.to_string_lossy()).is_err());
        assert!(engine.kiem_tra_duong_dan_ghi(&cfg_p.to_string_lossy()).is_err());
        let _ = fs::remove_dir_all(&goc);
    }

    #[test]
    fn test_la_goc_ghi_chan_xoa_thu_muc_goc() {
        let (goc, engine) = tao_engine_ghi_tam("block_root");
        let write_dir = goc.join("writable");
        let tep_con = write_dir.join("con.txt");
        assert!(engine.la_goc_ghi(&write_dir));
        assert!(!engine.la_goc_ghi(&tep_con));
        let _ = fs::remove_dir_all(&goc);
    }
}
