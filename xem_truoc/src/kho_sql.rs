//! SQLite store file: schema, opening connections, reading one image, measuring space.
//! Tệp kho SQLite: lược đồ, mở kết nối, đọc một hình, đo dung lượng.
//!
//! Table `hinh`: each row is one source file at one size.
//!   khoa       lowercase path
//!   co         long side (96, 256...)
//!   ngay_sua   seconds since 1970 of the source file when the image was created
//!   kich_thuoc byte size of the source file when the image was created
//!   dang       0 = no image, 1 = JPEG, 2 = PNG
//!   dung_luc   seconds since 1970 of the last use (written in batches)
//!   du_lieu    compressed image (NULL when there is no image)
//! Bảng `hinh`: mỗi dòng là một tệp gốc ở một cỡ.
//!   khoa       đường dẫn chữ thường
//!   co         cạnh dài (96, 256...)
//!   ngay_sua   giây từ 1970 của tệp gốc lúc tạo hình
//!   kich_thuoc số byte của tệp gốc lúc tạo hình
//!   dang       0 = không có hình, 1 = JPEG, 2 = PNG
//!   dung_luc   giây từ 1970 lần dùng gần nhất (ghi gộp)
//!   du_lieu    hình đã nén (NULL khi không có hình)
use rusqlite::{Connection, OptionalExtension};
use std::path::Path;
use std::time::Duration;

/// Schema version, stored in `PRAGMA user_version`. 2: pictures shrunk by the WIC scaler had red
/// and blue swapped before (fixed in `wic.rs`), so the thumbnails saved by version 1 are dropped.
/// Phiên bản lược đồ, lưu ở `PRAGMA user_version`. 2: ảnh thu bằng bộ thu của WIC trước đây bị
/// đảo đỏ và lam (đã sửa ở `wic.rs`), nên các hình thu nhỏ bản 1 đã lưu bị bỏ.
/// 3: pages of documents are made from their content (`trang/`); older pictures are dropped.
/// 3: trang tài liệu dựng từ nội dung (`trang/`); hình cũ bị bỏ.
pub(crate) const PHIEN_BAN: i32 = 3;
/// Wait time when another process holds the write lock.
/// Thời gian chờ khi tiến trình khác đang giữ khoá ghi.
pub(crate) const CHO_KHOA: Duration = Duration::from_secs(10);

const LUOC_DO: &str = "
CREATE TABLE IF NOT EXISTS hinh (
    id INTEGER PRIMARY KEY,
    khoa TEXT NOT NULL,
    co INTEGER NOT NULL,
    ngay_sua INTEGER NOT NULL,
    kich_thuoc INTEGER NOT NULL,
    dang INTEGER NOT NULL,
    dung_luc INTEGER NOT NULL,
    du_lieu BLOB
);
CREATE UNIQUE INDEX IF NOT EXISTS hinh_khoa ON hinh(khoa, co);
CREATE INDEX IF NOT EXISTS hinh_dung_luc ON hinh(dung_luc);
";

/// Open a connection (read or write) with a lock timeout and a small page cache.
/// Mở một kết nối (đọc hoặc ghi) với thời gian chờ khoá và bộ đệm trang nhỏ.
pub(crate) fn mo_ket_noi(p: &Path, bo_dem_kb: i64) -> rusqlite::Result<Connection> {
    let kn = Connection::open(p)?;
    kn.busy_timeout(CHO_KHOA)?;
    kn.execute_batch(&format!("PRAGMA cache_size = -{bo_dem_kb}; PRAGMA synchronous = NORMAL;"))?;
    Ok(kn)
}

