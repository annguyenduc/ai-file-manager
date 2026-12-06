//! Store cleanup: drop the least recently used images when over the limit, then reclaim free space.
//! Dọn kho: bỏ hình lâu không dùng nhất khi vượt giới hạn, rồi thu hồi chỗ trống.
use crate::kho_sql;
use rusqlite::Connection;

/// When over the limit, clean down to 90 percent of the limit, to avoid cleaning continuously.
/// Khi vượt giới hạn thì dọn xuống còn 90 phần trăm giới hạn, để không phải dọn liên tục.
const DON_XUONG: f64 = 0.9;
/// Estimated per-row overhead besides the data (index, row header).
/// Chi phí ước tính mỗi dòng ngoài phần dữ liệu (chỉ mục, đầu dòng).
const PHI_DONG: i64 = 120;

/// Drop the rows with the oldest `dung_luc` until used space ≤ 90% of the limit.
/// Returns the number of rows dropped.
/// Bỏ các dòng có `dung_luc` cũ nhất cho tới khi dung lượng dùng ≤ 90% giới hạn.
/// Trả số dòng đã bỏ.
pub(crate) fn theo_gioi_han(kn: &Connection, gioi_han: u64) -> rusqlite::Result<usize> {
    let mut tong = 0;
    // Computed in pages so it may be slightly off; repeat a few times to be sure.
    // Tính theo trang nên có thể lệch chút; lặp vài lần cho chắc.
    for _ in 0..4 {
        let dung = kho_sql::byte_dung(kn)?;
        if dung <= gioi_han {
            break;
        }
        let can_bo = (dung as f64 - gioi_han as f64 * DON_XUONG).max(1.0) as i64;
        let bo = bo_cu_nhat(kn, can_bo)?;
        tong += bo;
        if bo == 0 {
            break;
        }
    }
    Ok(tong)
}

fn bo_cu_nhat(kn: &Connection, can_bo: i64) -> rusqlite::Result<usize> {
    kn.execute_batch("BEGIN IMMEDIATE;")?;
    let kq = (|| {
        let mut chon = Vec::new();
        {
            let mut c = kn.prepare_cached(
                "SELECT id, COALESCE(length(du_lieu), 0) FROM hinh ORDER BY dung_luc ASC, id ASC",
            )?;
            let mut dong = c.query([])?;
            let mut da = 0i64;
            while let Some(h) = dong.next()? {
                chon.push(h.get::<_, i64>(0)?);
                da += h.get::<_, i64>(1)? + PHI_DONG;
                if da >= can_bo {
                    break;
                }
            }
        }
        let mut xoa = kn.prepare_cached("DELETE FROM hinh WHERE id = ?1")?;
        for id in &chon {
            xoa.execute([id])?;
        }
        Ok(chon.len())
    })();
    kn.execute_batch(if kq.is_ok() { "COMMIT;" } else { "ROLLBACK;" })?;
    kq
}

/// Reclaim free pages so the file shrinks. Stores created by this library use
/// auto_vacuum = INCREMENTAL, so a partial `incremental_vacuum` is enough; older
/// stores without that mode run `VACUUM` when free pages exceed 1/4.
/// `toi_da_trang` = 0 reclaims everything. Returns true if free pages remain.
/// Thu hồi trang trống để tệp co lại. Kho tạo bởi thư viện này dùng
/// auto_vacuum = INCREMENTAL nên chỉ cần `incremental_vacuum` từng phần; kho
/// cũ không có chế độ đó thì chạy `VACUUM` khi trang trống quá 1/4.
/// `toi_da_trang` = 0 là thu hồi hết. Trả true nếu còn trang trống.
pub(crate) fn thu_hoi(kn: &Connection, toi_da_trang: i64) -> rusqlite::Result<bool> {
    let (so, trong, _) = kho_sql::trang(kn)?;
    if trong == 0 {
        return Ok(false);
    }
    let che_do: i64 = kn.query_row("PRAGMA auto_vacuum", [], |h| h.get(0))?;
    if che_do == 2 {
        let n = if toi_da_trang > 0 { toi_da_trang.min(trong) } else { trong };
        // incremental_vacuum returns one row per page; read them all so the statement completes.
        // incremental_vacuum trả một dòng cho mỗi trang; đọc hết để lệnh chạy xong.
        let mut c = kn.prepare(&format!("PRAGMA incremental_vacuum({n})"))?;
        let mut dong = c.query([])?;
        while dong.next()?.is_some() {}
    } else if trong * 4 > so {
        kn.execute_batch("VACUUM;")?;
    } else {
        return Ok(false);
    }
    let (_, con, _) = kho_sql::trang(kn)?;
    if con == 0 || che_do != 2 {
        // Checkpoint the WAL into the main file and truncate it; if another process is reading, skip this time.
        // Chép WAL về tệp chính và cắt WAL; tiến trình khác đang đọc thì bỏ qua lần này.
        let _ = kn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()));
    }
    Ok(con > 0 && che_do == 2)
}
