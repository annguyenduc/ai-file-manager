//! Reads command-line arguments.
//! Đọc tham số dòng lệnh.

use std::path::PathBuf;

/// Slint renderer.
/// Bộ vẽ của Slint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoVe {
    /// FemtoVG on OpenGL, letting Slint fall back to another renderer if the machine lacks OpenGL.
    /// FemtoVG trên OpenGL, để Slint tự lùi về bộ vẽ khác nếu máy thiếu OpenGL.
    Femtovg,
    /// FemtoVG, OpenGL required (faster startup, no fallback).
    /// FemtoVG, bắt buộc OpenGL (khởi động nhanh hơn, không có đường lùi).
    FemtovgGl,
    /// Software (CPU) renderer.
    /// Bộ vẽ phần mềm (CPU).
    Software,
}

#[derive(Debug, Default)]
pub struct ThamSo {
    /// Folder opened at start; if absent, the home folder.
    /// Thư mục mở lúc đầu; không có thì là thư mục nhà.
    pub thu_muc: Option<PathBuf>,
    /// Right pane folder (also enables split view).
    /// Thư mục của ngăn phải (kèm bật chia đôi).
    pub thu_muc_phai: Option<PathBuf>,
    pub chia_doi: bool,
    pub hien_agent: bool,
    /// Captures the window contents to a PNG file, then exits.
    /// Tự chụp nội dung cửa sổ ra tệp PNG rồi thoát.
    pub tu_chup: Option<PathBuf>,
    /// Capture only a region (logical x, y, width, height; negative x measured from the right edge), scaled 2×.
    /// Chỉ chụp một vùng (x, y, rộng, cao lô-gíc; x âm tính từ mép phải), phóng to gấp đôi.
    pub vung_chup: Option<crate::chup::VungChup>,
    /// Prints the time to the first frame, then exits.
    /// In thời gian tới khung hình đầu tiên rồi thoát.
    pub do_khoi_dong: bool,
    /// Prints the memory in use while idle, then exits.
    /// In bộ nhớ đang dùng khi đứng yên rồi thoát.
    pub do_bo_nho: bool,
    /// Scrolls the list continuously, prints each frame's draw time, then exits.
    /// Cuộn danh sách liên tục, in thời gian vẽ từng khung hình rồi thoát.
    pub do_cuon: bool,
    pub bo_ve: Option<BoVe>,
    /// Window size (logical points).
    /// Kích thước cửa sổ (điểm lô-gíc).
    pub kich_thuoc: Option<(f32, f32)>,
    /// Window top-left corner on the screen (physical pixels): a tab torn off lands under the mouse.
    /// Góc trên trái cửa sổ trên màn hình (điểm ảnh thật): tab kéo tách ra nằm dưới chuột.
    pub vi_tri: Option<(i32, i32)>,
    /// Self-test steps, separated by semicolons.
    /// Các bước tự thử, cách nhau bằng dấu chấm phẩy.
    pub kich_ban: Vec<String>,
    /// Shows the window without activating it, off-screen.
    /// Hiện cửa sổ không kích hoạt, ngoài màn hình.
    pub ngam: bool,
    /// App data folder (preview image cache, search index, settings,
    /// rule logs). Default `%LOCALAPPDATA%\QuanLyTep`.
    /// Thư mục dữ liệu của ứng dụng (kho hình xem trước, chỉ mục tìm, cài
    /// đặt, nhật ký quy tắc). Mặc định `%LOCALAPPDATA%\QuanLyTep`.
    pub du_lieu: Option<PathBuf>,
    /// Preview image cache file (default `<dữ liệu>\xem_truoc.sqlite`).
    /// Tệp kho hình xem trước (mặc định `<dữ liệu>\xem_truoc.sqlite`).
    pub kho: Option<PathBuf>,
    /// Index roots for whole-machine search (instead of the drives in settings; for testing).
    /// Gốc lập chỉ mục cho tìm cả máy (thay cho ổ đĩa trong cài đặt; để thử).
    pub goc_tim: Vec<PathBuf>,
    /// Private mutex / pipe name for "single window" testing (doesn't touch the real instance).
    /// Tên mutex / pipe riêng cho thử nghiệm "một cửa sổ" (không đụng bản thật).
    pub ten_phien: Option<String>,
    /// Opens a separate window, not forwarded to the running instance (Ctrl+N uses this flag).
    /// Mở cửa sổ riêng, không gửi sang bản đang chạy (Ctrl+N dùng cờ này).
    pub cua_so_moi: bool,
    /// Restores the tabs of a previous window (a file in `<dữ liệu>\phien`), paired with `--cua-so-moi`.
    /// Mở lại các tab của một cửa sổ lần trước (tệp trong `<dữ liệu>\phien`), đi kèm `--cua-so-moi`.
    pub mo_phien: Option<PathBuf>,
    /// Only forwards the path to the running instance, then exits; if there's none,
    /// exits with code 4 without opening a window (so tests never show a window).
    /// Chỉ gửi đường dẫn sang bản đang chạy rồi thoát; không có bản nào thì
    /// thoát với mã 4, không mở cửa sổ (để thử không bao giờ hiện cửa sổ).
    pub chi_gui: bool,
    /// Large agent for this run (overrides settings, not saved): claude | antigravity | tat.
    /// Automated mode without this flag turns the large agent off (no usage spent while testing).
    /// Agent lớn cho lần chạy này (thay cài đặt, không ghi lại): claude | antigravity | tat.
    /// Chế độ tự chạy mà không có cờ này thì agent lớn tắt (không tốn lượt dùng khi thử).
    pub agent: Option<String>,
    /// Program run instead of `claude` / `agy` (fake agent for testing).
    /// Chương trình chạy thay cho `claude` / `agy` (agent giả để thử).
    pub agent_chuong_trinh: Option<PathBuf>,
    /// Level for this run: nhanh | ky.
    /// Mức cho lần chạy này: nhanh | ky.
    pub agent_muc: Option<String>,
    /// Invoked by Windows (double-clicking a folder / drive, Win+E when "Open folders with
    /// File Manager" is enabled). If the app can't build its window, open with File Explorer.
    /// Windows gọi (bấm đúp thư mục / ổ đĩa, Win+E khi đã bật "Mở thư mục bằng
    /// Quản lý tệp"). Ứng dụng không dựng được cửa sổ thì mở bằng File Explorer.
    pub tu_windows: bool,
    /// Enables (`true`) / disables the "Open folders with File Manager" option, then exits without opening a window.
    /// Bật (`true`) / tắt tuỳ chọn "Mở thư mục bằng Quản lý tệp" rồi thoát, không mở cửa sổ.
    pub dat_mo_thu_muc: Option<bool>,
    /// Runs the separate job window (copy, move, delete) instead of the app (src/cua_so_viec.rs).
    /// Chạy cửa sổ việc tách rời (chép, chuyển, xoá) thay cho ứng dụng (src/cua_so_viec.rs).
    pub cua_so_viec: bool,
}

