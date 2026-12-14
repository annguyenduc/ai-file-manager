//! Hệ thống tự sao lưu ngoài Git trước mọi thao tác ghi/vá/xóa và hoàn tác 1 bước (`hoan_tac_sua`).

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static DEM_SAO_LUU: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BanSaoLuu {
    pub id: String,
    pub ts_ms: u128,
    pub duong_dan_goc: String,
    pub hanh_dong: String,
    pub kich_thuoc: u64,
    pub ton_tai_truoc_do: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct KetQuaHoanTac {
    pub backup_id_da_phuc_hoi: String,
    pub backup_id_truoc_khi_hoan_tac: Option<String>,
    pub duong_dan_goc: String,
    pub hanh_dong_ap_dung: String,
}

/// Ghi tệp an toàn (atomic) qua tệp tạm nằm cùng thư mục rồi rename.
pub fn ghi_tep_atomic(dich: &Path, du_lieu: &[u8]) -> Result<(), String> {
    let parent = dich
        .parent()
        .ok_or_else(|| format!("Không xác định được thư mục cha của '{}'.", dich.display()))?;
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let seq = DEM_SAO_LUU.fetch_add(1, Ordering::Relaxed);
    let tmp = parent.join(format!(".mcp_tmp_{}_{}_{}.tmp", std::process::id(), nanos, seq));

    if let Err(e) = fs::write(&tmp, du_lieu) {
        let _ = fs::remove_file(&tmp);
        return Err(format!("Không ghi được tệp tạm: {e}"));
    }
    if let Err(e) = fs::rename(&tmp, dich) {
        let _ = fs::remove_file(&tmp);
        return Err(format!("Không thể đổi tên tệp tạm sang đích: {e}"));
    }
    Ok(())
}

fn sinh_ma_sao_luu() -> (String, u128) {
    let ts_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let seq = DEM_SAO_LUU.fetch_add(1, Ordering::Relaxed);
    let id = format!("{:016}_{:06}_{:06}", ts_ms, std::process::id(), seq);
    (id, ts_ms)
}

fn ma_sao_luu_hop_le(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 80
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

fn bang_duong_dan_luu(a: &str, b: &Path) -> bool {
    let sb = b.to_string_lossy();
    #[cfg(windows)]
    {
        a.trim_end_matches(['\\', '/'])
            .eq_ignore_ascii_case(sb.trim_end_matches(['\\', '/']))
    }
    #[cfg(not(windows))]
    {
        a.trim_end_matches('/') == sb.trim_end_matches('/')
    }
}

/// Sao lưu trạng thái trước khi sửa/ghi/xóa một tệp.
/// Trả về `Ok(None)` nếu đường dẫn là thư mục hoặc symlink (không sao lưu nhị phân thư mục).
pub fn sao_luu_truoc_khi_sua(
    backup_dir: &Path,
    max_backups: usize,
    duong_dan_goc: &Path,
    hanh_dong: &str,
) -> Result<Option<String>, String> {
    fs::create_dir_all(backup_dir)
        .map_err(|e| format!("Không tạo được thư mục sao lưu '{}': {e}", backup_dir.display()))?;

    let (ton_tai_truoc_do, du_lieu) = match fs::symlink_metadata(duong_dan_goc) {
        Ok(meta) => {
            if meta.file_type().is_symlink() || meta.is_dir() {
                return Ok(None);
            }
            let bytes = fs::read(duong_dan_goc)
                .map_err(|e| format!("Không đọc được tệp gốc để sao lưu: {e}"))?;
            (true, Some(bytes))
        }
        Err(_) => (false, None),
    };

    let (id, ts_ms) = sinh_ma_sao_luu();
    let kich_thuoc = du_lieu.as_ref().map(|b| b.len() as u64).unwrap_or(0);

    if let Some(bytes) = du_lieu {
        let bak_path = backup_dir.join(format!("{id}.bak"));
        fs::write(&bak_path, &bytes)
            .map_err(|e| format!("Không ghi được tệp sao lưu '{}': {e}", bak_path.display()))?;
    }

    let meta = BanSaoLuu {
        id: id.clone(),
        ts_ms,
        duong_dan_goc: duong_dan_goc.display().to_string(),
        hanh_dong: hanh_dong.to_string(),
        kich_thuoc,
        ton_tai_truoc_do,
    };
    let meta_json = serde_json::to_vec_pretty(&meta)
        .map_err(|e| format!("Không mã hóa được metadata sao lưu: {e}"))?;
    let meta_path = backup_dir.join(format!("{id}.json"));
    fs::write(&meta_path, &meta_json)
        .map_err(|e| format!("Không ghi được metadata sao lưu '{}': {e}", meta_path.display()))?;

    don_dep_sao_luu_cu(backup_dir, max_backups.max(1));
    Ok(Some(id))
}

fn don_dep_sao_luu_cu(backup_dir: &Path, max_backups: usize) {
    let Ok(entries) = fs::read_dir(backup_dir) else {
        return;
    };
    let mut ids: Vec<String> = entries
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            name.strip_suffix(".json").map(|s| s.to_string())
        })
        .collect();

    if ids.len() <= max_backups {
        return;
    }
    ids.sort();
    let so_can_xoa = ids.len() - max_backups;
    for cu in ids.into_iter().take(so_can_xoa) {
        let _ = fs::remove_file(backup_dir.join(format!("{cu}.json")));
        let _ = fs::remove_file(backup_dir.join(format!("{cu}.bak")));
    }
}

