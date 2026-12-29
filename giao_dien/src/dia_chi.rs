//! Address bar like File Explorer: understands typed text (`%BIẾN%`, `shell:name`, UNC,
//! files, commands such as `cmd` / `powershell` / `wt` run in the open folder), suggests
//! while typing (matching subfolders, previously typed paths), dropdowns for the
//! arrows between segments (subfolders), the leading arrow (Home, This PC, drives,
//! common folders) and the "…" segment (hidden segments).
//!
//! Disk reads (subfolders) always run on a background thread; stale results (the user
//! kept typing) are dropped by turn number.
//! Ô địa chỉ như File Explorer: hiểu chữ gõ (`%BIẾN%`, `shell:tên`, UNC,
//! tệp, lệnh như `cmd` / `powershell` / `wt` chạy ở thư mục đang mở), gợi ý
//! khi gõ (thư mục con khớp, đường dẫn đã gõ trước), bảng thả xuống của mũi
//! tên giữa các mảnh (thư mục con), của mũi tên đầu (Trang chủ, Máy này, ổ đĩa,
//! thư mục quen thuộc) và của mảnh "…" (các mảnh bị ẩn).
//!
//! Đọc đĩa (thư mục con) luôn ở luồng nền; kết quả cũ (người dùng đã gõ tiếp)
//! bị bỏ theo số lượt.

use crate::dieu_khien::BoDieuKhien;
use crate::{bang_tam, du_lieu, MucDs, DH, GD};
use loi::he_thong;
use loi::ngan::{chuan_hoa_duong_dan, rut_gon_cham};
use loi::vi_tri_ao::{self, ViTriAo};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// Maximum number of suggestions under the address bar.
/// Số gợi ý tối đa dưới ô địa chỉ.
const TOI_DA_GOI_Y: usize = 14;
/// Number of typed paths remembered.
/// Số đường dẫn đã gõ được nhớ.
const TOI_DA_DA_GO: usize = 25;
/// Maximum number of items in a dropdown (very large folders).
/// Số mục tối đa của bảng thả xuống (thư mục rất lớn).
const TOI_DA_DS: usize = 2000;
const TEP_DA_GO: &str = "dia_chi_da_go.txt";

// ----- Understanding typed text -----
// ----- Hiểu chữ gõ -----

/// Where text typed in the address bar leads.
/// Nơi chữ gõ ở ô địa chỉ dẫn tới.
#[derive(Debug, Clone, PartialEq)]
pub enum Dich {
    /// A real folder or a virtual location (`::{CLSID}` of Home, This PC).
    /// Thư mục thật hoặc vị trí ảo (`::{CLSID}` của Trang chủ, Máy này).
    ThuMuc(PathBuf),
    /// File: open the containing folder with the file preselected.
    /// Tệp: mở thư mục chứa và chọn sẵn tệp.
    Tep(PathBuf),
    /// Program found on PATH (full path, remaining arguments).
    /// Chương trình tìm thấy trên PATH (đường dẫn đủ, phần tham số còn lại).
    Lenh(PathBuf, String),
    /// `shell:` for which Windows gives no path (virtual folder): ask File Explorer to open it.
    /// `shell:` mà Windows không cho đường dẫn (thư mục ảo): nhờ File Explorer mở.
    MoNgoai(String),
}

/// Replaces `%BIẾN%` with its value; unknown variables are left as is, like cmd.
/// Thay `%BIẾN%` bằng giá trị; biến không có thì giữ nguyên như cmd.
pub fn mo_rong_bien(van_ban: &str, lay: impl Fn(&str) -> Option<String>) -> String {
    let mut ra = String::with_capacity(van_ban.len());
    let mut con = van_ban;
    while let Some(dau) = con.find('%') {
        ra.push_str(&con[..dau]);
        let sau = &con[dau + 1..];
        match sau.find('%') {
            Some(cuoi) if cuoi > 0 => {
                let ten = &sau[..cuoi];
                match lay(ten) {
                    Some(gt) => ra.push_str(&gt),
                    None => {
                        ra.push('%');
                        ra.push_str(ten);
                        ra.push('%');
                    }
                }
                con = &sau[cuoi + 1..];
            }
            _ => {
                ra.push('%');
                con = sau;
            }
        }
    }
    ra.push_str(con);
    ra
}

fn bien_moi_truong(ten: &str) -> Option<String> {
    std::env::var_os(ten).map(|v| v.to_string_lossy().into_owned())
}

/// `shell:Downloads\Ảnh` → `("Downloads", "Ảnh")`. Case-insensitive.
/// `shell:Downloads\Ảnh` → `("Downloads", "Ảnh")`. Không phân biệt hoa thường.
pub fn tach_shell(van_ban: &str) -> Option<(&str, &str)> {
    let dau = van_ban.get(..6)?;
    if !dau.eq_ignore_ascii_case("shell:") {
        return None;
    }
    let con = &van_ban[6..];
    let (ten, phan_con) = match con.find(['\\', '/']) {
        Some(i) => (&con[..i], con[i + 1..].trim_start_matches(['\\', '/'])),
        None => (con, ""),
    };
    (!ten.is_empty()).then_some((ten.trim(), phan_con))
}

