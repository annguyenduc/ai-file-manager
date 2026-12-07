//! A command of a CLI card (install, sign in, update) run in the background: one child process
//! with no console window, inside a Job object (stopping it, or closing the app, kills the whole
//! tree), stdin / stdout / stderr on pipes. Every line it prints is handed to the caller, cleaned
//! of terminal control codes, so the app can show it in the card instead of opening a terminal
//! window; a line can be written to its stdin (a pasted sign-in code).
//!
//! Một lệnh của thẻ CLI (cài, đăng nhập, cập nhật) chạy ngầm: một tiến trình con không có cửa sổ
//! dòng lệnh, nằm trong Job object (dừng nó, hay đóng ứng dụng, là cả cây tiến trình chết theo),
//! stdin / stdout / stderr nối ống. Mỗi dòng nó in ra được đưa cho nơi gọi, đã bỏ mã điều khiển
//! terminal, để ứng dụng hiện ngay trong thẻ thay vì mở cửa sổ dòng lệnh; có thể ghi một dòng vào
//! stdin của nó (mã đăng nhập dán vào).

use crate::phien::{chay_tiep, Job, TayDung};
use std::ffi::OsString;
use std::io::{Read, Write};
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::Arc;
use std::time::Duration;
use windows_sys::Win32::Foundation::HANDLE;
use windows_sys::Win32::System::Threading::{CREATE_NO_WINDOW, CREATE_SUSPENDED};

/// A printed line longer than this is cut (progress output without line ends).
/// Một dòng in ra dài hơn mức này thì bị cắt (đầu ra tiến độ không xuống dòng).
const TRAN_DONG: usize = 16 * 1024;

/// What a background command reports (from its own threads).
/// Tin một lệnh chạy ngầm gửi lên (từ các luồng của nó).
#[derive(Debug, Clone, PartialEq)]
pub enum BaoViec {
    /// One printed line (stdout or stderr), already cleaned.
    /// Một dòng in ra (stdout hoặc stderr), đã làm sạch.
    Dong(String),
    /// The text of a line that has not ended yet (a prompt waiting for an answer, a progress
    /// line), on pipe `ong` (0 stdout, 1 stderr). It replaces the previous one of that pipe;
    /// empty: that line has ended and came as a [`BaoViec::Dong`].
    /// Chữ của một dòng chưa kết thúc (câu hỏi đang chờ trả lời, dòng tiến độ), trên ống `ong`
    /// (0 stdout, 1 stderr). Nó thay cho tin trước đó của ống ấy; rỗng: dòng đó đã kết thúc và
    /// đã tới dưới dạng [`BaoViec::Dong`].
    DoDang { ong: u8, chu: String },
    /// The process ended and every line was read. `da_dung`: the user stopped it.
    /// Tiến trình đã thoát và mọi dòng đã đọc xong. `da_dung`: do người dùng dừng.
    Thoat { ma: Option<i32>, da_dung: bool },
}

pub type NhanViec = Arc<dyn Fn(BaoViec) + Send + Sync>;

/// A background command that is running (or has just ended).
/// Một lệnh chạy ngầm đang chạy (hoặc vừa xong).
pub struct ViecNgam {
    ghi: Option<Sender<String>>,
    tay: TayDung,
    song: Arc<AtomicBool>,
}

/// Removes terminal control codes (colours, cursor moves, window titles) and keeps what a
/// carriage return left visible: the text after the last `\r` (the `\r` of a Windows line end is
/// not one of those).
/// Bỏ mã điều khiển terminal (màu, di chuyển con trỏ, tiêu đề cửa sổ) và giữ phần mà dấu về đầu
/// dòng để lại trên màn hình: chữ sau `\r` cuối cùng (`\r` của dấu xuống dòng kiểu Windows thì
/// không tính).
pub fn lam_sach(dong: &str) -> String {
    let dong = dong.trim_end_matches(['\r', '\n']);
    let mut ra = String::with_capacity(dong.len());
    let mut ky = dong.chars().peekable();
    while let Some(c) = ky.next() {
        match c {
            '\u{1b}' => match ky.next() {
                // CSI: parameters, then one final byte in @..~.
                // CSI: các tham số, rồi một byte kết thúc trong khoảng @..~.
                Some('[') => {
                    for k in ky.by_ref() {
                        if ('@'..='~').contains(&k) {
                            break;
                        }
                    }
                }
                // OSC: up to BEL or ESC \.
                // OSC: tới BEL hoặc ESC \.
                Some(']') => {
                    while let Some(k) = ky.next() {
                        if k == '\u{7}' || (k == '\u{1b}' && ky.peek() == Some(&'\\')) {
                            if k == '\u{1b}' {
                                ky.next();
                            }
                            break;
                        }
                    }
                }
                _ => {}
            },
            '\r' => ra.clear(),
            '\u{8}' => {
                ra.pop();
            }
            k if k.is_control() && k != '\t' => {}
            k => ra.push(k),
        }
    }
    ra.trim_end().to_string()
}

