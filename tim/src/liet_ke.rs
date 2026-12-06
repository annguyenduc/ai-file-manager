//! List the children of a folder: by handle (used when walking the tree) and
//! by file ID via OpenFileById (used for journal-based updates, since the journal
//! gives only the parent folder ID, not names). Taken from the phase-1 measurement code.
//! Liệt kê mục con của một thư mục: theo tay cầm (dùng khi duyệt cây) và
//! theo mã tệp bằng OpenFileById (dùng khi cập nhật theo nhật ký, vì nhật ký
//! chỉ cho mã thư mục cha chứ không cho tên). Lấy lại từ mã đo pha 1.

use std::ffi::c_void;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::win::*;

/// A just-listed child entry; its name is in `LietKe::blob` at `off..off + dai`.
/// Một mục con vừa liệt kê; tên nằm trong `LietKe::blob` ở `off..off + dai`.
pub struct MucLK {
    pub off: u32,
    pub dai: u32,
    pub la_tm: bool,
    /// Folder is a junction/symlink: record the name, do not go inside.
    /// Thư mục là junction/symlink: ghi tên, không đi vào trong.
    pub la_lk: bool,
    pub frn: u64,
}

#[derive(Default)]
pub struct LietKe {
    pub blob: Vec<u8>,
    pub muc: Vec<MucLK>,
}

impl LietKe {
    pub fn ten(&self, j: usize) -> &[u8] {
        let m = &self.muc[j];
        &self.blob[m.off as usize..(m.off + m.dai) as usize]
    }

    /// Add one entry (used for tests with fake listings).
    /// Thêm một mục (dùng cho kiểm thử với danh sách giả).
    #[cfg(test)]
    pub fn them(&mut self, ten: &str, la_tm: bool, la_lk: bool, frn: u64) {
        let off = self.blob.len() as u32;
        self.blob.extend_from_slice(ten.as_bytes());
        self.blob.push(0);
        self.muc.push(MucLK { off, dai: ten.len() as u32, la_tm, la_lk, frn });
    }
}

/// List an opened folder with the FileIdExtdDirectoryInfo class (gives file ID and reparse
/// tag). Calls `f(UTF-16 name, attributes, reparse tag, file ID)` for each
/// entry, skipping "." and "..". Errors return (error code, true if it failed on the first call).
/// Liệt kê thư mục đã mở bằng lớp FileIdExtdDirectoryInfo (có mã tệp và thẻ
/// reparse). Gọi `f(tên UTF-16, thuộc tính, thẻ reparse, mã tệp)` cho từng
/// mục, bỏ "." và "..". Lỗi trả về (mã lỗi, true nếu hỏng ngay lần gọi đầu).
pub fn liet_ke_tay<F: FnMut(&[u16], u32, u32, u64)>(h: isize, dem: &mut [u64], mut f: F) -> Result<(), (u32, bool)> {
    liet_ke_tay_day(h, dem, |ten, attrs, the, frn, _, _| f(ten, attrs, the, frn))
}

/// Like `liet_ke_tay`, plus size (bytes) and modification time (FILETIME, 100 ns since 1601).
/// Như `liet_ke_tay`, thêm kích thước (byte) và giờ sửa (FILETIME, 100 ns từ 1601).
pub fn liet_ke_tay_day<F: FnMut(&[u16], u32, u32, u64, u64, i64)>(h: isize, dem: &mut [u64], mut f: F) -> Result<(), (u32, bool)> {
    let kich = (dem.len() * 8) as u32;
    let goc = dem.as_mut_ptr() as *mut u8;
    let mut dau = true;
    loop {
        // Class 19 = FileIdExtdDirectoryInfo
        // Lớp 19 = FileIdExtdDirectoryInfo
        let ok = unsafe { GetFileInformationByHandleEx(h, 19, goc as *mut c_void, kich) };
        if ok == 0 {
            let ma = loi_cuoi();
            if ma == ERROR_NO_MORE_FILES {
                return Ok(());
            }
            return Err((ma, dau));
        }
        dau = false;
        let mut vt = 0usize;
        loop {
            // FILE_ID_EXTD_DIR_INFO layout: NextEntryOffset @0, LastWriteTime @24,
            // Bố cục FILE_ID_EXTD_DIR_INFO: NextEntryOffset @0, LastWriteTime @24,
            // EndOfFile @40, FileAttributes @56, FileNameLength @60,
            // ReparsePointTag @68, FileId (128 bit) @72, FileName @88.
            let (ke, attrs, ten, the, frn, co, sua) = unsafe {
                let p = goc.add(vt);
                let ke = *(p as *const u32) as usize;
                let sua = *(p.add(24) as *const i64);
                let co = *(p.add(40) as *const u64);
                let attrs = *(p.add(56) as *const u32);
                let dai = *(p.add(60) as *const u32) as usize / 2;
                let the = *(p.add(68) as *const u32);
                let frn = *(p.add(72) as *const u64); // low 64 bits = NTFS file ID / 64 bit thấp = mã tệp NTFS
                let ten = std::slice::from_raw_parts(p.add(88) as *const u16, dai);
                (ke, attrs, ten, the, frn, co, sua)
            };
            let la_cham = ten == [b'.' as u16] || ten == [b'.' as u16, b'.' as u16];
            if !la_cham {
                f(ten, attrs, the, frn, co, sua);
            }
            if ke == 0 {
                break;
            }
            vt += ke;
        }
    }
}