/// Maps a familiar name (no spaces, as Explorer accepts) to the canonical
/// Known Folder name; other names are used as is.
/// Tên quen gọi (không dấu cách, như Explorer chấp nhận) đổi sang tên chuẩn của
/// Known Folder; tên khác dùng nguyên.
fn ten_chuan(ten: &str) -> String {
    let thuong = ten.to_ascii_lowercase().replace(' ', "");
    let chuan = match thuong.as_str() {
        "localappdata" => "Local AppData",
        "locallowappdata" | "localappdatalow" => "LocalAppDataLow",
        "documents" | "mydocuments" => "Personal",
        "pictures" | "mypictures" => "My Pictures",
        "music" | "mymusic" => "My Music",
        "videos" | "myvideo" | "myvideos" => "My Video",
        "startmenu" => "Start Menu",
        "commonstartup" => "Common Startup",
        "commonprograms" => "Common Programs",
        "commonstartmenu" => "Common Start Menu",
        "commonappdata" => "Common AppData",
        "commondesktop" | "commondesktopfolder" => "Common Desktop",
        "commondocuments" => "Common Documents",
        "programfiles" => "ProgramFiles",
        "programfilesx86" => "ProgramFilesX86",
        "userprofiles" => "UserProfiles",
        "savedgames" => "SavedGames",
        "cdburning" => "CD Burning",
        "quicklaunch" => "Quick Launch",
        "userpinned" => "User Pinned",
        _ => return ten.to_string(),
    };
    chuan.to_string()
}

/// Path of a Known Folder by name (`shell:downloads`, `startup`,
/// `appdata`, `recent`, `sendto`…): asks IKnownFolderManager, otherwise falls back
/// to a few environment variables. Virtual folders (Recycle Bin, Control Panel…) return `None`.
/// Đường dẫn của một Known Folder theo tên (`shell:downloads`, `startup`,
/// `appdata`, `recent`, `sendto`…): hỏi IKnownFolderManager, không được thì
/// tra vài biến môi trường. Thư mục ảo (Thùng rác, Control Panel…) trả `None`.
pub fn duong_shell(ten: &str) -> Option<PathBuf> {
    let chuan = ten_chuan(ten);
    if let Some(d) = hoi_known_folder(&chuan) {
        return Some(d);
    }
    let bien = match chuan.to_ascii_lowercase().as_str() {
        "appdata" => "APPDATA",
        "local appdata" => "LOCALAPPDATA",
        "profile" => "USERPROFILE",
        "windows" => "WINDIR",
        "programfiles" => "ProgramFiles",
        "programfilesx86" => "ProgramFiles(x86)",
        "common appdata" => "ProgramData",
        "public" => "PUBLIC",
        _ => return None,
    };
    std::env::var_os(bien).map(PathBuf::from)
}

fn hoi_known_folder(ten: &str) -> Option<PathBuf> {
    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_INPROC_SERVER};
    use windows::Win32::UI::Shell::{IKnownFolderManager, KnownFolderManager};
    let _com = crate::menu_phai::shell::Com::moi();
    let ten_w = HSTRING::from(ten);
    // SAFETY: ordinary COM calls; the returned string is allocated by COM and freed right after copying.
    // SAFETY: lời gọi COM thường; chuỗi trả về do COM cấp, giải phóng ngay sau khi chép.
    unsafe {
        let quan_ly: IKnownFolderManager = CoCreateInstance(&KnownFolderManager, None, CLSCTX_INPROC_SERVER).ok()?;
        let tm = quan_ly.GetFolderByName(PCWSTR(ten_w.as_ptr())).ok()?;
        let p = tm.GetPath(0).ok()?;
        let chu = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        chu.filter(|c| !c.is_empty()).map(PathBuf::from)
    }
}

/// Splits a typed command into the program name (quotes stripped) and the arguments.
/// Tách lệnh gõ thành tên chương trình (bỏ ngoặc kép) và phần tham số.
fn tach_lenh(van_ban: &str) -> (&str, &str) {
    let gon = van_ban.trim();
    if let Some(con) = gon.strip_prefix('"') {
        if let Some(cuoi) = con.find('"') {
            return (&con[..cuoi], con[cuoi + 1..].trim());
        }
    }
    match gon.find(char::is_whitespace) {
        Some(i) => (&gon[..i], gon[i..].trim()),
        None => (gon, ""),
    }
}

/// Finds a program like cmd does: bare names only (no `\`, `/`, `:`), tries each
/// PATH folder with each PATHEXT extension. Runs nothing.
/// Tìm chương trình như cmd: chỉ tên trần (không có `\`, `/`, `:`), thử từng
/// thư mục của PATH với từng đuôi của PATHEXT. Không chạy gì.
pub fn tim_lenh_trong(van_ban: &str, path: &str, pathext: &str, co_tep: impl Fn(&Path) -> bool) -> Option<(PathBuf, String)> {
    let (ten, tham_so) = tach_lenh(van_ban);
    if ten.is_empty() || ten.contains(['\\', '/', ':', '%', '*', '?']) || ten.starts_with('.') {
        return None;
    }
    let duoi: Vec<String> = pathext.split(';').map(|d| d.trim().to_ascii_lowercase()).filter(|d| d.starts_with('.')).collect();
    let co_duoi = duoi.iter().any(|d| ten.to_ascii_lowercase().ends_with(d.as_str()));
    for thu_muc in path.split(';').map(|d| d.trim().trim_matches('"')).filter(|d| !d.is_empty()) {
        let goc = Path::new(thu_muc);
        if co_duoi {
            let tep = goc.join(ten);
            if co_tep(&tep) {
                return Some((tep, tham_so.to_string()));
            }
        }
        for d in &duoi {
            let tep = goc.join(format!("{ten}{d}"));
            if co_tep(&tep) {
                return Some((tep, tham_so.to_string()));
            }
        }
    }
    None
}

/// Finds a command using the process's real PATH and PATHEXT.
/// Tìm lệnh theo PATH, PATHEXT thật của tiến trình.
pub fn tim_lenh(van_ban: &str) -> Option<(PathBuf, String)> {
    let path = bien_moi_truong("PATH").unwrap_or_default();
    let pathext = bien_moi_truong("PATHEXT").unwrap_or_else(|| ".COM;.EXE;.BAT;.CMD".into());
    tim_lenh_trong(van_ban, &path, &pathext, |p| p.is_file())
}