/// The first web address in a line (sign-in pages are printed as plain links).
/// Địa chỉ web đầu tiên trong một dòng (trang đăng nhập được in ra dạng liên kết thường).
pub fn lien_ket_trong(dong: &str) -> Option<&str> {
    let dau = dong.find("https://").or_else(|| dong.find("http://"))?;
    let sau = &dong[dau..];
    let het = sau.find(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '<' | '>' | ')' | ']')).unwrap_or(sau.len());
    let lk = sau[..het].trim_end_matches(['.', ',', ';']);
    (lk.len() > "https://".len()).then_some(lk)
}

impl BaoViec {
    fn voi_ong(self, so: u8) -> BaoViec {
        match self {
            BaoViec::DoDang { chu, .. } => BaoViec::DoDang { ong: so, chu },
            khac => khac,
        }
    }
}

/// Cuts what one pipe delivers into lines. Each chunk is handed over as soon as it is read: its
/// complete lines as [`BaoViec::Dong`], and what follows the last line end as
/// [`BaoViec::DoDang`], so a prompt printed without a line end is seen while the command waits.
/// Cắt những gì một ống đưa tới thành từng dòng. Mỗi khối được chuyển đi ngay khi đọc xong: các
/// dòng trọn vẹn thành [`BaoViec::Dong`], phần đứng sau dấu xuống dòng cuối thành
/// [`BaoViec::DoDang`], nhờ đó câu hỏi in ra không xuống dòng vẫn được thấy trong lúc lệnh chờ.
#[derive(Default)]
struct TachDong {
    dem: Vec<u8>,
    /// The line being collected went over `TRAN_DONG`: the rest of it is dropped.
    /// Dòng đang gom đã vượt `TRAN_DONG`: phần còn lại của nó bị bỏ.
    qua: bool,
    /// A `DoDang` with text was sent for the line being collected.
    /// Đã gửi một `DoDang` có chữ cho dòng đang gom.
    da_bao_do: bool,
}

impl TachDong {
    fn nhan(&mut self, khoi: &[u8], mut bao: impl FnMut(BaoViec)) {
        let mut con = khoi;
        while let Some(i) = con.iter().position(|&b| b == b'\n') {
            self.gom(&con[..i]);
            self.xong_dong(&mut bao);
            con = &con[i + 1..];
        }
        self.gom(con);
        let chu = self.chu();
        if !chu.is_empty() || self.da_bao_do {
            self.da_bao_do = !chu.is_empty();
            bao(BaoViec::DoDang { ong: 0, chu });
        }
    }

    /// The pipe closed: what is left is a last line without a line end.
    /// Ống đã đóng: phần còn lại là dòng cuối không có dấu xuống dòng.
    fn het(&mut self, mut bao: impl FnMut(BaoViec)) {
        if !self.dem.is_empty() || self.qua || self.da_bao_do {
            self.xong_dong(&mut bao);
        }
    }

    fn gom(&mut self, phan: &[u8]) {
        if self.qua || self.dem.len() + phan.len() > TRAN_DONG {
            self.qua = true;
            self.dem.clear();
        } else {
            self.dem.extend_from_slice(phan);
        }
    }

    fn chu(&self) -> String {
        if self.qua {
            "…".to_string()
        } else {
            lam_sach(&String::from_utf8_lossy(&self.dem))
        }
    }

    fn xong_dong(&mut self, bao: &mut impl FnMut(BaoViec)) {
        let chu = self.chu();
        if self.da_bao_do {
            bao(BaoViec::DoDang { ong: 0, chu: String::new() });
        }
        if !chu.trim().is_empty() {
            bao(BaoViec::Dong(chu));
        }
        self.dem.clear();
        self.qua = false;
        self.da_bao_do = false;
    }
}