impl ThamSo {
    /// Automated run-then-exit mode (capture, measure, script): the window is not
    /// activated and no files are opened.
    /// Chế độ tự chạy rồi tự thoát (chụp, đo, kịch bản): cửa sổ không được
    /// kích hoạt và không mở tệp nào.
    pub fn tu_dong(&self) -> bool {
        self.ngam || self.tu_chup.is_some() || self.do_khoi_dong || self.do_bo_nho || self.do_cuon || !self.kich_ban.is_empty()
    }

    /// The actual data folder used for this run. Automated mode without
    /// `--du-lieu` uses no folder (doesn't write to
    /// `%LOCALAPPDATA%` when testing): no image cache, no index, no logs.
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
  --vi-tri <X,Y>               góc trên trái cửa sổ trên màn hình (điểm ảnh thật; tab kéo tách ra)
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
  --cua-so-viec                chạy cửa sổ chép / chuyển / xoá tách rời (ứng dụng tự gọi)
  --tu-windows                 do Windows gọi khi mở thư mục; hỏng thì lùi về File Explorer";

/// Normalizes a Windows path passed in (the `"exe" "%1"` command of Directory,
/// Drive, Win+E). Returns `None` when Home should be opened.
/// - A drive's `"%1"` is `"C:\"`: standard argument splitting treats `\"` as a real
///   double quote, so we get `C:"`; restore it to `C:\`.
/// - `C:` (without `\`) is drive C's current directory, not the drive root: append `\`.
/// - Home / Quick access / This PC (`::{CLSID}`, `shell:::{CLSID}`,
///   `shell:MyComputerFolder`): the corresponding virtual location (`loi::vi_tri_ao`).
/// - Other `::{CLSID}`, `shell:…` (unknown virtual folder, Win+E) or empty: `None`, open the
///   location per the "Open app at" setting.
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
        // A folder on a phone ("Open in new window"). / Thư mục trên điện thoại ("Mở trong cửa sổ mới").
        return loi::vi_tri_ao::nhan_dien(s).map(|vt| vt.duong()).or_else(|| Some(PathBuf::from(s)).filter(|d| loi::vi_tri_ao::la_thiet_bi(d)));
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

fn doc_vi_tri(van_ban: &str) -> Option<(i32, i32)> {
    let (x, y) = van_ban.split_once(',')?;
    Some((x.trim().parse().ok()?, y.trim().parse().ok()?))
}

fn doc_kich_thuoc(van_ban: &str) -> Option<(f32, f32)> {
    let (rong, cao) = van_ban.split_once(['x', 'X'])?;
    let (rong, cao) = (rong.trim().parse::<f32>().ok()?, cao.trim().parse::<f32>().ok()?);
    (rong >= 200.0 && cao >= 200.0).then_some((rong, cao))
}

/// Reads the arguments; on error returns a message to print before exiting.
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
            "--cua-so-viec" => ket_qua.cua_so_viec = true,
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
            "--vi-tri" => {
                let van_ban = gia_tri("--vi-tri")?;
                ket_qua.vi_tri = Some(doc_vi_tri(&van_ban).ok_or_else(|| format!("Vị trí không hợp lệ: {van_ban}"))?);
            }
            "--kich-ban" => {
                ket_qua.kich_ban = gia_tri("--kich-ban")?.split(';').map(|b| b.trim().to_string()).filter(|b| !b.is_empty()).collect();
            }
            "--help" | "-h" | "/?" => return Err(HUONG_DAN.to_string()),
            khac if khac.starts_with("--") => return Err(format!("Không biết tham số «{khac}»\n{HUONG_DAN}")),
            // A bare path (shortcut, "Open with", command line, Windows): same as --thu-muc.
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
    fn vi_tri_cua_so() {
        let t = doc_chuoi(&["--cua-so-moi", "--vi-tri", "-1200,340", "--kich-thuoc", "900x600"]);
        assert_eq!(t.vi_tri, Some((-1200, 340)));
        assert_eq!(t.kich_thuoc, Some((900.0, 600.0)));
        assert!(doc(["--vi-tri".to_string(), "10".to_string()].into_iter()).is_err());
    }

    #[test]
    fn tham_so_windows_truyen_vao() {
        // Command `"exe" --tu-windows "%1"`: folder, drive (argument splitting yields `C:"`), Win+E.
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

    /// Splits a real command line the way Windows passes it (CommandLineToArgvW), then reads it:
    /// proves `"C:\"` is split into `C:"` and gets fixed.
    /// Tách dòng lệnh thật như Windows truyền (CommandLineToArgvW) rồi đọc:
    /// chứng minh `"C:\"` bị tách thành `C:"` và được sửa lại.
    #[test]
    fn dong_lenh_o_dia_tach_that() {
        use windows_sys::Win32::UI::Shell::CommandLineToArgvW;
        let dong: Vec<u16> = "\"C:\\Q\\quanlytep.exe\" --tu-windows \"C:\\\"\0".encode_utf16().collect();
        let mut so = 0;
        // SAFETY: the string is zero-terminated; the returned array is freed with LocalFree.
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