/// Turns typed text into a path (without touching the disk): virtual locations, `%BIẾN%`, `shell:`,
/// paths relative to `thu_muc`. `Err(name)`: a `shell:` with no path.
/// Đổi chữ gõ thành đường dẫn (chưa hỏi đĩa): vị trí ảo, `%BIẾN%`, `shell:`,
/// đường dẫn tương đối tính từ `thu_muc`. `Err(tên)`: `shell:` không có đường dẫn.
pub fn giai_duong(van_ban: &str, thu_muc: Option<&Path>) -> Option<Result<PathBuf, String>> {
    let gon = van_ban.trim().trim_matches('"').trim();
    if gon.is_empty() {
        return None;
    }
    if let Some(ao) = vi_tri_ao::nhan_dien(gon) {
        return Some(Ok(ao.duong()));
    }
    // "This PC\Phone\…", as the box shows it. / "Máy này\Điện thoại\…", đúng như ô đang hiện.
    if let Some(d) = vi_tri_ao::doc_chu_thiet_bi(gon) {
        return Some(Ok(d));
    }
    let mo_rong = mo_rong_bien(gon, bien_moi_truong);
    let mo_rong = match tach_shell(&mo_rong) {
        Some((ten, con)) => match duong_shell(ten) {
            Some(goc) if con.is_empty() => goc.to_string_lossy().into_owned(),
            Some(goc) => goc.join(con).to_string_lossy().into_owned(),
            None => return Some(Err(mo_rong.clone())),
        },
        None => mo_rong,
    };
    let duong = chuan_hoa_duong_dan(&mo_rong)?;
    if duong.is_absolute() {
        return Some(Ok(rut_gon_cham(&duong)));
    }
    let thu_muc = thu_muc.filter(|t| vi_tri_ao::cua(t).is_none())?;
    Some(Ok(rut_gon_cham(&thu_muc.join(duong))))
}

/// Where typed text leads (checks the disk: folder, file, then command).
/// Nơi chữ gõ dẫn tới (có hỏi đĩa: thư mục, tệp, rồi mới tới lệnh).
pub fn giai(van_ban: &str, thu_muc: Option<&Path>) -> Option<Dich> {
    match giai_duong(van_ban, thu_muc) {
        Some(Err(ten)) => return Some(Dich::MoNgoai(ten)),
        Some(Ok(d)) if vi_tri_ao::cua(&d).is_some() || vi_tri_ao::la_thiet_bi(&d) || d.is_dir() => return Some(Dich::ThuMuc(d)),
        Some(Ok(d)) if d.is_file() && !vi_tri_ao::la_thu_vien(&d) => return Some(Dich::Tep(d)),
        Some(Ok(d)) => {
            if let Some((exe, tham_so)) = tim_lenh(van_ban) {
                return Some(Dich::Lenh(exe, tham_so));
            }
            // Not on disk: still navigate so the pane reports the error as before.
            // Không có trên đĩa: vẫn đi tới để ngăn báo lỗi như trước.
            return Some(Dich::ThuMuc(d));
        }
        None => {}
    }
    tim_lenh(van_ban).map(|(exe, t)| Dich::Lenh(exe, t))
}

// ----- Suggestions while typing -----
// ----- Gợi ý khi gõ -----

/// Splits typed text into the folder part (keeping the trailing `\`) and the name prefix being typed.
/// Tách chữ gõ thành phần thư mục (giữ dấu `\` cuối) và tiền tố tên đang gõ.
pub fn tach_dia_chi(go: &str) -> (&str, &str) {
    match go.rfind(['\\', '/']) {
        Some(i) => (&go[..=i], &go[i + 1..]),
        None => ("", go),
    }
}

/// Picks suggestions: typed paths starting with the typed text (first), then subfolders
/// of the folder part whose names start with the prefix. Case-insensitive.
/// Chọn gợi ý: đường dẫn đã gõ bắt đầu bằng chữ gõ (lên trước), rồi thư mục
/// con của phần thư mục có tên bắt đầu bằng tiền tố. Không phân biệt hoa thường.
pub fn chon_goi_y(go: &str, con: &[String], da_go: &[String], toi_da: usize) -> Vec<String> {
    let (cha, tien_to) = tach_dia_chi(go);
    let go_thuong = go.to_lowercase();
    let tien_to = tien_to.to_lowercase();
    let mut ra: Vec<String> = Vec::new();
    let them = |ra: &mut Vec<String>, s: String| {
        if !ra.iter().any(|r| r.eq_ignore_ascii_case(&s)) && !s.eq_ignore_ascii_case(go) {
            ra.push(s);
        }
    };
    if !go.trim().is_empty() {
        for d in da_go.iter().filter(|d| d.to_lowercase().starts_with(&go_thuong)) {
            them(&mut ra, d.clone());
        }
    }
    // Prefix match ignores diacritics (typing "tai" yields "Tài liệu"), sorted by diacritic-free name.
    // Tên khớp tiền tố không phân biệt dấu (gõ "tai" ra "Tài liệu"), sắp theo tên không dấu.
    let tien_to = loi::bo_dau::gap(&tien_to);
    let mut khop: Vec<&String> = con.iter().filter(|t| loi::bo_dau::gap(t).starts_with(&tien_to)).collect();
    khop.sort_by_key(|t| (loi::bo_dau::gap(t), t.to_lowercase()));
    for t in khop {
        them(&mut ra, format!("{cha}{t}"));
    }
    ra.truncate(toi_da);
    ra
}

