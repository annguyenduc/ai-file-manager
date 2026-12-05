//! Kế hoạch: danh sách bước sẽ làm trên đĩa, để giao diện hiện xem trước rồi người dùng duyệt.
//!
//! Lập kế hoạch không ghi gì lên đĩa. Mỗi bước có lý do, cờ "không chắc" và (nếu có) xung đột.
//! Kế hoạch còn xung đột thì `ap_dung` từ chối làm.

use std::fmt;
use std::path::PathBuf;

/// Việc đã sinh ra kế hoạch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoaiViec {
    ChuanHoaTen,
    DongBoTen,
    DonRac,
    GomVaoThuMuc,
    /// Lệnh của thanh công cụ (mới, đổi tên, xoá, dán, chuyển/chép sang ngăn kia).
    ThaoTacTep,
    /// Agent lớn (Claude Code, Antigravity) đề xuất; ứng dụng đã kiểm từng bước.
    AgentLon,
}

impl LoaiViec {
    pub fn ten(&self) -> &'static str {
        match self {
            LoaiViec::ChuanHoaTen => loi::ngon_ngu::tr("Normalize names", "Chuẩn hoá tên"),
            LoaiViec::DongBoTen => loi::ngon_ngu::tr("Sync names", "Đồng bộ tên"),
            LoaiViec::DonRac => loi::ngon_ngu::tr("Clean up", "Dọn rác"),
            LoaiViec::GomVaoThuMuc => loi::ngon_ngu::tr("Gather into folder", "Gom vào thư mục"),
            LoaiViec::ThaoTacTep => loi::ngon_ngu::tr("File operation", "Thao tác tệp"),
            LoaiViec::AgentLon => loi::ngon_ngu::tr("Agent", "Agent lớn"),
        }
    }
}

/// Một thao tác trên đĩa.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HanhDong {
    /// Đổi tên trong cùng thư mục.
    DoiTen { tu: PathBuf, den: PathBuf },
    /// Chuyển tệp sang thư mục khác (đường dẫn đích là đường dẫn đầy đủ của tệp sau khi chuyển).
    Chuyen { tu: PathBuf, den: PathBuf },
    /// Tạo một thư mục mới (rỗng).
    TaoThuMuc { duong: PathBuf },
    /// Đưa vào Thùng rác của Windows (không xoá hẳn).
    VaoThungRac { duong: PathBuf },
    /// Chép tệp hoặc cả thư mục (không ghi đè). Hoàn tác: đưa bản chép vào Thùng rác.
    Chep { tu: PathBuf, den: PathBuf },
    /// Tạo một tệp rỗng. Hoàn tác: xoá nếu tệp vẫn rỗng.
    TaoTep { duong: PathBuf },
    /// Xoá vĩnh viễn (không qua Thùng rác). KHÔNG hoàn tác được.
    XoaVinhVien { duong: PathBuf },
    /// Xoá một thư mục đã rỗng (thư mục nguồn sau khi chuyển gộp hết vào thư mục cùng tên ở
    /// đích). Hoàn tác: tạo lại thư mục.
    XoaThuMucRong { duong: PathBuf },
    /// Tạo tệp mới với nội dung có sẵn (mẫu "Mới ▸" của Windows, tệp kéo từ Outlook).
    /// Hoàn tác: xoá nếu nội dung chưa đổi.
    TaoTepMau { duong: PathBuf, noi_dung: Vec<u8> },
    /// Tạo lối tắt (.lnk) `duong` trỏ tới `dich`. Hoàn tác: đưa lối tắt vào Thùng rác.
    TaoLoiTat { duong: PathBuf, dich: PathBuf },
    /// Nén các mục thành tệp ZIP mới `den`. Hoàn tác: đưa tệp ZIP vào Thùng rác.
    NenZip { cac_muc: Vec<PathBuf>, den: PathBuf },
    /// Giải nén tệp ZIP `tu` vào thư mục mới `den`. Hoàn tác: đưa thư mục đó vào Thùng rác.
    GiaiNen { tu: PathBuf, den: PathBuf },
}

impl HanhDong {
    /// Đường dẫn mà bước này lấy đi (nguồn), nếu có.
    pub fn nguon(&self) -> Option<&PathBuf> {
        match self {
            HanhDong::DoiTen { tu, .. } | HanhDong::Chuyen { tu, .. } => Some(tu),
            HanhDong::VaoThungRac { duong } | HanhDong::XoaVinhVien { duong } | HanhDong::XoaThuMucRong { duong } => Some(duong),
            HanhDong::TaoThuMuc { .. }
            | HanhDong::TaoTep { .. }
            | HanhDong::Chep { .. }
            | HanhDong::TaoTepMau { .. }
            | HanhDong::TaoLoiTat { .. }
            | HanhDong::NenZip { .. }
            | HanhDong::GiaiNen { .. } => None,
        }
    }

