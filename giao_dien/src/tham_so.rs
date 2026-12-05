//! Đọc tham số dòng lệnh.

use std::path::PathBuf;

/// Bộ vẽ của Slint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoVe {
    /// FemtoVG trên OpenGL, để Slint tự lùi về bộ vẽ khác nếu máy thiếu OpenGL.
    Femtovg,
    /// FemtoVG, bắt buộc OpenGL (khởi động nhanh hơn, không có đường lùi).
    FemtovgGl,
    /// Bộ vẽ phần mềm (CPU).
    Software,
}

#[derive(Debug, Default)]
pub struct ThamSo {
    /// Thư mục mở lúc đầu; không có thì là thư mục nhà.
    pub thu_muc: Option<PathBuf>,
    /// Thư mục của ngăn phải (kèm bật chia đôi).
    pub thu_muc_phai: Option<PathBuf>,
    pub chia_doi: bool,
    pub hien_agent: bool,
    /// Tự chụp nội dung cửa sổ ra tệp PNG rồi thoát.
    pub tu_chup: Option<PathBuf>,
    /// Chỉ chụp một vùng (x, y, rộng, cao lô-gíc; x âm tính từ mép phải), phóng to gấp đôi.
    pub vung_chup: Option<crate::chup::VungChup>,
    /// In thời gian tới khung hình đầu tiên rồi thoát.
    pub do_khoi_dong: bool,
    /// In bộ nhớ đang dùng khi đứng yên rồi thoát.
    pub do_bo_nho: bool,
    /// Cuộn danh sách liên tục, in thời gian vẽ từng khung hình rồi thoát.
    pub do_cuon: bool,
    pub bo_ve: Option<BoVe>,
    /// Kích thước cửa sổ (điểm lô-gíc).
    pub kich_thuoc: Option<(f32, f32)>,
    /// Các bước tự thử, cách nhau bằng dấu chấm phẩy.
    pub kich_ban: Vec<String>,
    /// Hiện cửa sổ không kích hoạt, ngoài màn hình.
    pub ngam: bool,
    /// Thư mục dữ liệu của ứng dụng (kho hình xem trước, chỉ mục tìm, cài
    /// đặt, nhật ký quy tắc). Mặc định `%LOCALAPPDATA%\QuanLyTep`.
    pub du_lieu: Option<PathBuf>,
    /// Tệp kho hình xem trước (mặc định `<dữ liệu>\xem_truoc.sqlite`).
    pub kho: Option<PathBuf>,
    /// Gốc lập chỉ mục cho tìm cả máy (thay cho ổ đĩa trong cài đặt; để thử).
    pub goc_tim: Vec<PathBuf>,
    /// Tên mutex / pipe riêng cho thử nghiệm "một cửa sổ" (không đụng bản thật).
    pub ten_phien: Option<String>,
    /// Mở cửa sổ riêng, không gửi sang bản đang chạy (Ctrl+N dùng cờ này).
    pub cua_so_moi: bool,
    /// Mở lại các tab của một cửa sổ lần trước (tệp trong `<dữ liệu>\phien`), đi kèm `--cua-so-moi`.
    pub mo_phien: Option<PathBuf>,
    /// Chỉ gửi đường dẫn sang bản đang chạy rồi thoát; không có bản nào thì
    /// thoát với mã 4, không mở cửa sổ (để thử không bao giờ hiện cửa sổ).
    pub chi_gui: bool,
    /// Agent lớn cho lần chạy này (thay cài đặt, không ghi lại): claude | antigravity | tat.
    /// Chế độ tự chạy mà không có cờ này thì agent lớn tắt (không tốn lượt dùng khi thử).
    pub agent: Option<String>,
    /// Chương trình chạy thay cho `claude` / `agy` (agent giả để thử).
    pub agent_chuong_trinh: Option<PathBuf>,
    /// Mức cho lần chạy này: nhanh | ky.
    pub agent_muc: Option<String>,
    /// Windows gọi (bấm đúp thư mục / ổ đĩa, Win+E khi đã bật "Mở thư mục bằng
    /// Quản lý tệp"). Ứng dụng không dựng được cửa sổ thì mở bằng File Explorer.
    pub tu_windows: bool,
    /// Bật (`true`) / tắt tuỳ chọn "Mở thư mục bằng Quản lý tệp" rồi thoát, không mở cửa sổ.
    pub dat_mo_thu_muc: Option<bool>,
}

