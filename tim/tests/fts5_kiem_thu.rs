//! Kiểm thử đơn vị cho chỉ mục SQLite FTS5 (`tim::fts5`):
//! - Gấp dấu tiếng Việt chuẩn (`đ -> d`), tìm có dấu & không dấu, trả snippet + tiêu đề + số dòng.
//! - Chặn thư mục rác mặc định (`.venv`, `.git`, `node_modules`, `__pycache__`, `target`, `.pytest_cache`, `.playwright-cli`).
//! - Không cắt cứng ở ngưỡng 2.000 tệp.
//! - Cập nhật tăng dần khi sửa và xóa tệp `.md` qua `dong_bo_thu_muc_don`.
//! - Phân tầng ưu tiên nhẹ giữa tài liệu tinh chế (tier 0) và vùng đệm thô (tier 1).

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use tim::fts5::{
    dong_bo_cay, dong_bo_thu_muc_don, mo_ket_noi_ghi, truy_van_fts5, THU_MUC_RAC_MAC_DINH,
};

struct ThuMucTam {
    dir: PathBuf,
}

impl ThuMucTam {
    fn moi(ten: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("tim_fts5_test_{ten}_{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        Self { dir }
    }

    fn db_path(&self) -> PathBuf {
        self.dir.join("chi_muc_test.db")
    }

    fn goc(&self) -> PathBuf {
        let p = self.dir.join("kho");
        fs::create_dir_all(&p).unwrap();
        p
    }
}

impl Drop for ThuMucTam {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn fts5_gap_dau_tieng_viet_va_d_gach() {
    let tam = ThuMucTam::moi("viet_d");
    let goc = tam.goc();
    let tep = goc.join("didactic.md");
    fs::write(
        &tep,
        "# Nghiên cứu Đạo hàm & Chướng ngại nhận thức\n\nDòng giới thiệu.\nĐịnh lý đạo hàm giúp học sinh vượt qua chướng ngại nhận thức về giới hạn.\n",
    )
    .unwrap();

    let mut conn = mo_ket_noi_ghi(&tam.db_path()).unwrap();
    let tk = dong_bo_cay(&mut conn, &goc, None).unwrap();
    assert_eq!(tk.da_cap_nhat, 1);

    // 1. Tìm có dấu có 'đ'
    let (kq1, tong1) = truy_van_fts5(&conn, &goc, "Định lý đạo hàm", 10).unwrap();
    assert_eq!(tong1, 1);
    assert_eq!(kq1.len(), 1);
    assert_eq!(kq1[0].tieu_de, "Nghiên cứu Đạo hàm & Chướng ngại nhận thức");
    assert!(kq1[0].dong_dau >= 1);
    assert!(kq1[0].snippet.contains("đạo hàm") || kq1[0].snippet.contains("Đạo hàm"));

    // 2. Tìm không dấu ('đ' -> 'd')
    let (kq2, _) = truy_van_fts5(&conn, &goc, "dinh ly dao ham", 10).unwrap();
    assert_eq!(kq2.len(), 1);

