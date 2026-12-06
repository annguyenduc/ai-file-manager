//! Protocol between the application (normal rights) and the background index process (elevated)
//! over a named pipe. READ-ONLY: query names, view status, request a cross-check. There is
//! no command that writes, deletes, runs programs or touches the registry.
//! Giao thức giữa ứng dụng (quyền thường) và tiến trình chỉ mục nền (quyền
//! cao) qua ống có tên. CHỈ ĐỌC: hỏi tên, xem trạng thái, xin đối chiếu. Không
//! có lệnh nào ghi, xoá, chạy chương trình hay đụng registry.
//!
//! Message frame (little-endian integers):
//!   4-byte signature | version u8 | command or reply code u8 | 0u16 | body length u32 | body
//! Khung tin (số nguyên little-endian):
//!   dấu 4 byte | phiên bản u8 | lệnh hoặc mã trả lời u8 | 0u16 | độ dài thân u32 | thân
//!
//! Request (signature "QLTC"), body at most `TRAN_YEU_CAU` bytes:
//!   1 TIM        : limit u32 | UTF-8 query (1..=`TRAN_TRUY_VAN` bytes)
//!   2 TRANG_THAI : empty body
//!   3 SO_KHOP    : empty body (the index side takes its own ENUM snapshot, returns counts only)
//!   4 TIM_TRONG  : limit u32 | query length u16 | UTF-8 query | UTF-8 folder
//!                  (the rest, 1..=`TRAN_THU_MUC` bytes): search in that folder and
//!                  all subfolders. Older index builds do not know this command, reply
//!                  `YeuCauSai` and close the pipe; the app side treats that as "unavailable".
//! Reply (signature "QLTR"), body at most `TRAN_TRA_LOI` bytes:
//!   TIM, TIM_TRONG : total matches u64 | entry count u32 | per entry: flags u8 (bit 0 = folder) | length u16 | UTF-8 path
//!   TRANG_THAI, SO_KHOP : UTF-8 text, one "key=value" per line (no file names)
//! Yêu cầu (dấu "QLTC"), thân tối đa `TRAN_YEU_CAU` byte:
//!   1 TIM        : giới hạn u32 | truy vấn UTF-8 (1..=`TRAN_TRUY_VAN` byte)
//!   2 TRANG_THAI : thân rỗng
//!   3 SO_KHOP    : thân rỗng (bên chỉ mục tự chụp ENUM, chỉ trả số đếm)
//!   4 TIM_TRONG  : giới hạn u32 | độ dài truy vấn u16 | truy vấn UTF-8 | thư mục UTF-8
//!                  (phần còn lại, 1..=`TRAN_THU_MUC` byte): tìm trong thư mục đó và
//!                  mọi thư mục con. Bản chỉ mục cũ không biết lệnh này, trả
//!                  `YeuCauSai` rồi đóng ống; bên ứng dụng coi đó là "không dùng được".
//! Trả lời (dấu "QLTR"), thân tối đa `TRAN_TRA_LOI` byte:
//!   TIM, TIM_TRONG : tổng số khớp u64 | số mục u32 | mỗi mục: cờ u8 (bit 0 = thư mục) | độ dài u16 | đường dẫn UTF-8
//!   TRANG_THAI, SO_KHOP : văn bản UTF-8 "khoá=giá trị" mỗi dòng (không có tên tệp)

pub const DAU_YEU_CAU: [u8; 4] = *b"QLTC";
pub const DAU_TRA_LOI: [u8; 4] = *b"QLTR";
pub const PHIEN_BAN: u8 = 1;
pub const DAI_DAU: usize = 12;
/// Longest request body (bytes).
/// Thân yêu cầu dài nhất (byte).
pub const TRAN_YEU_CAU: u32 = 4096;
/// Longest query (UTF-8 bytes).
/// Truy vấn dài nhất (byte UTF-8).
pub const TRAN_TRUY_VAN: usize = 1024;
/// Most results per query.
/// Số kết quả nhiều nhất một lần hỏi.
pub const TRAN_GIOI_HAN: u32 = 10_000;
/// Longest reply body (bytes).
/// Thân trả lời dài nhất (byte).
pub const TRAN_TRA_LOI: u32 = 64 << 20;