impl ThamSo {
    /// Chế độ tự chạy rồi tự thoát (chụp, đo, kịch bản): cửa sổ không được
    /// kích hoạt và không mở tệp nào.
    pub fn tu_dong(&self) -> bool {
        self.ngam || self.tu_chup.is_some() || self.do_khoi_dong || self.do_bo_nho || self.do_cuon || !self.kich_ban.is_empty()
    }

    /// Thư mục dữ liệu thật dùng cho lần chạy này. Chế độ tự chạy mà không
    /// có `--du-lieu` thì không dùng thư mục nào (không ghi vào
    /// `%LOCALAPPDATA%` khi thử): không kho hình, không chỉ mục, không nhật ký.
    pub fn thu_muc_du_lieu(&self) -> Option<PathBuf> {
        match &self.du_lieu {
            Some(d) => Some(std::path::absolute(d).unwrap_or_else(|_| d.clone())),
            None if self.tu_dong() => None,
            None => std::env::var_os("LOCALAPPDATA").map(|g| PathBuf::from(g).join("QuanLyTep")),
        }
    }
}

const HUONG_DAN: &str = "\
Trình quản lý tệp (bản chạy thử)
  <đường dẫn>                  thư mục (hoặc tệp: mở thư mục chứa nó) cần mở; đã có bản đang
                               chạy thì bản đó mở thành tab mới (Cài đặt › Cửa sổ)
  --thu-muc <đường dẫn>        thư mục mở lúc đầu
  --thu-muc-phai <đường dẫn>   thư mục của ngăn phải (tự bật chia đôi)
  --chia-doi                   bật chia đôi
  --hien-agent                 mở khung bên phải ở mục Agent
  --bo-ve <software|femtovg|femtovg-gl>   mặc định software; femtovg cần bản dựng --features femtovg
  --kich-thuoc <RỘNGxCAO>      kích thước cửa sổ
  --tu-chup <tệp.png>          tự chụp cửa sổ rồi thoát (cửa sổ không kích hoạt)
  --vung-chup <x,y,rộng,cao>   chỉ chụp một vùng (x âm tính từ mép phải), phóng to gấp đôi
  --do-khoi-dong               in thời gian tới khung hình đầu rồi thoát
  --do-bo-nho                  in bộ nhớ đang dùng khi đứng yên rồi thoát
  --do-cuon                    cuộn danh sách liên tục, in thời gian vẽ khung hình rồi thoát
  --kich-ban <bước;bước;...>   tự chạy các bước thử rồi thoát
  --ngam                       hiện cửa sổ không kích hoạt, ngoài màn hình
  --du-lieu <thư mục>          thư mục dữ liệu của ứng dụng (mặc định %LOCALAPPDATA%\\QuanLyTep;
                               chế độ tự chạy mà không có cờ này thì không ghi dữ liệu nào)
  --kho <tệp.sqlite>           tệp kho hình xem trước (mặc định <dữ liệu>\\xem_truoc.sqlite)
  --goc-tim <thư mục|ổ>        gốc chỉ mục cho tìm cả máy, lặp lại được (thay cài đặt ổ đĩa)
  --cua-so-moi                 mở cửa sổ riêng, không gửi sang bản đang chạy (như Ctrl+N)
  --mo-phien <tệp>             mở lại các tab của một cửa sổ lần trước (đi kèm --cua-so-moi)
  --ten-phien <tên>            tên mutex / pipe riêng để thử «một cửa sổ» (bản tự chạy có cờ
                               này thì nghe yêu cầu; bản gửi với tên thử không đưa cửa sổ lên)
  --chi-gui                    chỉ gửi đường dẫn sang bản đang chạy rồi thoát (mã 4 nếu không có)
  --agent <claude|antigravity|tat>   agent lớn cho lần chạy này (không ghi vào cài đặt); chế độ
                               tự chạy mà không có cờ này thì agent lớn tắt
  --agent-muc <nhanh|ky>       mức của agent lớn cho lần chạy này
  --agent-chuong-trinh <tệp>   chương trình chạy thay claude / agy (agent giả để thử)
  --dat-mo-thu-muc <bat|tat>   bật / tắt «Mở thư mục bằng Quản lý tệp» (chỉ bản đã cài) rồi thoát
  --tu-windows                 do Windows gọi khi mở thư mục; hỏng thì lùi về File Explorer";