    /// Đường dẫn mà bước này tạo ra (đích), nếu có.
    pub fn dich(&self) -> Option<&PathBuf> {
        match self {
            HanhDong::DoiTen { den, .. } | HanhDong::Chuyen { den, .. } | HanhDong::Chep { den, .. } => Some(den),
            HanhDong::TaoThuMuc { duong } | HanhDong::TaoTep { duong } | HanhDong::TaoTepMau { duong, .. } => Some(duong),
            HanhDong::TaoLoiTat { duong, .. } => Some(duong),
            HanhDong::NenZip { den, .. } | HanhDong::GiaiNen { den, .. } => Some(den),
            HanhDong::VaoThungRac { .. } | HanhDong::XoaVinhVien { .. } | HanhDong::XoaThuMucRong { .. } => None,
        }
    }
}

impl fmt::Display for HanhDong {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let ten = |p: &PathBuf| p.file_name().map(|t| t.to_string_lossy().into_owned()).unwrap_or_else(|| p.display().to_string());
        match self {
            HanhDong::DoiTen { tu, den } => f.write_str(&loi::trf!("Rename \"{}\" to \"{}\"", "Đổi tên \"{}\" thành \"{}\"", ten(tu), ten(den))),
            HanhDong::Chuyen { tu, den } => {
                let thu_muc = den.parent().map(|p| p.display().to_string()).unwrap_or_default();
                f.write_str(&loi::trf!("Move \"{}\" to \"{}\"", "Chuyển \"{}\" vào \"{}\"", ten(tu), thu_muc))
            }
            HanhDong::TaoThuMuc { duong } => f.write_str(&loi::trf!("Create folder \"{}\"", "Tạo thư mục \"{}\"", duong.display())),
            HanhDong::VaoThungRac { duong } => f.write_str(&loi::trf!("Move \"{}\" to the Recycle Bin", "Đưa \"{}\" vào Thùng rác", ten(duong))),
            HanhDong::Chep { tu, den } => f.write_str(&loi::trf!("Copy \"{}\" as \"{}\"", "Chép \"{}\" thành \"{}\"", ten(tu), den.display())),
            HanhDong::TaoTep { duong } => f.write_str(&loi::trf!("Create empty file \"{}\"", "Tạo tệp rỗng \"{}\"", duong.display())),
            HanhDong::XoaVinhVien { duong } => f.write_str(&loi::trf!("Permanently delete \"{}\"", "Xoá vĩnh viễn \"{}\"", ten(duong))),
            HanhDong::XoaThuMucRong { duong } => f.write_str(&loi::trf!("Delete empty folder \"{}\"", "Xoá thư mục rỗng \"{}\"", ten(duong))),
            HanhDong::TaoTepMau { duong, .. } => f.write_str(&loi::trf!("Create file \"{}\"", "Tạo tệp \"{}\"", duong.display())),
            HanhDong::TaoLoiTat { duong, dich } => f.write_str(&loi::trf!("Create shortcut \"{}\" to \"{}\"", "Tạo lối tắt \"{}\" tới \"{}\"", ten(duong), dich.display())),
            HanhDong::NenZip { cac_muc, den } => f.write_str(&if cac_muc.len() == 1 {
                loi::trf!("Compress {} item to \"{}\"", "Nén {} mục thành \"{}\"", cac_muc.len(), ten(den))
            } else {
                loi::trf!("Compress {} items to \"{}\"", "Nén {} mục thành \"{}\"", cac_muc.len(), ten(den))
            }),
            HanhDong::GiaiNen { tu, den } => f.write_str(&loi::trf!("Extract \"{}\" to \"{}\"", "Giải nén \"{}\" vào \"{}\"", ten(tu), den.display())),
        }
    }
}

/// Lý do một bước không làm được an toàn. Có xung đột thì không áp dụng kế hoạch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum XungDot {
    /// Đích đã có tệp khác, hoặc một bước trước đã lấy đích đó.
    TrungTenDich { dich: PathBuf },
    /// Nguồn không còn trên đĩa (hoặc bước trước đã lấy đi).
    NguonKhongTonTai,
    /// Thư mục chứa đích không có.
    ThieuThuMucCha,
    /// Tên có ký tự Windows cấm: < > : " / \ | ? * hoặc ký tự điều khiển.
    KyTuCam(char),
    /// Tên dành riêng của Windows (CON, PRN, AUX, NUL, COM1..9, LPT1..9).
    TenDanhRieng(String),
    /// Tên kết thúc bằng dấu cách hoặc dấu chấm, hoặc tên rỗng.
    TenKhongHopLe(String),
    /// Đường dẫn đích dài quá giới hạn 259 ký tự của Windows (hoặc một phần tên quá 255).
    DuongDanQuaDai { do_dai: usize },
    /// Ổ đĩa này không có Thùng rác (ổ mạng, USB...): đưa vào Thùng rác sẽ thành xoá hẳn.
    KhongCoThungRac,
    /// Chép hoặc chuyển một thư mục vào chính nó (hoặc thư mục con của nó).
    VaoChinhNo,
}