pub const LENH_TIM: u8 = 1;
pub const LENH_TRANG_THAI: u8 = 2;
pub const LENH_SO_KHOP: u8 = 3;
pub const LENH_TIM_TRONG: u8 = 4;
/// Longest folder path for TIM_TRONG (UTF-8 bytes). Longer ones are rejected
/// (`QuaDai`) and the app side walks the folder itself.
/// Đường dẫn thư mục dài nhất của TIM_TRONG (byte UTF-8). Dài hơn thì bị từ
/// chối (`QuaDai`), bên ứng dụng tự duyệt thư mục.
pub const TRAN_THU_MUC: usize = 2048;

/// A validated request.
/// Yêu cầu đã kiểm hợp lệ.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum YeuCau {
    Tim { truy_van: String, gioi_han: u32 },
    /// Search in `thu_muc` and all subfolders.
    /// Tìm trong `thu_muc` và mọi thư mục con.
    TimTrong { truy_van: String, gioi_han: u32, thu_muc: String },
    TrangThai,
    SoKhop,
}

/// Reply code.
/// Mã trả lời.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ma {
    Duoc = 0,
    YeuCauSai = 1,
    ChuaSanSang = 2,
    Ban = 3,
    LoiTrong = 4,
}

impl Ma {
    fn tu_so(v: u8) -> Option<Ma> {
        Some(match v {
            0 => Ma::Duoc,
            1 => Ma::YeuCauSai,
            2 => Ma::ChuaSanSang,
            3 => Ma::Ban,
            4 => Ma::LoiTrong,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoiGiaoThuc {
    SaiDau,
    SaiPhienBan,
    LenhLa,
    QuaDai,
    ThieuDuLieu,
    TruyVanRong,
    KhongPhaiUtf8,
    ThuaDuLieu,
}

fn u32_tai(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]])
}

fn dau(dau: [u8; 4], so: u8, dai: u32) -> [u8; DAI_DAU] {
    let mut d = [0u8; DAI_DAU];
    d[0..4].copy_from_slice(&dau);
    d[4] = PHIEN_BAN;
    d[5] = so;
    d[8..12].copy_from_slice(&dai.to_le_bytes());
    d
}

/// Encode a request (app side). Empty or overly long queries are rejected
/// right here; the limit is clamped to 1..=`TRAN_GIOI_HAN`.
/// Mã hoá một yêu cầu (bên ứng dụng). Truy vấn rỗng hoặc quá dài bị từ chối
/// ngay tại đây, giới hạn bị kẹp vào 1..=`TRAN_GIOI_HAN`.
pub fn ma_hoa_yeu_cau(y: &YeuCau) -> Result<Vec<u8>, LoiGiaoThuc> {
    let (so, than) = match y {
        YeuCau::Tim { truy_van, gioi_han } => {
            let t = truy_van.as_bytes();
            if t.is_empty() || truy_van.trim().is_empty() {
                return Err(LoiGiaoThuc::TruyVanRong);
            }
            if t.len() > TRAN_TRUY_VAN {
                return Err(LoiGiaoThuc::QuaDai);
            }
            let mut v = Vec::with_capacity(4 + t.len());
            v.extend_from_slice(&(*gioi_han).clamp(1, TRAN_GIOI_HAN).to_le_bytes());
            v.extend_from_slice(t);
            (LENH_TIM, v)
        }
        YeuCau::TimTrong { truy_van, gioi_han, thu_muc } => {
            let t = truy_van.as_bytes();
            if t.is_empty() || truy_van.trim().is_empty() || thu_muc.trim().is_empty() {
                return Err(LoiGiaoThuc::TruyVanRong);
            }
            if t.len() > TRAN_TRUY_VAN || thu_muc.len() > TRAN_THU_MUC {
                return Err(LoiGiaoThuc::QuaDai);
            }
            let mut v = Vec::with_capacity(6 + t.len() + thu_muc.len());
            v.extend_from_slice(&(*gioi_han).clamp(1, TRAN_GIOI_HAN).to_le_bytes());
            v.extend_from_slice(&(t.len() as u16).to_le_bytes());
            v.extend_from_slice(t);
            v.extend_from_slice(thu_muc.as_bytes());
            (LENH_TIM_TRONG, v)
        }
        YeuCau::TrangThai => (LENH_TRANG_THAI, Vec::new()),
        YeuCau::SoKhop => (LENH_SO_KHOP, Vec::new()),
    };
    let mut ra = dau(DAU_YEU_CAU, so, than.len() as u32).to_vec();
    ra.extend_from_slice(&than);
    Ok(ra)
}

/// Read a request frame header (index side): returns (command, body length). The length is checked
/// before allocating the body buffer.
/// Đọc đầu khung yêu cầu (bên chỉ mục): trả (lệnh, độ dài thân). Độ dài bị kiểm
/// trước khi cấp phát vùng đệm cho thân.
pub fn doc_dau_yeu_cau(d: &[u8; DAI_DAU]) -> Result<(u8, u32), LoiGiaoThuc> {
    if d[0..4] != DAU_YEU_CAU {
        return Err(LoiGiaoThuc::SaiDau);
    }
    if d[4] != PHIEN_BAN {
        return Err(LoiGiaoThuc::SaiPhienBan);
    }
    if !matches!(d[5], LENH_TIM | LENH_TRANG_THAI | LENH_SO_KHOP | LENH_TIM_TRONG) {
        return Err(LoiGiaoThuc::LenhLa);
    }
    let dai = u32_tai(d, 8);
    if dai > TRAN_YEU_CAU {
        return Err(LoiGiaoThuc::QuaDai);
    }
    Ok((d[5], dai))
}

/// Read a request body (index side), checking every limit.
/// Đọc thân yêu cầu (bên chỉ mục), kiểm mọi giới hạn.
pub fn doc_than_yeu_cau(lenh: u8, than: &[u8]) -> Result<YeuCau, LoiGiaoThuc> {
    if than.len() > TRAN_YEU_CAU as usize {
        return Err(LoiGiaoThuc::QuaDai);
    }
    match lenh {
        LENH_TIM => {
            if than.len() < 5 {
                return Err(if than.len() < 4 { LoiGiaoThuc::ThieuDuLieu } else { LoiGiaoThuc::TruyVanRong });
            }
            let gioi_han = u32_tai(than, 0).clamp(1, TRAN_GIOI_HAN);
            let t = &than[4..];
            if t.len() > TRAN_TRUY_VAN {
                return Err(LoiGiaoThuc::QuaDai);
            }
            let s = std::str::from_utf8(t).map_err(|_| LoiGiaoThuc::KhongPhaiUtf8)?;
            if s.trim().is_empty() || s.contains('\0') {
                return Err(LoiGiaoThuc::TruyVanRong);
            }
            Ok(YeuCau::Tim { truy_van: s.to_string(), gioi_han })
        }
        LENH_TIM_TRONG => {
            if than.len() < 6 {
                return Err(LoiGiaoThuc::ThieuDuLieu);
            }
            let gioi_han = u32_tai(than, 0).clamp(1, TRAN_GIOI_HAN);
            let dai = u16::from_le_bytes([than[4], than[5]]) as usize;
            if dai > TRAN_TRUY_VAN {
                return Err(LoiGiaoThuc::QuaDai);
            }
            if than.len() < 6 + dai {
                return Err(LoiGiaoThuc::ThieuDuLieu);
            }
            let (t, tm) = than[6..].split_at(dai);
            if tm.len() > TRAN_THU_MUC {
                return Err(LoiGiaoThuc::QuaDai);
            }
            let s = std::str::from_utf8(t).map_err(|_| LoiGiaoThuc::KhongPhaiUtf8)?;
            let tm = std::str::from_utf8(tm).map_err(|_| LoiGiaoThuc::KhongPhaiUtf8)?;
            if s.trim().is_empty() || s.contains('\0') || tm.trim().is_empty() || tm.contains('\0') {
                return Err(LoiGiaoThuc::TruyVanRong);
            }
            Ok(YeuCau::TimTrong { truy_van: s.to_string(), gioi_han, thu_muc: tm.to_string() })
        }
        LENH_TRANG_THAI | LENH_SO_KHOP => {
            if !than.is_empty() {
                return Err(LoiGiaoThuc::ThuaDuLieu);
            }
            Ok(if lenh == LENH_TRANG_THAI { YeuCau::TrangThai } else { YeuCau::SoKhop })
        }
        _ => Err(LoiGiaoThuc::LenhLa),
    }
}

/// Reply frame (index side). An overly long body is turned into an error reply.
/// Khung trả lời (bên chỉ mục). Thân quá dài bị cắt thành trả lời lỗi.
pub fn ma_hoa_tra_loi(ma: Ma, than: &[u8]) -> Vec<u8> {
    if than.len() > TRAN_TRA_LOI as usize {
        return dau(DAU_TRA_LOI, Ma::LoiTrong as u8, 0).to_vec();
    }
    let mut ra = dau(DAU_TRA_LOI, ma as u8, than.len() as u32).to_vec();
    ra.extend_from_slice(than);
    ra
}

/// Read a reply frame header (app side): (code, body length).
/// Đọc đầu khung trả lời (bên ứng dụng): (mã, độ dài thân).
pub fn doc_dau_tra_loi(d: &[u8; DAI_DAU]) -> Result<(Ma, u32), LoiGiaoThuc> {
    if d[0..4] != DAU_TRA_LOI {
        return Err(LoiGiaoThuc::SaiDau);
    }
    if d[4] != PHIEN_BAN {
        return Err(LoiGiaoThuc::SaiPhienBan);
    }
    let ma = Ma::tu_so(d[5]).ok_or(LoiGiaoThuc::LenhLa)?;
    let dai = u32_tai(d, 8);
    if dai > TRAN_TRA_LOI {
        return Err(LoiGiaoThuc::QuaDai);
    }
    Ok((ma, dai))
}

/// TIM reply body. Entries with paths longer than 65535 bytes are dropped; stops adding when
/// the body is about to exceed `TRAN_TRA_LOI`.
/// Thân trả lời TIM. Mục có đường dẫn dài quá 65535 byte bị bỏ; dừng thêm khi
/// thân sắp vượt `TRAN_TRA_LOI`.
pub fn ma_hoa_ket_qua_tim<'a>(tong_so: u64, muc: impl IntoIterator<Item = (&'a str, bool)>) -> Vec<u8> {
    let mut v = Vec::with_capacity(4096);
    v.extend_from_slice(&tong_so.to_le_bytes());
    v.extend_from_slice(&0u32.to_le_bytes());
    let mut so = 0u32;
    for (duong, la_tm) in muc {
        let b = duong.as_bytes();
        if b.len() > u16::MAX as usize {
            continue;
        }
        if v.len() + 3 + b.len() > TRAN_TRA_LOI as usize || so >= TRAN_GIOI_HAN {
            break;
        }
        v.push(la_tm as u8);
        v.extend_from_slice(&(b.len() as u16).to_le_bytes());
        v.extend_from_slice(b);
        so += 1;
    }
    v[8..12].copy_from_slice(&so.to_le_bytes());
    v
}