/// Chuẩn hoá đường dẫn Windows truyền vào (lệnh `"exe" "%1"` của Directory,
/// Drive, Win+E). Trả `None` khi cần mở Trang chủ.
/// - `"%1"` của một ổ đĩa là `"C:\"`: cách tách tham số chuẩn coi `\"` là dấu
///   ngoặc kép thật nên nhận được `C:"`; trả lại `C:\`.
/// - `C:` (không có `\`) là thư mục hiện tại của ổ C, không phải gốc ổ: thêm `\`.
/// - Trang chủ / Truy cập nhanh / Máy này (`::{CLSID}`, `shell:::{CLSID}`,
///   `shell:MyComputerFolder`): vị trí ảo tương ứng (`loi::vi_tri_ao`).
/// - `::{CLSID}`, `shell:…` khác (thư mục ảo lạ, Win+E) hay rỗng: `None`, mở nơi
///   theo cài đặt "Mở ứng dụng tại".
pub fn chuan_hoa_duong(goc: &str) -> Option<PathBuf> {
    let s = goc.trim();
    let s = match s.strip_suffix('"') {
        Some(t) => format!("{}\\", t.trim_end_matches('\\')),
        None => s.to_string(),
    };
    let s = s.trim_matches('"');
    if s.starts_with("::") || s.to_lowercase().starts_with("shell:") {
        return loi::vi_tri_ao::nhan_dien(s).map(|vt| vt.duong());
    }
    if s.is_empty() {
        return None;
    }
    let b = s.as_bytes();
    if b.len() == 2 && b[0].is_ascii_alphabetic() && b[1] == b':' {
        return Some(PathBuf::from(format!("{s}\\")));
    }
    Some(PathBuf::from(s))
}

fn doc_kich_thuoc(van_ban: &str) -> Option<(f32, f32)> {
    let (rong, cao) = van_ban.split_once(['x', 'X'])?;
    let (rong, cao) = (rong.trim().parse::<f32>().ok()?, cao.trim().parse::<f32>().ok()?);
    (rong >= 200.0 && cao >= 200.0).then_some((rong, cao))
}