/// Adds a path to the front of the typed list (drops duplicates, keeps `toi_da`).
/// Thêm một đường dẫn vào đầu danh sách đã gõ (bỏ bản trùng, giữ `toi_da`).
pub fn nho_da_go(ds: &mut Vec<String>, duong: &str, toi_da: usize) {
    let duong = duong.trim();
    if duong.is_empty() {
        return;
    }
    ds.retain(|d| !d.eq_ignore_ascii_case(duong));
    ds.insert(0, duong.to_string());
    ds.truncate(toi_da);
}

// ----- Reading subfolders -----
// ----- Đọc thư mục con -----

/// Subfolders (non-hidden) of a folder, sorted by name.
/// Thư mục con (không ẩn) của một thư mục, sắp theo tên.
pub fn thu_muc_con(thu_muc: &Path, toi_da: usize) -> Vec<(String, PathBuf)> {
    use std::os::windows::fs::MetadataExt;
    const AN: u32 = 0x2;
    if vi_tri_ao::la_thiet_bi(thu_muc) {
        let mut ds = crate::thiet_bi::thu_muc_con(thu_muc, false);
        ds.truncate(toi_da);
        return ds;
    }
    let Ok(doc) = std::fs::read_dir(thu_muc) else { return Vec::new() };
    let mut ra: Vec<(String, PathBuf)> = doc
        .filter_map(Result::ok)
        .filter(|m| m.file_type().map(|k| k.is_dir()).unwrap_or(false) || m.metadata().map(|md| md.is_dir()).unwrap_or(false))
        .filter(|m| m.metadata().map(|md| md.file_attributes() & AN == 0).unwrap_or(true))
        .take(toi_da)
        .map(|m| (m.file_name().to_string_lossy().into_owned(), m.path()))
        .collect();
    ra.sort_by_key(|(t, _)| t.to_lowercase());
    ra
}

// ----- State on the UI thread -----
// ----- Trạng thái ở luồng giao diện -----

thread_local! {
    static DA_GO: RefCell<Option<Vec<String>>> = const { RefCell::new(None) };
    /// Latest suggestion turn (results from older turns are dropped).
    /// Lượt gợi ý mới nhất (kết quả của lượt cũ bị bỏ).
    static LUOT_GOI_Y: Cell<u64> = const { Cell::new(0) };
    static LUOT_DS: Cell<u64> = const { Cell::new(0) };
    /// Subfolders read last time for suggestions (typing on in the same folder does not reread).
    /// Thư mục con đã đọc lần trước cho gợi ý (gõ tiếp trong cùng thư mục không đọc lại).
    static BO_NHO_CON: RefCell<Option<(PathBuf, Vec<String>)>> = const { RefCell::new(None) };
    static MO_HINH_GOI_Y: Rc<VecModel<MucDs>> = Rc::new(VecModel::default());
    static MO_HINH_DS: Rc<VecModel<MucDs>> = Rc::new(VecModel::default());
}

fn da_go() -> Vec<String> {
    DA_GO.with(|d| {
        d.borrow_mut()
            .get_or_insert_with(|| {
                du_lieu::duong(TEP_DA_GO)
                    .and_then(|t| std::fs::read_to_string(t).ok())
                    .map(|s| s.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_string).collect())
                    .unwrap_or_default()
            })
            .clone()
    })
}

fn ghi_da_go(duong: &str) {
    let mut ds = da_go();
    nho_da_go(&mut ds, duong, TOI_DA_DA_GO);
    if let Some(tep) = du_lieu::duong(TEP_DA_GO) {
        let _ = std::fs::write(tep, ds.join("\n") + "\n");
    }
    DA_GO.with(|d| *d.borrow_mut() = Some(ds));
}

/// "Delete history" in the address bar's menu: forgets every typed path (memory and file).
/// "Xoá lịch sử" trong bảng chọn của ô địa chỉ: quên mọi đường dẫn đã gõ (bộ nhớ và tệp).
pub fn xoa_da_go() {
    if let Some(tep) = du_lieu::duong(TEP_DA_GO) {
        let _ = std::fs::remove_file(tep);
    }
    DA_GO.with(|d| *d.borrow_mut() = Some(Vec::new()));
}

/// Attaches the dropdown and suggestion models to the UI.
/// Gắn mô hình của bảng thả xuống và gợi ý vào giao diện.
pub fn khoi_tao(ui: &crate::CuaSo) {
    let dh = ui.global::<DH>();
    MO_HINH_GOI_Y.with(|m| dh.set_goi_y(ModelRc::from(m.clone())));
    MO_HINH_DS.with(|m| dh.set_ds(ModelRc::from(m.clone())));
}

fn thu_muc_hien(bo: &BoDieuKhien) -> PathBuf {
    bo.trang_thai.borrow().ngan_hd().duong_dan().to_path_buf()
}

/// Enter in the address bar.
/// Enter ở ô địa chỉ.
pub fn di_toi(bo: &BoDieuKhien, van_ban: &str) {
    let hien = thu_muc_hien(bo);
    an_goi_y(bo);
    match giai(van_ban, Some(&hien)) {
        // Typed in a split tab, Settings opens in its own tab so the two panes stay as they are.
        // Gõ ở tab đang chia đôi thì Cài đặt mở ở tab riêng, hai ngăn giữ nguyên.
        Some(Dich::ThuMuc(d)) if vi_tri_ao::cua(&d) == Some(vi_tri_ao::ViTriAo::CaiDat) && bo.trang_thai.borrow().tab_hien().chia_doi => {
            bo.mo_trang_cai_dat();
        }
        Some(Dich::ThuMuc(d)) => {
            if vi_tri_ao::cua(&d).is_none() && d.is_dir() {
                ghi_da_go(&d.to_string_lossy());
            }
            bo.dieu_huong(|n| Some(n.di_toi(d)));
        }
        Some(Dich::Tep(t)) => {
            ghi_da_go(&t.to_string_lossy());
            if let (Some(cha), Some(ten)) = (t.parent(), t.file_name()) {
                let (cha, ten) = (cha.to_path_buf(), ten.to_string_lossy().into_owned());
                bo.dieu_huong(|n| Some(n.di_toi_chon(cha, ten)));
            }
        }
        Some(Dich::Lenh(exe, tham_so)) => chay_lenh(bo, &exe, &tham_so, &hien),
        Some(Dich::MoNgoai(ten)) => mo_bang_explorer(bo, &ten),
        None => {}
    }
    // Whether navigation succeeded or not, the address bar shows the open path again.
    // Dù đi được hay không, ô địa chỉ hiện lại đường dẫn đang mở.
    bo.khoi_phuc_dia_chi();
}