/// Open a folder by file ID and list it. `goi_y` is any handle on the same drive.
/// Mở thư mục theo mã tệp rồi liệt kê. `goi_y` là tay cầm bất kỳ trên cùng ổ.
pub fn liet_ke_theo_ma(goi_y: isize, frn: u64, dem: &mut [u64]) -> Result<LietKe, u32> {
    let mt = MoTaMaTep { kich: 24, loai: 0, ma: frn as i64, dem: 0 };
    // FILE_LIST_DIRECTORY | FILE_READ_ATTRIBUTES | SYNCHRONIZE
    let h = unsafe { OpenFileById(goi_y, &mt, 0x0010_0081, 7, std::ptr::null_mut(), 0x0220_0000) };
    if h == INVALID_HANDLE {
        return Err(loi_cuoi());
    }
    let tay = Tay(h);
    let mut lk = LietKe::default();
    // Class 9 = FileAttributeTagInfo: attributes and reparse tag
    // Lớp 9 = FileAttributeTagInfo: thuộc tính và thẻ reparse
    let mut tt = [0u32; 2];
    if unsafe { GetFileInformationByHandleEx(tay.0, 9, tt.as_mut_ptr() as *mut c_void, 8) } == 0 {
        return Err(loi_cuoi());
    }
    if tt[0] & FILE_ATTRIBUTE_DIRECTORY == 0 {
        return Err(267); // ERROR_DIRECTORY: this ID is no longer a folder / ERROR_DIRECTORY: mã này không còn là thư mục
    }
    if tt[0] & FILE_ATTRIBUTE_REPARSE_POINT != 0 && tt[1] & THE_BI_DANH != 0 {
        return Ok(lk); // junction/symlink: do not go inside / junction/symlink: không đi vào trong
    }
    let r = liet_ke_tay(tay.0, dem, |ten, attrs, the, frn_con| {
        let off = lk.blob.len() as u32;
        them_ten(&mut lk.blob, ten);
        let la_tm = attrs & FILE_ATTRIBUTE_DIRECTORY != 0;
        lk.muc.push(MucLK {
            off,
            dai: lk.blob.len() as u32 - off - 1,
            la_tm,
            la_lk: la_tm && attrs & FILE_ATTRIBUTE_REPARSE_POINT != 0 && the & THE_BI_DANH != 0,
            frn: frn_con,
        });
    });
    r.map(|_| lk).map_err(|(ma, _)| ma)
}

/// List many folders by file ID, split across up to `so_luong` threads.
/// Liệt kê nhiều thư mục theo mã tệp, chia cho tối đa `so_luong` luồng.
pub fn liet_ke_nhieu(goi_y: isize, ds: &[u64], so_luong: usize) -> Vec<Result<LietKe, u32>> {
    let n = ds.len();
    let k = so_luong.min(n.div_ceil(16)).max(1);
    if k == 1 {
        let mut dem = vec![0u64; 8192];
        return ds.iter().map(|&f| liet_ke_theo_ma(goi_y, f, &mut dem)).collect();
    }
    let chi_so = AtomicUsize::new(0);
    let cac: Vec<Vec<(usize, Result<LietKe, u32>)>> = std::thread::scope(|s| {
        let hs: Vec<_> = (0..k)
            .map(|_| {
                s.spawn(|| {
                    let mut dem = vec![0u64; 8192]; // 64 KB
                    let mut v = Vec::new();
                    loop {
                        let i = chi_so.fetch_add(1, Ordering::Relaxed);
                        if i >= n {
                            break;
                        }
                        v.push((i, liet_ke_theo_ma(goi_y, ds[i], &mut dem)));
                    }
                    v
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap_or_default()).collect()
    });
    let mut ra: Vec<Result<LietKe, u32>> = (0..n).map(|_| Err(0)).collect();
    for v in cac {
        for (i, r) in v {
            ra[i] = r;
        }
    }
    ra
}