/// Read a TIM reply body: (total matches, [(path, is folder)]).
/// Đọc thân trả lời TIM: (tổng số khớp, [(đường dẫn, là thư mục)]).
pub fn doc_ket_qua_tim(than: &[u8]) -> Result<(u64, Vec<(String, bool)>), LoiGiaoThuc> {
    if than.len() < 12 {
        return Err(LoiGiaoThuc::ThieuDuLieu);
    }
    let tong = u64::from_le_bytes(than[0..8].try_into().unwrap());
    let so = u32_tai(than, 8);
    if so > TRAN_GIOI_HAN {
        return Err(LoiGiaoThuc::QuaDai);
    }
    let mut ra = Vec::with_capacity(so as usize);
    let mut i = 12usize;
    for _ in 0..so {
        if i + 3 > than.len() {
            return Err(LoiGiaoThuc::ThieuDuLieu);
        }
        let co = than[i];
        let dai = u16::from_le_bytes([than[i + 1], than[i + 2]]) as usize;
        i += 3;
        if i + dai > than.len() {
            return Err(LoiGiaoThuc::ThieuDuLieu);
        }
        let s = std::str::from_utf8(&than[i..i + dai]).map_err(|_| LoiGiaoThuc::KhongPhaiUtf8)?;
        ra.push((s.to_string(), co & 1 != 0));
        i += dai;
    }
    if i != than.len() {
        return Err(LoiGiaoThuc::ThuaDuLieu);
    }
    Ok((tong, ra))
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    fn tach(k: &[u8]) -> ([u8; DAI_DAU], &[u8]) {
        (k[..DAI_DAU].try_into().unwrap(), &k[DAI_DAU..])
    }

    #[test]
    fn yeu_cau_di_ve() {
        for y in [
            YeuCau::Tim { truy_van: "báo cáo".into(), gioi_han: 50 },
            YeuCau::TrangThai,
            YeuCau::SoKhop,
            YeuCau::TimTrong { truy_van: "báo cáo".into(), gioi_han: 7, thu_muc: r"C:\Thư mục\con".into() },
        ] {
            let k = ma_hoa_yeu_cau(&y).unwrap();
            let (d, than) = tach(&k);
            let (lenh, dai) = doc_dau_yeu_cau(&d).unwrap();
            assert_eq!(dai as usize, than.len());
            assert_eq!(doc_than_yeu_cau(lenh, than).unwrap(), y);
        }
    }

    #[test]
    fn gioi_han_bi_kep() {
        let k = ma_hoa_yeu_cau(&YeuCau::Tim { truy_van: "a".into(), gioi_han: 0 }).unwrap();
        let (d, than) = tach(&k);
        let (l, _) = doc_dau_yeu_cau(&d).unwrap();
        assert_eq!(doc_than_yeu_cau(l, than).unwrap(), YeuCau::Tim { truy_van: "a".into(), gioi_han: 1 });
        // the index side also clamps when the sender does not
        // bên chỉ mục cũng kẹp khi bên gửi không kẹp
        let mut than = u32::MAX.to_le_bytes().to_vec();
        than.extend_from_slice(b"x");
        assert_eq!(doc_than_yeu_cau(LENH_TIM, &than).unwrap(), YeuCau::Tim { truy_van: "x".into(), gioi_han: TRAN_GIOI_HAN });
    }

    #[test]
    fn dau_yeu_cau_sai() {
        let mut d = dau(DAU_YEU_CAU, LENH_TIM, 10);
        assert!(doc_dau_yeu_cau(&d).is_ok());
        d[0] = b'X';
        assert_eq!(doc_dau_yeu_cau(&d), Err(LoiGiaoThuc::SaiDau));
        let mut d = dau(DAU_YEU_CAU, LENH_TIM, 10);
        d[4] = 2;
        assert_eq!(doc_dau_yeu_cau(&d), Err(LoiGiaoThuc::SaiPhienBan));
        // command not on the read-only list
        // lệnh không có trong danh sách chỉ đọc
        for l in [0u8, 5, 9, 255] {
            assert_eq!(doc_dau_yeu_cau(&dau(DAU_YEU_CAU, l, 0)), Err(LoiGiaoThuc::LenhLa));
        }
        // over-cap length is blocked before allocating
        // độ dài vượt trần bị chặn trước khi cấp phát
        assert_eq!(doc_dau_yeu_cau(&dau(DAU_YEU_CAU, LENH_TIM, TRAN_YEU_CAU + 1)), Err(LoiGiaoThuc::QuaDai));
        assert_eq!(doc_dau_yeu_cau(&dau(DAU_YEU_CAU, LENH_TIM, u32::MAX)), Err(LoiGiaoThuc::QuaDai));
        assert!(doc_dau_yeu_cau(&dau(DAU_YEU_CAU, LENH_TIM, TRAN_YEU_CAU)).is_ok());
    }

    #[test]
    fn than_yeu_cau_sai() {
        assert_eq!(doc_than_yeu_cau(LENH_TIM, &[1, 0, 0]), Err(LoiGiaoThuc::ThieuDuLieu));
        assert_eq!(doc_than_yeu_cau(LENH_TIM, &[1, 0, 0, 0]), Err(LoiGiaoThuc::TruyVanRong));
        assert_eq!(doc_than_yeu_cau(LENH_TIM, &[1, 0, 0, 0, b' ', b' ']), Err(LoiGiaoThuc::TruyVanRong));
        assert_eq!(doc_than_yeu_cau(LENH_TIM, &[1, 0, 0, 0, b'a', 0]), Err(LoiGiaoThuc::TruyVanRong));
        assert_eq!(doc_than_yeu_cau(LENH_TIM, &[1, 0, 0, 0, 0xFF, 0xFE]), Err(LoiGiaoThuc::KhongPhaiUtf8));
        let mut dai = vec![1u8, 0, 0, 0];
        dai.extend(std::iter::repeat_n(b'a', TRAN_TRUY_VAN + 1));
        assert_eq!(doc_than_yeu_cau(LENH_TIM, &dai), Err(LoiGiaoThuc::QuaDai));
        dai.pop();
        assert!(doc_than_yeu_cau(LENH_TIM, &dai).is_ok());
        let qua = vec![b'a'; TRAN_YEU_CAU as usize + 1];
        assert_eq!(doc_than_yeu_cau(LENH_TIM, &qua), Err(LoiGiaoThuc::QuaDai));
        assert_eq!(doc_than_yeu_cau(LENH_TRANG_THAI, &[0]), Err(LoiGiaoThuc::ThuaDuLieu));
        assert_eq!(doc_than_yeu_cau(LENH_SO_KHOP, &[0]), Err(LoiGiaoThuc::ThuaDuLieu));
        assert_eq!(doc_than_yeu_cau(7, &[]), Err(LoiGiaoThuc::LenhLa));
        // the sender blocks it too
        // bên gửi cũng chặn
        assert_eq!(ma_hoa_yeu_cau(&YeuCau::Tim { truy_van: "  ".into(), gioi_han: 1 }), Err(LoiGiaoThuc::TruyVanRong));
        assert_eq!(ma_hoa_yeu_cau(&YeuCau::Tim { truy_van: "a".repeat(TRAN_TRUY_VAN + 1), gioi_han: 1 }), Err(LoiGiaoThuc::QuaDai));
    }

    #[test]
    fn tim_trong_than_sai() {
        let tt = |truy_van: &str, thu_muc: &str| YeuCau::TimTrong { truy_van: truy_van.into(), gioi_han: 5, thu_muc: thu_muc.into() };
        // The sender blocks overly long folders (the app side falls back to walking itself) and empty strings.
        // Bên gửi chặn thư mục quá dài (bên ứng dụng chuyển sang tự duyệt) và chuỗi rỗng.
        assert_eq!(ma_hoa_yeu_cau(&tt("a", &"x".repeat(TRAN_THU_MUC + 1))), Err(LoiGiaoThuc::QuaDai));
        assert_eq!(ma_hoa_yeu_cau(&tt("a", " ")), Err(LoiGiaoThuc::TruyVanRong));
        assert_eq!(ma_hoa_yeu_cau(&tt(" ", "C:")), Err(LoiGiaoThuc::TruyVanRong));
        // Folder cap + query cap still fit within the request body cap.
        // Trần thư mục + trần truy vấn vẫn nằm trong trần thân yêu cầu.
        let k = ma_hoa_yeu_cau(&tt(&"q".repeat(TRAN_TRUY_VAN), &"x".repeat(TRAN_THU_MUC))).unwrap();
        let (d, than) = tach(&k);
        let (l, _) = doc_dau_yeu_cau(&d).unwrap();
        assert!(doc_than_yeu_cau(l, than).is_ok());
        // The index side blocks malformed bodies.
        // Bên chỉ mục chặn thân sai.
        let than_cua = |gh: u32, dai: u16, q: &[u8], tm: &[u8]| {
            let mut v = gh.to_le_bytes().to_vec();
            v.extend_from_slice(&dai.to_le_bytes());
            v.extend_from_slice(q);
            v.extend_from_slice(tm);
            v
        };
        assert_eq!(doc_than_yeu_cau(LENH_TIM_TRONG, &[1, 0, 0, 0, 1]), Err(LoiGiaoThuc::ThieuDuLieu));
        assert_eq!(doc_than_yeu_cau(LENH_TIM_TRONG, &than_cua(1, 9, b"ab", b"")), Err(LoiGiaoThuc::ThieuDuLieu));
        assert_eq!(doc_than_yeu_cau(LENH_TIM_TRONG, &than_cua(1, 2, b"ab", b"")), Err(LoiGiaoThuc::TruyVanRong));
        assert_eq!(doc_than_yeu_cau(LENH_TIM_TRONG, &than_cua(1, 2, b"ab", b"C:\0")), Err(LoiGiaoThuc::TruyVanRong));
        assert_eq!(doc_than_yeu_cau(LENH_TIM_TRONG, &than_cua(1, 2, b"ab", &[0xFF])), Err(LoiGiaoThuc::KhongPhaiUtf8));
        assert_eq!(doc_than_yeu_cau(LENH_TIM_TRONG, &than_cua(1, 2000, &[b'a'; 2000], b"C:")), Err(LoiGiaoThuc::QuaDai));
        assert_eq!(doc_than_yeu_cau(LENH_TIM_TRONG, &than_cua(1, 1, b"a", &[b'x'; TRAN_THU_MUC + 1])), Err(LoiGiaoThuc::QuaDai));
        assert_eq!(
            doc_than_yeu_cau(LENH_TIM_TRONG, &than_cua(0, 1, b"a", b"C:")).unwrap(),
            YeuCau::TimTrong { truy_van: "a".into(), gioi_han: 1, thu_muc: "C:".into() }
        );
    }

    #[test]
    fn ket_qua_tim_di_ve() {
        let muc = [("C:\\Thư mục", true), ("C:\\a\\b.txt", false)];
        let than = ma_hoa_ket_qua_tim(42, muc.iter().copied());
        let (tong, ds) = doc_ket_qua_tim(&than).unwrap();
        assert_eq!(tong, 42);
        assert_eq!(ds, vec![("C:\\Thư mục".to_string(), true), ("C:\\a\\b.txt".to_string(), false)]);
        let k = ma_hoa_tra_loi(Ma::Duoc, &than);
        let (d, t) = tach(&k);
        assert_eq!(doc_dau_tra_loi(&d).unwrap(), (Ma::Duoc, than.len() as u32));
        assert_eq!(t, &than[..]);
    }

    #[test]
    fn ket_qua_tim_noi_doi_do_dai() {
        let than = ma_hoa_ket_qua_tim(1, [("abc", false)]);
        // truncated
        // cắt cụt
        for n in 0..than.len() {
            assert!(doc_ket_qua_tim(&than[..n]).is_err(), "cắt ở {n}");
        }
        // lying path length
        // độ dài đường dẫn nói dối
        let mut x = than.clone();
        x[13] = 200;
        assert_eq!(doc_ket_qua_tim(&x), Err(LoiGiaoThuc::ThieuDuLieu));
        // lying entry count
        // số mục nói dối
        let mut y = than.clone();
        y[8..12].copy_from_slice(&(TRAN_GIOI_HAN + 1).to_le_bytes());
        assert_eq!(doc_ket_qua_tim(&y), Err(LoiGiaoThuc::QuaDai));
        // extra bytes
        // thừa byte
        let mut z = than.clone();
        z.push(0);
        assert_eq!(doc_ket_qua_tim(&z), Err(LoiGiaoThuc::ThuaDuLieu));
        // an overly long path is dropped rather than corrupting the frame
        // đường dẫn quá dài bị bỏ chứ không làm hỏng khung
        let dai = "x".repeat(70_000);
        let t = ma_hoa_ket_qua_tim(2, [(dai.as_str(), false), ("ok", true)]);
        assert_eq!(doc_ket_qua_tim(&t).unwrap().1, vec![("ok".to_string(), true)]);
    }

    #[test]
    fn dau_tra_loi_sai() {
        assert_eq!(doc_dau_tra_loi(&dau(DAU_YEU_CAU, 0, 0)), Err(LoiGiaoThuc::SaiDau));
        assert_eq!(doc_dau_tra_loi(&dau(DAU_TRA_LOI, 9, 0)), Err(LoiGiaoThuc::LenhLa));
        assert_eq!(doc_dau_tra_loi(&dau(DAU_TRA_LOI, 0, TRAN_TRA_LOI + 1)), Err(LoiGiaoThuc::QuaDai));
        let k = ma_hoa_tra_loi(Ma::Ban, b"");
        assert_eq!(doc_dau_tra_loi(&k[..DAI_DAU].try_into().unwrap()).unwrap(), (Ma::Ban, 0));
    }
}