    // 3. Tìm "chướng ngại nhận thức" cả có dấu và không dấu
    let (kq3, _) = truy_van_fts5(&conn, &goc, "chướng ngại nhận thức", 10).unwrap();
    let (kq4, _) = truy_van_fts5(&conn, &goc, "chuong ngai nhan thuc", 10).unwrap();
    assert_eq!(kq3.len(), 1);
    assert_eq!(kq4.len(), 1);
}

#[test]
fn fts5_chan_thu_muc_rac_mac_dinh() {
    let tam = ThuMucTam::moi("chan_rac");
    let goc = tam.goc();

    // Tạo tệp hợp lệ ngoài thư mục rác
    fs::write(goc.join("hop_le.md"), "# Hợp lệ\nTừ khóa đặc trưng xyz_unique_token.\n").unwrap();

    // Tạo tệp nằm trong toàn bộ các thư mục rác mặc định
    for rac in THU_MUC_RAC_MAC_DINH {
        let dir_rac = goc.join(rac);
        fs::create_dir_all(&dir_rac).unwrap();
        fs::write(
            dir_rac.join("bi_chan.md"),
            "# Bị chặn\nTừ khóa đặc trưng xyz_unique_token trong rác.\n",
        )
        .unwrap();
    }

    let mut conn = mo_ket_noi_ghi(&tam.db_path()).unwrap();
    let tk = dong_bo_cay(&mut conn, &goc, None).unwrap();
    assert_eq!(tk.da_cap_nhat, 1, "Chỉ được lập chỉ mục đúng 1 tệp hợp lệ");

    let (kq, tong) = truy_van_fts5(&conn, &goc, "xyz_unique_token", 50).unwrap();
    assert_eq!(tong, 1);
    assert_eq!(kq.len(), 1);
    assert!(kq[0].duong_dan.ends_with("hop_le.md"));
}

#[test]
fn fts5_khong_cat_cung_2000_tep() {
    let tam = ThuMucTam::moi("over_2000");
    let goc = tam.goc();

    // Tạo 2.150 tệp .md rải trong 10 thư mục con
    for nhom in 0..10 {
        let sub = goc.join(format!("nhom_{nhom:02}"));
        fs::create_dir_all(&sub).unwrap();
        for i in 0..215 {
            let idx = nhom * 215 + i;
            let body = if idx == 2149 {
                "# Tệp cuối cùng\nChứa kim trong đáy bể: needle_beyond_2000_limit.\n"
            } else {
                "Nội dung mẫu thông thường.\n"
            };
            fs::write(sub.join(format!("doc_{idx:04}.md")), body).unwrap();
        }
    }

    let mut conn = mo_ket_noi_ghi(&tam.db_path()).unwrap();
    let tk = dong_bo_cay(&mut conn, &goc, None).unwrap();
    assert_eq!(tk.da_cap_nhat, 2150);

    let (kq, tong) = truy_van_fts5(&conn, &goc, "needle_beyond_2000_limit", 10).unwrap();
    assert_eq!(tong, 2150);
    assert_eq!(kq.len(), 1);
    assert!(kq[0].duong_dan.ends_with("doc_2149.md"));
}

#[test]
fn fts5_cap_nhat_tang_dan_khi_sua_va_xoa_tep() {
    let tam = ThuMucTam::moi("tang_dan");
    let goc = tam.goc();
    let sub = goc.join("ghi_chu");
    fs::create_dir_all(&sub).unwrap();
    let tep = sub.join("bai_viet.md");

    fs::write(&tep, "# Bản 1\nNội dung ban đầu: alpha_goc_ban_dau.\n").unwrap();

    let mut conn = mo_ket_noi_ghi(&tam.db_path()).unwrap();
    dong_bo_cay(&mut conn, &goc, None).unwrap();

    let (kq_v1, _) = truy_van_fts5(&conn, &goc, "alpha_goc_ban_dau", 10).unwrap();
    assert_eq!(kq_v1.len(), 1);

    // Sửa nội dung tệp (đổi kích thước để chắc chắn mtime/size thay đổi ngay cả khi clock thô)
    fs::write(
        &tep,
        "# Bản 2\nNội dung đã chỉnh sửa hoàn toàn mới: beta_cap_nhat_moi_nhat_2026.\n",
    )
    .unwrap();
    let tk_sua = dong_bo_thu_muc_don(&mut conn, &sub).unwrap();
    assert_eq!(tk_sua.da_cap_nhat, 1);

    let (kq_cu, _) = truy_van_fts5(&conn, &goc, "alpha_goc_ban_dau", 10).unwrap();
    assert!(kq_cu.is_empty(), "Từ khóa cũ phải biến mất sau khi sửa tệp");

    let (kq_moi, _) = truy_van_fts5(&conn, &goc, "beta_cap_nhat_moi_nhat_2026", 10).unwrap();
    assert_eq!(kq_moi.len(), 1);

    // Xóa tệp và đồng bộ lại 1 cấp thư mục cha
    fs::remove_file(&tep).unwrap();
    let tk_xoa = dong_bo_thu_muc_don(&mut conn, &sub).unwrap();
    assert_eq!(tk_xoa.da_xoa, 1);

    let (kq_sau_xoa, tong_sau_xoa) =
        truy_van_fts5(&conn, &goc, "beta_cap_nhat_moi_nhat_2026", 10).unwrap();
    assert_eq!(tong_sau_xoa, 0);
    assert!(kq_sau_xoa.is_empty());
}

#[test]
fn fts5_phan_tang_tinh_che_uu_tien_hon_vung_dem_tho() {
    let tam = ThuMucTam::moi("phan_tang");
    let goc = tam.goc();
    let tinh_che = goc.join("01_NghienCuu");
    let vung_dem = goc.join("05_Kho_NguyenLieu").join("vung_dem_tho");
    fs::create_dir_all(&tinh_che).unwrap();
    fs::create_dir_all(&vung_dem).unwrap();

    let noi_dung = "# Tài liệu chuẩn\nPhân tích chướng ngại nhận thức trong dạy học toán.\n";
    fs::write(tinh_che.join("tinh_che.md"), noi_dung).unwrap();
    fs::write(vung_dem.join("tho.md"), noi_dung).unwrap();

    let mut conn = mo_ket_noi_ghi(&tam.db_path()).unwrap();
    dong_bo_cay(&mut conn, &goc, None).unwrap();

    let (kq, _) = truy_van_fts5(&conn, &goc, "chướng ngại nhận thức", 10).unwrap();
    assert_eq!(kq.len(), 2);
    assert_eq!(kq[0].tang, 0, "Tài liệu tinh chế (tier 0) phải xếp trên vùng đệm thô");
    assert!(kq[0].duong_dan.ends_with("tinh_che.md"));
    assert_eq!(kq[1].tang, 1);
}

/// Benchmark thực tế trên `D:\NoteBookLLM_Br` (chạy thủ công bằng `-- --ignored --nocapture`).
#[test]
#[ignore]
fn bench_notebookllm_br() {
    let root = Path::new(r"D:\NoteBookLLM_Br");
    assert!(root.is_dir(), "Không tìm thấy D:\\NoteBookLLM_Br");

    let db_path = std::env::temp_dir().join("bench_notebookllm_br_fts5.db");
    let _ = fs::remove_file(&db_path);
    let _ = fs::remove_file(db_path.with_extension("db-wal"));
    let _ = fs::remove_file(db_path.with_extension("db-shm"));

    let mut conn = mo_ket_noi_ghi(&db_path).unwrap();
    let t_build = Instant::now();
    let tk = dong_bo_cay(&mut conn, root, None).unwrap();
    let build_ms = t_build.elapsed().as_secs_f64() * 1000.0;
    let db_mb = fs::metadata(&db_path).map(|m| m.len()).unwrap_or(0) as f64 / (1024.0 * 1024.0);

    // Warm-up 1 lượt
    let _ = truy_van_fts5(&conn, root, "chướng ngại nhận thức", 10).unwrap();

    let t1 = Instant::now();
    let (kq_co_dau, tong1) = truy_van_fts5(&conn, root, "chướng ngại nhận thức", 10).unwrap();
    let ms_co_dau = t1.elapsed().as_secs_f64() * 1000.0;

    let t2 = Instant::now();
    let (kq_khong_dau, tong2) = truy_van_fts5(&conn, root, "chuong ngai nhan thuc", 10).unwrap();
    let ms_khong_dau = t2.elapsed().as_secs_f64() * 1000.0;

    println!("=== BENCHMARK D:\\NoteBookLLM_Br ===");
    println!("da_xet={} | da_cap_nhat={} | build_ms={:.1} | db_mb={:.2}", tk.da_xet, tk.da_cap_nhat, build_ms, db_mb);
    println!("Query co dau   : tong_db={} | hits={} | latency_ms={:.2}", tong1, kq_co_dau.len(), ms_co_dau);
    if let Some(top) = kq_co_dau.first() {
        println!("  Top1 co dau  : [tier={}] {} (L{}) -> {}", top.tang, top.duong_dan, top.dong_dau, top.snippet);
    }
    println!("Query khong dau: tong_db={} | hits={} | latency_ms={:.2}", tong2, kq_khong_dau.len(), ms_khong_dau);
    if let Some(top) = kq_khong_dau.first() {
        println!("  Top1 khongdau: [tier={}] {} (L{}) -> {}", top.tang, top.duong_dan, top.dong_dau, top.snippet);
    }

    assert!(!kq_co_dau.is_empty(), "Phải tìm thấy kết quả cho 'chướng ngại nhận thức'");
    assert!(!kq_khong_dau.is_empty(), "Phải tìm thấy kết quả cho 'chuong ngai nhan thuc'");
    assert!(ms_co_dau <= 15.0, "Độ trễ có dấu vượt 15 ms: {ms_co_dau:.2} ms");
    assert!(ms_khong_dau <= 15.0, "Độ trễ không dấu vượt 15 ms: {ms_khong_dau:.2} ms");

    drop(conn);
    let _ = fs::remove_file(&db_path);
    let _ = fs::remove_file(db_path.with_extension("db-wal"));
    let _ = fs::remove_file(db_path.with_extension("db-shm"));
}