/// Runs a program in the open folder, in its own console window (like typing `cmd` in Explorer).
/// Chạy chương trình ở thư mục đang mở, cửa sổ console riêng (như gõ `cmd` ở Explorer).
fn chay_lenh(bo: &BoDieuKhien, exe: &Path, tham_so: &str, thu_muc: &Path) {
    use std::os::windows::process::CommandExt;
    const CREATE_NEW_CONSOLE: u32 = 0x10;
    let ten = exe.file_stem().map(|t| t.to_string_lossy().into_owned()).unwrap_or_default();
    if bang_tam::la_noi_bo() {
        println!("[dia_chi] lenh=«{ten}» (che do tu thu: khong chay)");
        return bo.bao(&loi::trf!("Test mode: “{ten}” was not run.", "Chế độ tự thử: không chạy «{ten}»."));
    }
    let o_that = vi_tri_ao::cua(thu_muc).is_none() && thu_muc.is_dir();
    let mut lenh = std::process::Command::new(exe);
    if o_that {
        lenh.current_dir(thu_muc);
        // Windows Terminal does not take the calling process's current directory.
        // Windows Terminal không lấy thư mục hiện tại của tiến trình gọi.
        if ten.eq_ignore_ascii_case("wt") && tham_so.is_empty() {
            lenh.arg("-d").arg(thu_muc);
        }
    }
    if !tham_so.is_empty() {
        lenh.raw_arg(tham_so);
    }
    lenh.creation_flags(CREATE_NEW_CONSOLE);
    if let Err(e) = lenh.spawn() {
        bo.bao(&loi::trf!("Couldn't run “{ten}”: {e}", "Không chạy được «{ten}»: {e}"));
    }
}

fn mo_bang_explorer(bo: &BoDieuKhien, ten: &str) {
    if bang_tam::la_noi_bo() {
        return bo.bao(loi::ngon_ngu::tr("Test mode: File Explorer was not opened.", "Chế độ tự thử: không mở File Explorer."));
    }
    let windir = std::env::var_os("WINDIR").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    if let Err(e) = std::process::Command::new(windir.join("explorer.exe")).arg(ten).spawn() {
        bo.bao(&loi::trf!("Couldn't open “{ten}”: {e}", "Không mở được «{ten}»: {e}"));
    }
}

fn dat_goi_y(bo: &BoDieuKhien, ds: Vec<String>) {
    let Some(ui) = bo.ui() else { return };
    let dh = ui.global::<DH>();
    let muc: Vec<MucDs> = ds.into_iter().map(|d| MucDs { ten: d.as_str().into(), duong: d.into(), bieu_tuong: 8, dam: false }).collect();
    let co = !muc.is_empty();
    MO_HINH_GOI_Y.with(|m| m.set_vec(muc));
    dh.set_goi_y_chon(-1);
    dh.set_hien_goi_y(co);
}

pub fn an_goi_y(bo: &BoDieuKhien) {
    LUOT_GOI_Y.with(|l| l.set(l.get() + 1));
    if let Some(ui) = bo.ui() {
        ui.global::<DH>().set_hien_goi_y(false);
        ui.global::<DH>().set_goi_y_chon(-1);
    }
}

/// The address bar text was just changed by the user typing: compute suggestions (reading folders in the background if needed).
/// Chữ ở ô địa chỉ vừa đổi do người dùng gõ: tính gợi ý (đọc thư mục ở nền nếu cần).
pub fn sua(bo: &Rc<BoDieuKhien>, go: &str) {
    let luot = LUOT_GOI_Y.with(|l| {
        l.set(l.get() + 1);
        l.get()
    });
    if go.trim().is_empty() {
        return dat_goi_y(bo, Vec::new());
    }
    let hien = thu_muc_hien(bo);
    let (cha, _) = tach_dia_chi(go);
    let goc = if cha.is_empty() {
        Some(hien.clone()).filter(|h| vi_tri_ao::cua(h).is_none())
    } else {
        match giai_duong(cha, Some(&hien)) {
            Some(Ok(d)) if vi_tri_ao::cua(&d).is_none() => Some(d),
            _ => None,
        }
    };
    let lich_su = da_go();
    let Some(goc) = goc else {
        return dat_goi_y(bo, chon_goi_y(go, &[], &lich_su, TOI_DA_GOI_Y));
    };
    let co_san = BO_NHO_CON.with(|b| b.borrow().as_ref().filter(|(d, _)| *d == goc).map(|(_, ds)| ds.clone()));
    if let Some(con) = co_san {
        return dat_goi_y(bo, chon_goi_y(go, &con, &lich_su, TOI_DA_GOI_Y));
    }
    // Suggestions from history show immediately; subfolders are added once read.
    // Gợi ý từ lịch sử hiện ngay, thư mục con thêm vào khi đọc xong.
    dat_goi_y(bo, chon_goi_y(go, &[], &lich_su, TOI_DA_GOI_Y));
    let go = go.to_string();
    std::thread::spawn(move || {
        let con: Vec<String> = thu_muc_con(&goc, TOI_DA_DS).into_iter().map(|(t, _)| t).collect();
        let _ = slint::invoke_from_event_loop(move || {
            BO_NHO_CON.with(|b| *b.borrow_mut() = Some((goc, con.clone())));
            if LUOT_GOI_Y.with(|l| l.get()) != luot {
                return;
            }
            let Some(bo) = crate::dieu_khien::bo_hien_tai() else { return };
            // The user left the address bar while reading: give up.
            // Người dùng đã rời ô địa chỉ trong lúc đọc: thôi.
            if bo.ui().is_some_and(|ui| ui.global::<DH>().get_dang_go_dia_chi()) {
                dat_goi_y(&bo, chon_goi_y(&go, &con, &lich_su, TOI_DA_GOI_Y));
            }
        });
    });
}