/// Đọc tham số; lỗi thì trả câu báo để in ra rồi thoát.
pub fn doc(tham_so: impl Iterator<Item = String>) -> Result<ThamSo, String> {
    let mut ket_qua = ThamSo::default();
    let mut tham_so = tham_so;
    while let Some(co) = tham_so.next() {
        let mut gia_tri = |ten: &str| tham_so.next().ok_or_else(|| format!("Thiếu giá trị sau {ten}"));
        match co.as_str() {
            "--thu-muc" => ket_qua.thu_muc = chuan_hoa_duong(&gia_tri("--thu-muc")?),
            "--thu-muc-phai" => {
                ket_qua.thu_muc_phai = Some(PathBuf::from(gia_tri("--thu-muc-phai")?));
                ket_qua.chia_doi = true;
            }
            "--chia-doi" => ket_qua.chia_doi = true,
            "--hien-agent" => ket_qua.hien_agent = true,
            "--tu-chup" => ket_qua.tu_chup = Some(PathBuf::from(gia_tri("--tu-chup")?)),
            "--vung-chup" => {
                let van_ban = gia_tri("--vung-chup")?;
                let so: Vec<f32> = van_ban.split(',').filter_map(|s| s.trim().parse().ok()).collect();
                if so.len() != 4 || so[2] <= 0.0 || so[3] <= 0.0 {
                    return Err(format!("Vùng chụp không hợp lệ: {van_ban}"));
                }
                ket_qua.vung_chup = Some([so[0], so[1], so[2], so[3]]);
            }
            "--do-khoi-dong" => ket_qua.do_khoi_dong = true,
            "--do-bo-nho" => ket_qua.do_bo_nho = true,
            "--do-cuon" => ket_qua.do_cuon = true,
            "--ngam" => ket_qua.ngam = true,
            "--du-lieu" => ket_qua.du_lieu = Some(PathBuf::from(gia_tri("--du-lieu")?)),
            "--kho" => ket_qua.kho = Some(PathBuf::from(gia_tri("--kho")?)),
            "--goc-tim" => ket_qua.goc_tim.push(PathBuf::from(gia_tri("--goc-tim")?)),
            "--ten-phien" => ket_qua.ten_phien = Some(gia_tri("--ten-phien")?),
            "--cua-so-moi" => ket_qua.cua_so_moi = true,
            "--mo-phien" => ket_qua.mo_phien = Some(PathBuf::from(gia_tri("--mo-phien")?)),
            "--chi-gui" => ket_qua.chi_gui = true,
            "--agent" => {
                let v = gia_tri("--agent")?;
                if !matches!(v.as_str(), "claude" | "antigravity" | "agy" | "tat") {
                    return Err(format!("--agent nhận claude, antigravity hoặc tat, không nhận «{v}»"));
                }
                ket_qua.agent = Some(v);
            }
            "--agent-muc" => ket_qua.agent_muc = Some(gia_tri("--agent-muc")?),
            "--tu-windows" => ket_qua.tu_windows = true,
            "--dat-mo-thu-muc" => {
                ket_qua.dat_mo_thu_muc = Some(match gia_tri("--dat-mo-thu-muc")?.as_str() {
                    "bat" => true,
                    "tat" => false,
                    khac => return Err(format!("--dat-mo-thu-muc nhận bat hoặc tat, không nhận «{khac}»")),
                })
            }
            "--agent-chuong-trinh" => ket_qua.agent_chuong_trinh = Some(PathBuf::from(gia_tri("--agent-chuong-trinh")?)),
            "--bo-ve" => {
                ket_qua.bo_ve = Some(match gia_tri("--bo-ve")?.as_str() {
                    "femtovg" => BoVe::Femtovg,
                    "femtovg-gl" => BoVe::FemtovgGl,
                    "software" => BoVe::Software,
                    khac => return Err(format!("Không biết bộ vẽ «{khac}»")),
                })
            }
            "--kich-thuoc" => {
                let van_ban = gia_tri("--kich-thuoc")?;
                ket_qua.kich_thuoc = Some(doc_kich_thuoc(&van_ban).ok_or_else(|| format!("Kích thước không hợp lệ: {van_ban}"))?);
            }
            "--kich-ban" => {
                ket_qua.kich_ban = gia_tri("--kich-ban")?.split(';').map(|b| b.trim().to_string()).filter(|b| !b.is_empty()).collect();
            }
            "--help" | "-h" | "/?" => return Err(HUONG_DAN.to_string()),
            khac if khac.starts_with("--") => return Err(format!("Không biết tham số «{khac}»\n{HUONG_DAN}")),
            // Đường dẫn trơn (lối tắt, "Mở bằng", dòng lệnh, Windows): như --thu-muc.
            duong => ket_qua.thu_muc = chuan_hoa_duong(duong),
        }
    }
    Ok(ket_qua)
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    fn doc_chuoi(s: &[&str]) -> ThamSo {
        doc(s.iter().map(|x| x.to_string())).unwrap()
    }

    #[test]
    fn tu_chay_khong_co_du_lieu_thi_khong_ghi_gi() {
        let t = doc_chuoi(&["--ngam"]);
        assert!(t.tu_dong());
        assert_eq!(t.thu_muc_du_lieu(), None);
        let t = doc_chuoi(&["--ngam", "--du-lieu", r"C:\x\du_lieu", "--goc-tim", "a", "--goc-tim", "b"]);
        assert_eq!(t.thu_muc_du_lieu(), Some(PathBuf::from(r"C:\x\du_lieu")));
        assert_eq!(t.goc_tim, vec![PathBuf::from("a"), PathBuf::from("b")]);
    }

    #[test]
    fn duong_dan_tron_va_co_mot_cua_so() {
        let t = doc_chuoi(&[r"C:\Dự án", "--ten-phien", "thu1", "--chi-gui"]);
        assert_eq!(t.thu_muc, Some(PathBuf::from(r"C:\Dự án")));
        assert_eq!(t.ten_phien.as_deref(), Some("thu1"));
        assert!(t.chi_gui && !t.cua_so_moi && !t.tu_dong());
        assert!(doc(["--khong-co".to_string()].into_iter()).is_err());
    }

    #[test]
    fn tham_so_windows_truyen_vao() {
        // Lệnh `"exe" --tu-windows "%1"`: thư mục, ổ đĩa (tách tham số ra `C:"`), Win+E.
        let t = doc_chuoi(&["--tu-windows", r"C:\Users\a\Tài liệu"]);
        assert!(t.tu_windows && !t.tu_dong());
        assert_eq!(t.thu_muc, Some(PathBuf::from(r"C:\Users\a\Tài liệu")));
        assert_eq!(doc_chuoi(&["--tu-windows", "C:\""]).thu_muc, Some(PathBuf::from(r"C:\")));
        assert_eq!(doc_chuoi(&["--tu-windows", r"D:\"]).thu_muc, Some(PathBuf::from(r"D:\")));
        assert_eq!(doc_chuoi(&["--tu-windows", "E:"]).thu_muc, Some(PathBuf::from(r"E:\")));
        assert_eq!(doc_chuoi(&["--tu-windows", "::{20D04FE0-3AEA-1069-A2D8-08002B30309D}"]).thu_muc, Some(loi::ViTriAo::MayNay.duong()));
        assert_eq!(doc_chuoi(&["--tu-windows", "shell:::{679f85cb-0220-4080-b29b-5540cc05aab6}"]).thu_muc, Some(loi::ViTriAo::TrangChu.duong()));
        assert_eq!(doc_chuoi(&["--tu-windows", "::{f874310e-b6b7-47dc-bc84-b9e6b38f5903}"]).thu_muc, Some(loi::ViTriAo::TrangChu.duong()));
        assert_eq!(doc_chuoi(&["--tu-windows", "shell:::{52205fd8-5dfb-447d-801a-d0b52f2e83e1}"]).thu_muc, None);
        assert_eq!(doc_chuoi(&["--tu-windows"]).thu_muc, None);
        assert_eq!(doc_chuoi(&["--tu-windows", ""]).thu_muc, None);
        assert_eq!(doc_chuoi(&[r"\\may\chia se\"]).thu_muc, Some(PathBuf::from(r"\\may\chia se\")));
        assert_eq!(doc_chuoi(&["--dat-mo-thu-muc", "bat"]).dat_mo_thu_muc, Some(true));
        assert!(doc(["--dat-mo-thu-muc".to_string(), "co".to_string()].into_iter()).is_err());
    }

    /// Tách dòng lệnh thật như Windows truyền (CommandLineToArgvW) rồi đọc:
    /// chứng minh `"C:\"` bị tách thành `C:"` và được sửa lại.
    #[test]
    fn dong_lenh_o_dia_tach_that() {
        use windows_sys::Win32::UI::Shell::CommandLineToArgvW;
        let dong: Vec<u16> = "\"C:\\Q\\quanlytep.exe\" --tu-windows \"C:\\\"\0".encode_utf16().collect();
        let mut so = 0;
        // SAFETY: chuỗi kết thúc bằng 0; mảng trả về được giải phóng bằng LocalFree.
        let tham_so: Vec<String> = unsafe {
            let p = CommandLineToArgvW(dong.as_ptr(), &mut so);
            let ra = (0..so as usize)
                .map(|i| {
                    let s = *p.add(i);
                    let dai = (0..).take_while(|&j| *s.add(j) != 0).count();
                    String::from_utf16_lossy(std::slice::from_raw_parts(s, dai))
                })
                .collect();
            windows_sys::Win32::Foundation::LocalFree(p as _);
            ra
        };
        assert_eq!(tham_so[2], "C:\"");
        assert_eq!(doc(tham_so.into_iter().skip(1)).unwrap().thu_muc, Some(PathBuf::from(r"C:\")));
    }

    #[test]
    fn co_agent() {
        let t = doc_chuoi(&["--agent", "antigravity", "--agent-muc", "ky", "--agent-chuong-trinh", "gia.exe"]);
        assert_eq!(t.agent.as_deref(), Some("antigravity"));
        assert_eq!(t.agent_muc.as_deref(), Some("ky"));
        assert_eq!(t.agent_chuong_trinh, Some(PathBuf::from("gia.exe")));
        assert!(doc(["--agent".to_string(), "gpt".to_string()].into_iter()).is_err());
    }
}