/// Create the schema if the store is new. Two processes doing this at once cause no damage:
/// table creation runs in an IMMEDIATE transaction, so only one side does it.
/// Tạo lược đồ nếu kho mới. Hai tiến trình cùng làm việc này cũng không hỏng:
/// phần tạo bảng nằm trong giao dịch IMMEDIATE, chỉ một bên làm.
pub(crate) fn khoi_tao(kn: &Connection) -> rusqlite::Result<()> {
    // auto_vacuum can only be set while the store has no tables; on older stores this statement does nothing.
    // auto_vacuum chỉ đặt được khi kho chưa có bảng nào; kho cũ thì lệnh này không làm gì.
    kn.execute_batch("PRAGMA auto_vacuum = INCREMENTAL;")?;
    let _: String = kn.query_row("PRAGMA journal_mode = WAL", [], |h| h.get(0))?;
    // The WAL does not shrink by itself: limit it to 16 MiB after each checkpoint.
    // WAL không tự co: giới hạn 16 MiB sau mỗi lần chép về tệp chính.
    let _: i64 = kn.query_row("PRAGMA journal_size_limit = 16777216", [], |h| h.get(0))?;
    kn.execute_batch("BEGIN IMMEDIATE;")?;
    let kq = (|| {
        let pb: i32 = kn.query_row("PRAGMA user_version", [], |h| h.get(0))?;
        if pb < PHIEN_BAN {
            kn.execute_batch(LUOC_DO)?;
            if pb > 0 {
                // Made again from the files when next shown.
                // Lần hiện sau tạo lại từ tệp.
                kn.execute_batch("DELETE FROM hinh;")?;
            }
            kn.execute_batch(&format!("PRAGMA user_version = {PHIEN_BAN};"))?;
        }
        Ok(())
    })();
    kn.execute_batch(if kq.is_ok() { "COMMIT;" } else { "ROLLBACK;" })?;
    kq
}

/// One store row.
/// Một dòng kho.
pub(crate) struct Dong {
    pub id: i64,
    pub ngay_sua: i64,
    pub kich_thuoc: i64,
    pub dang: i64,
    pub dung_luc: i64,
    pub du_lieu: Option<Vec<u8>>,
}

/// Read the row for (key, size), if any.
/// Đọc dòng của (khoá, cỡ), có hoặc không.
pub(crate) fn doc(kn: &Connection, khoa: &str, co: u32) -> rusqlite::Result<Option<Dong>> {
    let mut c = kn.prepare_cached(
        "SELECT id, ngay_sua, kich_thuoc, dang, dung_luc, du_lieu FROM hinh WHERE khoa = ?1 AND co = ?2",
    )?;
    c.query_row(rusqlite::params![khoa, co], |h| {
        Ok(Dong {
            id: h.get(0)?,
            ngay_sua: h.get(1)?,
            kich_thuoc: h.get(2)?,
            dang: h.get(3)?,
            dung_luc: h.get(4)?,
            du_lieu: h.get(5)?,
        })
    })
    .optional()
}

/// Page count, free page count, page size.
/// Số trang, số trang trống, cỡ trang.
pub(crate) fn trang(kn: &Connection) -> rusqlite::Result<(i64, i64, i64)> {
    let so: i64 = kn.query_row("PRAGMA page_count", [], |h| h.get(0))?;
    let trong: i64 = kn.query_row("PRAGMA freelist_count", [], |h| h.get(0))?;
    let co: i64 = kn.query_row("PRAGMA page_size", [], |h| h.get(0))?;
    Ok((so, trong, co))
}

/// Used space (pages with data × page size). This is the number compared with the limit.
/// Dung lượng đang dùng (trang có dữ liệu × cỡ trang). Đây là số so với giới hạn.
pub(crate) fn byte_dung(kn: &Connection) -> rusqlite::Result<u64> {
    let (so, trong, co) = trang(kn)?;
    Ok(((so - trong).max(0) * co) as u64)
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    /// A version 1 store drops its thumbnails when opened (they may have red and blue swapped).
    /// Kho bản 1 bỏ các hình thu nhỏ khi mở (có thể bị đảo đỏ và lam).
    #[test]
    fn kho_ban_1_bo_hinh_cu() {
        let kn = Connection::open_in_memory().unwrap();
        kn.execute_batch(LUOC_DO).unwrap();
        kn.execute_batch("INSERT INTO hinh (khoa, co, ngay_sua, kich_thuoc, dang, dung_luc) VALUES ('a', 96, 1, 1, 0, 1); PRAGMA user_version = 1;").unwrap();
        khoi_tao(&kn).unwrap();
        let (so, pb): (i64, i32) = (
            kn.query_row("SELECT COUNT(*) FROM hinh", [], |h| h.get(0)).unwrap(),
            kn.query_row("PRAGMA user_version", [], |h| h.get(0)).unwrap(),
        );
        assert_eq!((so, pb), (0, PHIEN_BAN));
        // Opening again at the current version keeps the rows.
        // Mở lại ở bản hiện tại thì giữ các dòng.
        kn.execute_batch("INSERT INTO hinh (khoa, co, ngay_sua, kich_thuoc, dang, dung_luc) VALUES ('b', 96, 1, 1, 0, 1);").unwrap();
        khoi_tao(&kn).unwrap();
        assert_eq!(kn.query_row("SELECT COUNT(*) FROM hinh", [], |h| h.get::<_, i64>(0)).unwrap(), 1);
    }
}