impl ViecNgam {
    /// Starts `exe` hidden in `thu_muc`. Every message goes through `bao`, called from
    /// background threads; the last one is always [`BaoViec::Thoat`].
    /// Mở `exe` ẩn trong `thu_muc`. Mọi tin đi qua `bao`, gọi từ luồng nền; tin cuối cùng luôn là
    /// [`BaoViec::Thoat`].
    pub fn mo(exe: &Path, doi_so: &[OsString], thu_muc: &Path, bao: NhanViec) -> std::io::Result<ViecNgam> {
        let mut lenh = Command::new(exe);
        lenh.args(doi_so).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).creation_flags(CREATE_NO_WINDOW | CREATE_SUSPENDED);
        if thu_muc.is_dir() {
            lenh.current_dir(thu_muc);
        }
        let mut con = lenh.spawn()?;
        let job = Job::moi().map(Arc::new).filter(|j| j.gan(con.as_raw_handle() as HANDLE));
        chay_tiep(con.id());
        let da_dung = Arc::new(AtomicBool::new(false));
        let song = Arc::new(AtomicBool::new(true));
        let tay = TayDung::moi(job, con.id(), da_dung);

        let (xong_gui, xong_nhan) = channel::<()>();
        let doc = |so: u8, ong: Option<Box<dyn Read + Send>>| {
            let (bao, xong) = (bao.clone(), xong_gui.clone());
            let _ = std::thread::Builder::new().name("viec_doc".into()).spawn(move || {
                if let Some(mut ong) = ong {
                    let mut tach = TachDong::default();
                    let mut khoi = [0u8; 4096];
                    loop {
                        match ong.read(&mut khoi) {
                            Ok(0) => break,
                            Ok(n) => tach.nhan(&khoi[..n], |b| bao(b.voi_ong(so))),
                            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                            Err(_) => break,
                        }
                    }
                    tach.het(|b| bao(b.voi_ong(so)));
                }
                let _ = xong.send(());
            });
        };
        doc(0, con.stdout.take().map(|o| Box::new(o) as Box<dyn Read + Send>));
        doc(1, con.stderr.take().map(|o| Box::new(o) as Box<dyn Read + Send>));
        drop(xong_gui);

        let (ghi, nhan_ghi) = channel::<String>();
        if let Some(mut stdin) = con.stdin.take() {
            let _ = std::thread::Builder::new().name("viec_ghi".into()).spawn(move || {
                for dong in nhan_ghi {
                    if stdin.write_all(dong.as_bytes()).and_then(|_| stdin.flush()).is_err() {
                        break;
                    }
                }
            });
        }
        {
            let (song, tay) = (song.clone(), tay.clone());
            let _ = std::thread::Builder::new().name("viec_cho".into()).spawn(move || {
                let ma = con.wait().ok().and_then(|t| t.code());
                song.store(false, Ordering::SeqCst);
                // A grandchild may still hold the pipes: wait a little, then report anyway.
                // Tiến trình cháu có thể còn giữ ống: chờ một chút rồi vẫn báo.
                for _ in 0..2 {
                    if xong_nhan.recv_timeout(Duration::from_secs(3)).is_err() {
                        break;
                    }
                }
                bao(BaoViec::Thoat { ma, da_dung: tay.da_dung() });
            });
        }
        Ok(ViecNgam { ghi: Some(ghi), tay, song })
    }

    /// Writes one line to the command's stdin; false when it is no longer running.
    /// Ghi một dòng vào stdin của lệnh; false khi nó không còn chạy.
    pub fn gui_dong(&self, dong: &str) -> bool {
        self.con_song() && self.ghi.as_ref().is_some_and(|g| g.send(format!("{dong}\n")).is_ok())
    }

    pub fn con_song(&self) -> bool {
        self.song.load(Ordering::SeqCst)
    }

    /// Stops the command and everything it started.
    /// Dừng lệnh và mọi thứ nó đã mở.
    pub fn dung(&self) {
        if self.con_song() {
            self.tay.dung();
        }
    }
}

impl Drop for ViecNgam {
    fn drop(&mut self) {
        self.ghi.take();
        self.dung();
    }
}

#[cfg(test)]
mod kiem_thu {
    use super::*;
    use std::sync::Mutex;

    #[test]
    fn lam_sach_bo_ma_dieu_khien() {
        assert_eq!(lam_sach("\u{1b}[32mXong\u{1b}[0m  "), "Xong");
        assert_eq!(lam_sach("10%\r50%\r100%"), "100%");
        assert_eq!(lam_sach("một dòng\r\n"), "một dòng");
        assert_eq!(lam_sach("\u{1b}]0;tiêu đề\u{7}Đăng nhập"), "Đăng nhập");
        assert_eq!(lam_sach("ab\u{8}c\u{0}"), "ac");
        assert_eq!(lam_sach("\u{1b}[2K\u{1b}[1G"), "");
    }