impl fmt::Display for XungDot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            XungDot::TrungTenDich { dich } => f.write_str(&loi::trf!("\"{}\" already exists; not overwritten", "Đã có \"{}\"; không ghi đè", dich.display())),
            XungDot::NguonKhongTonTai => f.write_str(loi::ngon_ngu::tr("The source file is no longer in its original location", "Tệp nguồn không còn ở chỗ cũ")),
            XungDot::ThieuThuMucCha => f.write_str(loi::ngon_ngu::tr("The destination folder doesn't exist", "Thư mục đích chưa có")),
            XungDot::KyTuCam(c) => f.write_str(&loi::trf!("The name has a character Windows doesn't allow: {:?}", "Tên có ký tự Windows không cho phép: {:?}", c)),
            XungDot::TenDanhRieng(t) => f.write_str(&loi::trf!("\"{}\" is a name reserved by Windows", "\"{}\" là tên dành riêng của Windows", t)),
            XungDot::TenKhongHopLe(t) => f.write_str(&loi::trf!("The name \"{}\" isn't valid on Windows", "Tên \"{}\" không hợp lệ trên Windows", t)),
            XungDot::DuongDanQuaDai { do_dai } => f.write_str(&loi::trf!("The path is {} characters long, over the Windows limit", "Đường dẫn dài {} ký tự, quá giới hạn của Windows", do_dai)),
            XungDot::KhongCoThungRac => f.write_str(loi::ngon_ngu::tr("This drive has no Recycle Bin; deleting would be permanent", "Ổ đĩa này không có Thùng rác; xoá sẽ là xoá hẳn")),
            XungDot::VaoChinhNo => f.write_str(loi::ngon_ngu::tr("A folder can't be copied or moved into itself", "Không thể chép hay chuyển một thư mục vào chính nó")),
        }
    }
}

/// Một bước của kế hoạch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Buoc {
    pub hanh_dong: HanhDong,
    /// Vì sao có bước này (tiếng Việt, để hiện cho người dùng).
    pub ly_do: String,
    /// Quy tắc không chắc: giao diện nên tô sáng để người dùng xem kỹ.
    pub khong_chac: bool,
    /// Xung đột phát hiện lúc kiểm tra; `None` là làm được.
    pub xung_dot: Option<XungDot>,
}

impl Buoc {
    pub fn moi(hanh_dong: HanhDong, ly_do: impl Into<String>, khong_chac: bool) -> Buoc {
        Buoc { hanh_dong, ly_do: ly_do.into(), khong_chac, xung_dot: None }
    }
}

/// Kế hoạch đầy đủ để xem trước.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeHoach {
    pub viec: LoaiViec,
    pub buoc: Vec<Buoc>,
    /// Ghi chú chung: cách hiểu câu lệnh, tệp bị bỏ qua và vì sao...
    pub ghi_chu: Vec<String>,
}

impl KeHoach {
    pub fn moi(viec: LoaiViec) -> KeHoach {
        KeHoach { viec, buoc: Vec::new(), ghi_chu: Vec::new() }
    }

    /// Còn bước nào có xung đột không.
    pub fn co_xung_dot(&self) -> bool {
        self.buoc.iter().any(|b| b.xung_dot.is_some())
    }

    /// Số bước bị cờ không chắc.
    pub fn so_khong_chac(&self) -> usize {
        self.buoc.iter().filter(|b| b.khong_chac).count()
    }

    pub fn trong(&self) -> bool {
        self.buoc.is_empty()
    }

    /// Bỏ các bước theo chỉ số (người dùng bỏ chọn ở màn xem trước) rồi kiểm tra lại.
    pub fn bo_buoc(&mut self, chi_so: &[usize]) {
        let mut i = 0;
        self.buoc.retain(|_| {
            let giu = !chi_so.contains(&i);
            i += 1;
            giu
        });
        crate::kiem_tra::kiem_tra(self);
    }
}

impl fmt::Display for KeHoach {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "Kế hoạch: {} ({} bước, {} bước không chắc)", self.viec.ten(), self.buoc.len(), self.so_khong_chac())?;
        for g in &self.ghi_chu {
            writeln!(f, "  * {}", g)?;
        }
        for (i, b) in self.buoc.iter().enumerate() {
            let co = if b.khong_chac { " [KHÔNG CHẮC]" } else { "" };
            writeln!(f, "  {:>3}. {}{}", i + 1, b.hanh_dong, co)?;
            writeln!(f, "       Lý do: {}", b.ly_do)?;
            if let Some(x) = &b.xung_dot {
                writeln!(f, "       XUNG ĐỘT: {}", x)?;
            }
        }
        Ok(())
    }
}