/// F4: open suggestions right away (typed paths, then subfolders of the open folder).
/// F4: mở gợi ý ngay (đường dẫn đã gõ, rồi thư mục con của thư mục đang mở).
pub fn mo_goi_y(bo: &Rc<BoDieuKhien>) {
    let hien = thu_muc_hien(bo);
    if vi_tri_ao::cua(&hien).is_some() {
        let ds = da_go();
        return dat_goi_y(bo, ds.into_iter().take(TOI_DA_GOI_Y).collect());
    }
    let mut go = vi_tri_ao::chu_thiet_bi(&hien).unwrap_or_else(|| hien.to_string_lossy().into_owned());
    if !go.ends_with('\\') {
        go.push('\\');
    }
    sua(bo, &go);
}

/// ↑ / ↓ in suggestions: change the selected item and put its path into the box (like Explorer).
/// ↑ / ↓ trong gợi ý: đổi mục chọn và đặt đường dẫn của nó vào ô (như Explorer).
pub fn doi_goi_y(ui: &crate::CuaSo, buoc: i32) {
    let dh = ui.global::<DH>();
    let n = MO_HINH_GOI_Y.with(|m| m.row_count()) as i32;
    if n == 0 {
        return;
    }
    let chon = match dh.get_goi_y_chon() {
        c if c < 0 && buoc < 0 => n - 1,
        c if c < 0 => 0,
        c => (c + buoc).rem_euclid(n),
    };
    dh.set_goi_y_chon(chon);
    if let Some(m) = MO_HINH_GOI_Y.with(|m| m.row_data(chon as usize)) {
        ui.global::<GD>().set_dia_chi(m.duong);
        dh.set_dem_cuoi(dh.get_dem_cuoi() + 1);
    }
}

/// Tab in suggestions: accept the selected item (or the first one), append `\` to keep typing inside it.
/// Tab trong gợi ý: nhận mục đang chọn (hoặc mục đầu), thêm `\` để gõ tiếp vào trong.
pub fn nhan_goi_y(bo: &Rc<BoDieuKhien>) -> bool {
    let Some(ui) = bo.ui() else { return false };
    let dh = ui.global::<DH>();
    let i = dh.get_goi_y_chon().max(0) as usize;
    let Some(m) = MO_HINH_GOI_Y.with(|m| m.row_data(i)) else { return false };
    let mut chu = m.duong.to_string();
    if !chu.ends_with('\\') {
        chu.push('\\');
    }
    ui.global::<GD>().set_dia_chi(chu.as_str().into());
    dh.set_dem_cuoi(dh.get_dem_cuoi() + 1);
    sua(bo, &chu);
    true
}

// ----- Address bar dropdowns -----
// ----- Bảng thả xuống của ô địa chỉ -----

/// Dropdown kind.
/// Kiểu bảng thả xuống.
// 0: subfolders (default of `mo_ds`).
// 0: thư mục con (mặc định của `mo_ds`).
pub const DS_GOC: i32 = 1;
pub const DS_AN: i32 = 2;

fn dat_ds(bo: &BoDieuKhien, ds: Vec<MucDs>, dang_tai: bool) {
    let Some(ui) = bo.ui() else { return };
    let dh = ui.global::<DH>();
    MO_HINH_DS.with(|m| m.set_vec(ds));
    dh.set_ds_dang_tai(dang_tai);
}

fn muc_ds(ten: &str, duong: &Path, bieu_tuong: i32, dam: bool) -> MucDs {
    MucDs { ten: ten.into(), duong: duong.to_string_lossy().as_ref().into(), bieu_tuong, dam }
}

/// Currently inside `duong` (or at it): the item is shown bold in the dropdown.
/// Đang ở trong `duong` (hoặc chính nó): mục được tô đậm trong bảng thả xuống.
fn nam_trong(hien: &Path, duong: &Path) -> bool {
    vi_tri_ao::cua(duong).is_none() && hien.starts_with(duong)
}