/// Liệt kê các bản sao lưu gần nhất (mới nhất lên đầu), có thể lọc theo đường dẫn gốc.
pub fn liet_ke_sao_luu(
    backup_dir: &Path,
    duong_dan_loc: Option<&Path>,
    gioi_han: usize,
) -> Result<Vec<BanSaoLuu>, String> {
    if !backup_dir.exists() {
        return Ok(Vec::new());
    }
    let entries = fs::read_dir(backup_dir)
        .map_err(|e| format!("Không đọc được thư mục sao lưu '{}': {e}", backup_dir.display()))?;

    let mut danh_sach: Vec<BanSaoLuu> = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let Ok(raw) = fs::read_to_string(&path) else {
            continue;
        };
        let Ok(meta) = serde_json::from_str::<BanSaoLuu>(&raw) else {
            continue;
        };
        if let Some(loc) = duong_dan_loc {
            if !bang_duong_dan_luu(&meta.duong_dan_goc, loc) {
                continue;
            }
        }
        danh_sach.push(meta);
    }

    danh_sach.sort_by(|a, b| b.id.cmp(&a.id));
    danh_sach.truncate(gioi_han.clamp(1, 200));
    Ok(danh_sach)
}

/// Tìm một bản sao lưu cụ thể theo `backup_id` hoặc lấy bản mới nhất (lọc theo `duong_dan_loc` nếu có).
pub fn tim_ban_sao_luu(
    backup_dir: &Path,
    backup_id: Option<&str>,
    duong_dan_loc: Option<&Path>,
) -> Result<BanSaoLuu, String> {
    if let Some(id) = backup_id.map(str::trim).filter(|s| !s.is_empty()) {
        if !ma_sao_luu_hop_le(id) {
            return Err(format!("`backup_id` không hợp lệ: '{id}'."));
        }
        let meta_path = backup_dir.join(format!("{id}.json"));
        let raw = fs::read_to_string(&meta_path)
            .map_err(|_| format!("Không tìm thấy bản sao lưu '{id}'."))?;
        let meta: BanSaoLuu = serde_json::from_str(&raw)
            .map_err(|e| format!("Metadata sao lưu '{id}' bị hỏng: {e}"))?;
        return Ok(meta);
    }

    let ds = liet_ke_sao_luu(backup_dir, duong_dan_loc, 1)?;
    ds.into_iter()
        .next()
        .ok_or_else(|| "Không có bản sao lưu nào phù hợp để hoàn tác.".to_string())
}