    #[test]
    fn tim_lien_ket() {
        assert_eq!(lien_ket_trong("visit: https://vi-du.invalid/a?b=1&c=2."), Some("https://vi-du.invalid/a?b=1&c=2"));
        assert_eq!(lien_ket_trong("(http://localhost:1234/x) rồi"), Some("http://localhost:1234/x"));
        assert_eq!(lien_ket_trong("không có gì"), None);
        assert_eq!(lien_ket_trong("https://"), None);
    }

    #[test]
    fn tach_dong_bao_ca_dong_do_dang() {
        let mut t = TachDong::default();
        let mut ra = Vec::new();
        t.nhan(b"mot\r\nhai\nMa: ", |b| ra.push(b));
        t.nhan(b"> ", |b| ra.push(b));
        t.nhan(b"\nxong", |b| ra.push(b));
        t.het(|b| ra.push(b));
        let do_dang = |c: &str| BaoViec::DoDang { ong: 0, chu: c.to_string() };
        let dong = |c: &str| BaoViec::Dong(c.to_string());
        assert_eq!(ra, vec![dong("mot"), dong("hai"), do_dang("Ma:"), do_dang("Ma: >"), do_dang(""), dong("Ma: >"), do_dang("xong"), do_dang(""), dong("xong")]);
        // A line with no end in sight is cut, and the next line is whole again.
        // Một dòng mãi không kết thúc thì bị cắt, và dòng kế tiếp lại nguyên vẹn.
        let mut ra = Vec::new();
        t.nhan(&vec![b'x'; TRAN_DONG + 1], |b| ra.push(b));
        t.nhan(b"yy\nsau\n", |b| ra.push(b));
        assert_eq!(ra, vec![do_dang("…"), do_dang(""), dong("…"), dong("sau")]);
    }

    fn chay(doi_so: &[&str], vao: Option<&str>) -> (Vec<String>, Option<i32>, bool) {
        let tin = Arc::new(Mutex::new(Vec::new()));
        let (gui, nhan) = channel();
        let gui = Mutex::new(gui);
        let t = tin.clone();
        let goc = std::env::var_os("SystemRoot").map(std::path::PathBuf::from).unwrap_or_else(|| "C:\\Windows".into());
        let v = ViecNgam::mo(
            &goc.join("System32").join("cmd.exe"),
            &doi_so.iter().map(OsString::from).collect::<Vec<_>>(),
            &std::env::temp_dir(),
            Arc::new(move |b| match b {
                BaoViec::Dong(d) => t.lock().unwrap().push(d),
                BaoViec::DoDang { .. } => {}
                BaoViec::Thoat { ma, da_dung } => {
                    let _ = gui.lock().unwrap().send((ma, da_dung));
                }
            }),
        )
        .expect("mở cmd.exe");
        if let Some(vao) = vao {
            assert!(v.gui_dong(vao));
        }
        let (ma, da_dung) = match nhan.recv_timeout(Duration::from_secs(2)) {
            Ok(x) => x,
            Err(_) => {
                v.dung();
                nhan.recv_timeout(Duration::from_secs(20)).expect("lệnh phải thoát sau khi dừng")
            }
        };
        let ds = tin.lock().unwrap().clone();
        (ds, ma, da_dung)
    }

    #[test]
    fn doc_dong_va_ma_thoat() {
        let (ds, ma, da_dung) = chay(&["/d", "/c", "echo mot& echo hai 1>&2& exit /b 7"], None);
        assert!(ds.iter().any(|d| d == "mot") && ds.iter().any(|d| d == "hai"), "{ds:?}");
        assert_eq!((ma, da_dung), (Some(7), false));
    }

    #[test]
    fn ghi_stdin_roi_dung() {
        // `set /p` reads the line sent to stdin; `ping` then keeps running until the command is stopped.
        // `set /p` đọc dòng gửi vào stdin; `ping` sau đó chạy mãi tới khi lệnh bị dừng.
        let (ds, _, da_dung) = chay(&["/d", "/v:on", "/c", "set /p x=& echo nhan:!x!& ping -n 60 127.0.0.1 >nul"], Some("ma-123"));
        assert!(ds.iter().any(|d| d == "nhan:ma-123"), "{ds:?}");
        assert!(da_dung);
    }
}