/// The arrow after a segment (subfolders), the leading arrow (roots) or the "…" segment (hidden segments).
/// Mũi tên sau một mảnh (thư mục con), mũi tên đầu (các gốc) hay mảnh "…" (mảnh ẩn).
pub fn mo_ds(bo: &Rc<BoDieuKhien>, duong: &str, kieu: i32) {
    let luot = LUOT_DS.with(|l| {
        l.set(l.get() + 1);
        l.get()
    });
    let Some(ui) = bo.ui() else { return };
    let hien = thu_muc_hien(bo);
    let duong = PathBuf::from(duong);
    ui.global::<DH>().set_hien_ds(true);
    match kieu {
        DS_GOC => {
            let ds = ui.global::<GD>().get_loi_tat().iter().map(|l| muc_ds(&l.ten, Path::new(l.duong_dan.as_str()), l.bieu_tuong, false)).collect();
            dat_ds(bo, ds, false);
        }
        DS_AN if vi_tri_ao::la_thiet_bi(&duong) => {
            let ds = crate::dieu_khien::manh_thiet_bi(&duong).iter().enumerate().rev().map(|(i, m)| muc_ds(&m.ten, Path::new(m.duong_dan.as_str()), [9, 13].get(i).copied().unwrap_or(8), false)).collect();
            dat_ds(bo, ds, false);
        }
        DS_AN => {
            let mut ds: Vec<MucDs> = duong
                .ancestors()
                .map(|a| {
                    let ten = a.file_name().map(|t| t.to_string_lossy().into_owned()).unwrap_or_else(|| a.to_string_lossy().trim_end_matches('\\').to_string());
                    muc_ds(&ten, a, if a.parent().is_none() { 5 } else { 8 }, false)
                })
                .collect();
            if duong.to_str().is_some_and(|s| s.as_bytes().get(1) == Some(&b':')) {
                ds.push(muc_ds(ViTriAo::MayNay.ten(), &ViTriAo::MayNay.duong(), 9, false));
            }
            dat_ds(bo, ds, false);
        }
        _ => match vi_tri_ao::cua(&duong) {
            Some(ViTriAo::MayNay) => {
                let ds = he_thong::o_dia(!bang_tam::la_noi_bo())
                    .iter()
                    .chain(&crate::thiet_bi::loi_tat())
                    .map(|o| muc_ds(&o.ten, &o.duong_dan, o.bieu_tuong as i32, nam_trong(&hien, &o.duong_dan)))
                    .collect();
                dat_ds(bo, ds, false);
            }
            Some(_) => {
                let ds = ui.global::<GD>().get_loi_tat().iter().map(|l| muc_ds(&l.ten, Path::new(l.duong_dan.as_str()), l.bieu_tuong, false)).collect();
                dat_ds(bo, ds, false);
            }
            None => {
                dat_ds(bo, Vec::new(), true);
                std::thread::spawn(move || {
                    let con = thu_muc_con(&duong, TOI_DA_DS);
                    let _ = slint::invoke_from_event_loop(move || {
                        if LUOT_DS.with(|l| l.get()) != luot {
                            return;
                        }
                        let ds = con.iter().map(|(t, d)| muc_ds(t, d, 8, nam_trong(&hien, d))).collect();
                        if let Some(bo) = crate::dieu_khien::bo_hien_tai() {
                            dat_ds(&bo, ds, false);
                        }
                    });
                });
            }
        },
    }
}