/// Khôi phục tệp từ bản sao lưu `ban` vào `dich_da_kiem_tra`.
/// Tự động sao lưu trạng thái hiện tại trước khi ghi đè ngược lại để chống mất dữ liệu khi hoàn tác nhầm.
pub fn thuc_hien_hoan_tac(
    backup_dir: &Path,
    max_backups: usize,
    ban: &BanSaoLuu,
    dich_da_kiem_tra: &Path,
) -> Result<KetQuaHoanTac, String> {
    let truoc_hoan_tac =
        sao_luu_truoc_khi_sua(backup_dir, max_backups, dich_da_kiem_tra, "truoc_hoan_tac")?;

    let hanh_dong_ap_dung = if ban.ton_tai_truoc_do {
        let bak_path: PathBuf = backup_dir.join(format!("{}.bak", ban.id));
        let bytes = fs::read(&bak_path).map_err(|e| {
            format!(
                "Không đọc được nội dung sao lưu '{}' để khôi phục: {e}",
                bak_path.display()
            )
        })?;
        if let Some(parent) = dich_da_kiem_tra.parent() {
            if !parent.exists() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("Không tạo lại được thư mục cha: {e}"))?;
            }
        }
        ghi_tep_atomic(dich_da_kiem_tra, &bytes)?;
        "khoi_phuc_noi_dung"
    } else {
        if dich_da_kiem_tra.exists() {
            let meta = fs::symlink_metadata(dich_da_kiem_tra)
                .map_err(|e| format!("Không kiểm tra được tệp đích: {e}"))?;
            if meta.is_file() {
                fs::remove_file(dich_da_kiem_tra)
                    .map_err(|e| format!("Không xóa được tệp mới tạo khi hoàn tác: {e}"))?;
            }
        }
        "xoa_tep_moi_tao"
    };

    Ok(KetQuaHoanTac {
        backup_id_da_phuc_hoi: ban.id.clone(),
        backup_id_truoc_khi_hoan_tac: truoc_hoan_tac,
        duong_dan_goc: dich_da_kiem_tra.display().to_string(),
        hanh_dong_ap_dung: hanh_dong_ap_dung.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tao_thu_muc_test(ten: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("mcp_backup_{ten}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn test_sao_luu_va_hoan_tac_tep_ton_tai() {
        let goc = tao_thu_muc_test("existing");
        let bak_dir = goc.join("backups");
        let tep = goc.join("demo.txt");
        fs::write(&tep, "ban goc v1").unwrap();

        let id1 = sao_luu_truoc_khi_sua(&bak_dir, 50, &tep, "va_tep")
            .unwrap()
            .expect("phai co backup_id");
        fs::write(&tep, "ban sua loi v2").unwrap();

        let ban = tim_ban_sao_luu(&bak_dir, Some(&id1), None).unwrap();
        let kq = thuc_hien_hoan_tac(&bak_dir, 50, &ban, &tep).unwrap();
        assert_eq!(kq.hanh_dong_ap_dung, "khoi_phuc_noi_dung");
        assert!(kq.backup_id_truoc_khi_hoan_tac.is_some());
        assert_eq!(fs::read_to_string(&tep).unwrap(), "ban goc v1");

        // Có thể hoàn tác ngược lại bản v2 vừa sao lưu trước khi undo
        let ban_v2 = tim_ban_sao_luu(&bak_dir, kq.backup_id_truoc_khi_hoan_tac.as_deref(), None).unwrap();
        thuc_hien_hoan_tac(&bak_dir, 50, &ban_v2, &tep).unwrap();
        assert_eq!(fs::read_to_string(&tep).unwrap(), "ban sua loi v2");

        let _ = fs::remove_dir_all(&goc);
    }

    #[test]
    fn test_sao_luu_va_hoan_tac_tep_moi_tao() {
        let goc = tao_thu_muc_test("newfile");
        let bak_dir = goc.join("backups");
        let tep_moi = goc.join("tao_moi.txt");

        let id = sao_luu_truoc_khi_sua(&bak_dir, 50, &tep_moi, "ghi_tep")
            .unwrap()
            .expect("phai co backup_id");
        fs::write(&tep_moi, "noi dung moi").unwrap();
        assert!(tep_moi.exists());

        let ban = tim_ban_sao_luu(&bak_dir, Some(&id), None).unwrap();
        assert!(!ban.ton_tai_truoc_do);
        let kq = thuc_hien_hoan_tac(&bak_dir, 50, &ban, &tep_moi).unwrap();
        assert_eq!(kq.hanh_dong_ap_dung, "xoa_tep_moi_tao");
        assert!(!tep_moi.exists());

        let _ = fs::remove_dir_all(&goc);
    }

    #[test]
    fn test_don_dep_gioi_han_max_backups() {
        let goc = tao_thu_muc_test("cap");
        let bak_dir = goc.join("backups");
        let tep = goc.join("counter.txt");

        let mut ids = Vec::new();
        for i in 1..=7 {
            fs::write(&tep, format!("v{i}")).unwrap();
            let id = sao_luu_truoc_khi_sua(&bak_dir, 3, &tep, "ghi_tep")
                .unwrap()
                .unwrap();
            ids.push(id);
        }

        let ds = liet_ke_sao_luu(&bak_dir, None, 20).unwrap();
        assert_eq!(ds.len(), 3);
        assert_eq!(ds[0].id, ids[6]);
        assert_eq!(ds[1].id, ids[5]);
        assert_eq!(ds[2].id, ids[4]);

        let _ = fs::remove_dir_all(&goc);
    }
}