/// Clicking a dropdown item: navigate there (or open a background tab on middle click).
/// Bấm một mục của bảng thả xuống: đi tới (hoặc mở tab nền khi bấm nút giữa).
pub fn chon_ds(bo: &Rc<BoDieuKhien>, duong: &str, tab_moi: bool) {
    LUOT_DS.with(|l| l.set(l.get() + 1));
    if let Some(ui) = bo.ui() {
        if !tab_moi {
            ui.global::<DH>().set_hien_ds(false);
        }
    }
    let d = PathBuf::from(duong);
    if tab_moi {
        crate::dieu_huong::mo_tab_nen(bo, d);
    } else {
        bo.dieu_huong(|n| Some(n.di_toi(d)));
    }
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn mo_rong_bien_nhu_cmd() {
        let lay = |t: &str| match t.to_ascii_uppercase().as_str() {
            "APPDATA" => Some(r"C:\U\a\AppData\Roaming".to_string()),
            "X" => Some("1".to_string()),
            _ => None,
        };
        assert_eq!(mo_rong_bien(r"%AppData%\Mozilla", lay), r"C:\U\a\AppData\Roaming\Mozilla");
        assert_eq!(mo_rong_bien("%X%%X%-%KHONG%-100%", lay), "11-%KHONG%-100%");
        assert_eq!(mo_rong_bien("%%", lay), "%%");
        assert_eq!(mo_rong_bien("khong co", lay), "khong co");
    }

    #[test]
    fn tach_ten_shell() {
        assert_eq!(tach_shell("shell:downloads"), Some(("downloads", "")));
        assert_eq!(tach_shell(r"Shell:AppData\Microsoft\Windows"), Some(("AppData", r"Microsoft\Windows")));
        assert_eq!(tach_shell("shell:"), None);
        assert_eq!(tach_shell(r"C:\shell:"), None);
        assert_eq!(ten_chuan("Local AppData"), "Local AppData");
        assert_eq!(ten_chuan("localappdata"), "Local AppData");
        assert_eq!(ten_chuan("Downloads"), "Downloads");
    }

    #[test]
    fn giai_ten_shell_that() {
        // Only reads the Known Folder path, writes nothing.
        // Chỉ đọc đường dẫn của Known Folder, không ghi gì.
        let tai_ve = duong_shell("downloads").expect("shell:downloads");
        assert!(tai_ve.is_absolute());
        let appdata = duong_shell("appdata").expect("shell:appdata");
        assert_eq!(Some(appdata.clone()), std::env::var_os("APPDATA").map(PathBuf::from));
        assert!(duong_shell("startup").expect("shell:startup").ends_with("Startup"));
        assert!(duong_shell("sendto").expect("shell:sendto").ends_with("SendTo"));
        assert!(duong_shell("recent").expect("shell:recent").ends_with("Recent"));
        assert!(duong_shell("Local AppData").is_some());
        assert!(duong_shell("khong_co_ten_nay").is_none());
        // Virtual folder: no path, let File Explorer open it.
        // Thư mục ảo: không có đường dẫn, để File Explorer mở.
        assert!(duong_shell("RecycleBinFolder").is_none());
        assert_eq!(giai_duong(r"shell:AppData\x", None), Some(Ok(appdata.join("x"))));
        // The Recycle Bin is the app's own page; other virtual folders (Control Panel) are not.
        // Thùng rác là trang riêng của ứng dụng; các thư mục ảo khác (Control Panel) thì không.
        assert_eq!(giai_duong("shell:RecycleBinFolder", None), Some(Ok(loi::ViTriAo::ThungRac.duong())));
        assert!(matches!(giai_duong("shell:ControlPanelFolder", None), Some(Err(_))));
    }

    #[test]
    fn giai_duong_go() {
        let hien = Path::new(r"C:\goc\con");
        assert_eq!(giai_duong(r"..\khac", Some(hien)), Some(Ok(PathBuf::from(r"C:\goc\khac"))));
        assert_eq!(giai_duong(r"\\may\chia se\a", Some(hien)), Some(Ok(PathBuf::from(r"\\may\chia se\a"))));
        assert_eq!(giai_duong("\"C:/a/b/\"", None), Some(Ok(PathBuf::from(r"C:\a\b"))));
        assert_eq!(giai_duong("Máy này", None), Some(Ok(ViTriAo::MayNay.duong())));
        assert_eq!(giai_duong("con", Some(&ViTriAo::TrangChu.duong())), None);
        let windir = std::env::var("WINDIR").unwrap();
        assert_eq!(giai_duong(r"%windir%\System32", None), Some(Ok(PathBuf::from(windir).join("System32"))));
    }

    #[test]
    fn nhan_dien_lenh_khong_chay() {
        let co = |p: &Path| {
            let s = p.to_string_lossy().to_lowercase();
            s == r"c:\w\system32\cmd.exe" || s == r"c:\pf\wt\wt.exe" || s == r"c:\w\system32\windowspowershell\v1.0\powershell.exe"
        };
        let path = r"C:\W\System32;C:\W\System32\WindowsPowerShell\v1.0;;C:\PF\wt";
        let ext = ".COM;.EXE;.BAT;.CMD";
        assert_eq!(tim_lenh_trong("cmd", path, ext, co), Some((PathBuf::from(r"C:\W\System32\cmd.exe"), String::new())));
        assert_eq!(tim_lenh_trong("CMD.exe /k dir", path, ext, co), Some((PathBuf::from(r"C:\W\System32\CMD.exe"), "/k dir".into())));
        assert_eq!(tim_lenh_trong("powershell -NoExit", path, ext, co).map(|(_, t)| t), Some("-NoExit".into()));
        assert!(tim_lenh_trong("wt", path, ext, co).is_some());
        assert_eq!(tim_lenh_trong("khong_co", path, ext, co), None);
        assert_eq!(tim_lenh_trong(r"C:\W\System32\cmd", path, ext, co), None);
        assert_eq!(tim_lenh_trong("", path, ext, co), None);
        // The machine's real PATH: cmd is always in System32. Only finds, does not run.
        // PATH thật của máy: cmd luôn có trong System32. Chỉ tìm, không chạy.
        let (exe, _) = tim_lenh("cmd").expect("cmd trên PATH");
        assert!(exe.to_string_lossy().to_lowercase().ends_with("cmd.exe"));
    }

    #[test]
    fn goi_y_khi_go() {
        assert_eq!(tach_dia_chi(r"C:\Users\ab"), (r"C:\Users\", "ab"));
        assert_eq!(tach_dia_chi("abc"), ("", "abc"));
        let con: Vec<String> = ["Tài liệu", "tải về", "Ảnh", "Tập tin"].iter().map(|s| s.to_string()).collect();
        let da_go = vec![r"C:\goc\Tạm".to_string(), r"D:\khac".to_string()];
        assert_eq!(chon_goi_y(r"C:\goc\t", &con, &da_go, 10), vec![r"C:\goc\Tạm", r"C:\goc\Tài liệu", r"C:\goc\tải về", r"C:\goc\Tập tin"]);
        assert_eq!(chon_goi_y(r"C:\goc\", &con, &[], 2).len(), 2);
        // Ignores diacritics: typing "anh" yields "Ảnh".
        // Không phân biệt dấu: gõ "anh" ra "Ảnh".
        assert_eq!(chon_goi_y(r"C:\goc\anh", &con, &[], 10), vec![r"C:\goc\Ảnh"]);
        assert_eq!(chon_goi_y(r"C:\goc\x", &con, &da_go, 10), Vec::<String>::new());
        // Text that exactly matches a suggestion does not suggest itself again.
        // Chữ gõ trùng hẳn một gợi ý thì không gợi ý lại chính nó.
        assert_eq!(chon_goi_y(r"D:\khac", &[], &da_go, 10), Vec::<String>::new());
        let mut ds = vec!["a".to_string(), "B".to_string()];
        nho_da_go(&mut ds, "b", 2);
        assert_eq!(ds, vec!["b", "a"]);
    }

    #[test]
    fn doc_thu_muc_con_khong_an() {
        let goc = std::env::temp_dir().join(format!("qlt_dia_chi_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&goc);
        for t in ["b", "A", "c"] {
            std::fs::create_dir_all(goc.join(t)).unwrap();
        }
        std::fs::write(goc.join("tep.txt"), b"x").unwrap();
        let ds: Vec<String> = thu_muc_con(&goc, 100).into_iter().map(|(t, _)| t).collect();
        assert_eq!(ds, vec!["A", "b", "c"]);
        assert_eq!(giai("c", Some(&goc)), Some(Dich::ThuMuc(goc.join("c"))));
        assert_eq!(giai("tep.txt", Some(&goc)), Some(Dich::Tep(goc.join("tep.txt"))));
        let _ = std::fs::remove_dir_all(&goc);
    }
}
