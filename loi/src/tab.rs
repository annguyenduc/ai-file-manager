//! Whole-app state: several tabs, each tab with two panes (the second pane is only
//! shown when split view is on). Each pane has its own directory and history.
//! Trạng thái cả ứng dụng: nhiều tab, mỗi tab hai ngăn (ngăn thứ hai chỉ
//! hiện khi bật chia đôi). Mỗi ngăn có thư mục và lịch sử riêng.

use crate::dinh_dang;
use crate::liet_ke::{KetQuaLietKe, LoTim, YeuCauLietKe};
use crate::ngan::Ngan;
use crate::ngon_ngu::tr;
use crate::vi_tri_ao::ViTriAo;
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub struct Tab {
    pub ngan: [Ngan; 2],
    pub chia_doi: bool,
    /// Active pane: 0 is left, 1 is right.
    /// Ngăn đang hoạt động: 0 là trái, 1 là phải.
    pub hoat_dong: usize,
}

impl Tab {
    /// Whether the tab shows the Settings page (the hidden right pane does not count).
    /// Tab có đang hiện trang Cài đặt không (ngăn phải đang ẩn thì không tính).
    pub fn la_cai_dat(&self) -> bool {
        let la = |n: &Ngan| n.vi_tri_ao() == Some(ViTriAo::CaiDat);
        la(&self.ngan[0]) || (self.chia_doi && la(&self.ngan[1]))
    }
    pub fn ngan_hd(&self) -> &Ngan {
        &self.ngan[self.hoat_dong]
    }
    pub fn ngan_hd_mut(&mut self) -> &mut Ngan {
        &mut self.ngan[self.hoat_dong]
    }
    /// The other pane (target of "move to the other pane").
    /// Ngăn bên kia (đích của "chuyển sang ngăn bên kia").
    pub fn ngan_kia(&self) -> &Ngan {
        &self.ngan[1 - self.hoat_dong]
    }
    /// Tab title: name of the left pane's directory.
    /// Tên tab: tên thư mục của ngăn trái.
    pub fn tieu_de(&self) -> String {
        self.ngan[0].tieu_de()
    }
}

#[derive(Debug)]
pub struct TrangThai {
    tab: Vec<Tab>,
    hien: usize,
    ma_ke: u64,
}

impl TrangThai {
    /// Open the app with one tab at `thu_muc`. Also returns the first listing request.
    /// Mở ứng dụng với một tab ở `thu_muc`. Trả kèm yêu cầu liệt kê đầu tiên.
    pub fn moi(thu_muc: PathBuf) -> (Self, YeuCauLietKe) {
        let mut trang_thai = TrangThai { tab: Vec::new(), hien: 0, ma_ke: 1 };
        let yeu_cau = trang_thai.them_tab(thu_muc);
        (trang_thai, yeu_cau)
    }

    fn ma_moi(&mut self) -> u64 {
        self.ma_ke += 1;
        self.ma_ke
    }

    // ----- Tab -----

    pub fn so_tab(&self) -> usize {
        self.tab.len()
    }
    pub fn vi_tri_tab(&self) -> usize {
        self.hien
    }
    pub fn cac_tab(&self) -> &[Tab] {
        &self.tab
    }
    pub fn tab_hien(&self) -> &Tab {
        &self.tab[self.hien]
    }
    pub fn tab_hien_mut(&mut self) -> &mut Tab {
        &mut self.tab[self.hien]
    }
    /// Active pane of the current tab.
    /// Ngăn đang hoạt động của tab đang hiện.
    pub fn ngan_hd(&self) -> &Ngan {
        self.tab_hien().ngan_hd()
    }
    pub fn ngan_hd_mut(&mut self) -> &mut Ngan {
        self.tab_hien_mut().ngan_hd_mut()
    }

    /// Add a new tab at the end and switch to it.
    /// Thêm tab mới ở cuối và chuyển sang nó.
    pub fn them_tab(&mut self, thu_muc: PathBuf) -> YeuCauLietKe {
        let trai = Ngan::moi(self.ma_moi(), thu_muc.clone());
        let phai = Ngan::moi(self.ma_moi(), thu_muc);
        self.tab.push(Tab { ngan: [trai, phai], chia_doi: false, hoat_dong: 0 });
        self.hien = self.tab.len() - 1;
        self.tab_hien_mut().ngan[0].tai_lai()
    }

    /// Close a tab. Returns `false` if it is the last tab (not closed; the
    /// caller decides whether to close the window).
    /// Đóng một tab. Trả `false` nếu đó là tab cuối cùng (không đóng; bên
    /// gọi quyết định có đóng cửa sổ không).
    pub fn dong_tab(&mut self, vi_tri: usize) -> bool {
        if self.tab.len() <= 1 || vi_tri >= self.tab.len() {
            return false;
        }
        self.tab.remove(vi_tri);
        if self.hien > vi_tri || self.hien >= self.tab.len() {
            self.hien -= 1;
        }
        true
    }

    pub fn chon_tab(&mut self, vi_tri: usize) {
        if vi_tri < self.tab.len() {
            self.hien = vi_tri;
        }
    }

    /// The tab and pane already showing `thu_muc`: the current tab first (active pane first), then
    /// the others in order. A pane showing search results doesn't count, nor does a hidden second pane.
    /// Tab và ngăn đang mở sẵn `thu_muc`: tab đang xem trước (ngăn hoạt động trước), rồi tới các tab
    /// khác theo thứ tự. Ngăn đang hiện kết quả tìm thì không tính, ngăn thứ hai đang ẩn cũng vậy.
    pub fn tim_tab_dang_mo(&self, thu_muc: &Path) -> Option<(usize, usize)> {
        let can = khoa_thu_muc(thu_muc);
        let o_tab = |i: usize| {
            let tab = &self.tab[i];
            [tab.hoat_dong, 1 - tab.hoat_dong]
                .into_iter()
                .find(|&so| (so == 0 || tab.chia_doi) && !tab.ngan[so].dang_o_tim() && khoa_thu_muc(tab.ngan[so].duong_dan()) == can)
                .map(|so| (i, so))
        };
        o_tab(self.hien).or_else(|| (0..self.tab.len()).filter(|i| *i != self.hien).find_map(o_tab))
    }

    /// Switch to a pane found by [`Self::tim_tab_dang_mo`], optionally selecting the entry `chon`.
    /// Returns the silent refresh to run (the folder of a background tab is not watched).
    /// Chuyển tới ngăn mà [`Self::tim_tab_dang_mo`] tìm thấy, kèm chọn mục `chon` nếu có. Trả về lần
    /// làm mới ngầm cần chạy (thư mục của tab nền không được theo dõi).
    pub fn toi_tab_dang_mo(&mut self, (vi_tri, so): (usize, usize), chon: Option<String>) -> Option<YeuCauLietKe> {
        self.chon_tab(vi_tri);
        self.kich_hoat_ngan(so);
        let ngan = self.ngan_hd_mut();
        if let Some(ten) = chon {
            ngan.chon_khi_tai_xong(ten);
        }
        ngan.lam_moi_ngam()
    }

    /// Add a new tab at the end but stay on the current tab (middle-click on a directory).
    /// Thêm tab mới ở cuối nhưng vẫn ở tab đang xem (bấm chuột giữa vào thư mục).
    pub fn them_tab_nen(&mut self, thu_muc: PathBuf) -> YeuCauLietKe {
        let hien = self.hien;
        let yeu_cau = self.them_tab(thu_muc);
        self.hien = hien;
        yeu_cau
    }

    /// Ctrl+Tab (`buoc` 1) / Ctrl+Shift+Tab (`buoc` -1): go to the next tab, wrapping around.
    /// Ctrl+Tab (`buoc` 1) / Ctrl+Shift+Tab (`buoc` -1): sang tab kế, vòng lại đầu.
    pub fn ke_tab(&mut self, buoc: isize) {
        let n = self.tab.len() as isize;
        if n > 0 {
            self.hien = (self.hien as isize + buoc).rem_euclid(n) as usize;
        }
    }

    /// Ctrl+1…8: tab number `so` (counting from 1), nothing if absent; Ctrl+9: the last tab.
    /// Ctrl+1…8: tab thứ `so` (đếm từ 1), không có thì thôi; Ctrl+9: tab cuối.
    pub fn chon_tab_so(&mut self, so: usize) {
        match so {
            9 => self.hien = self.tab.len().saturating_sub(1),
            1..=8 if so <= self.tab.len() => self.hien = so - 1,
            _ => {}
        }
    }

    /// Drag the tab at `tu` to position `toi` (position after the move). The current tab stays current.
    /// Kéo tab ở `tu` tới chỗ `toi` (vị trí sau khi chuyển). Tab đang xem vẫn là nó.
    pub fn doi_cho_tab(&mut self, tu: usize, toi: usize) {
        let n = self.tab.len();
        if tu >= n || n < 2 {
            return;
        }
        let toi = toi.min(n - 1);
        if tu == toi {
            return;
        }
        let dang_xem = self.hien;
        let tab = self.tab.remove(tu);
        self.tab.insert(toi, tab);
        self.hien = if dang_xem == tu {
            toi
        } else if tu < dang_xem && dang_xem <= toi {
            dang_xem - 1
        } else if toi <= dang_xem && dang_xem < tu {
            dang_xem + 1
        } else {
            dang_xem
        };
    }

    /// Close the tabs to the right of tab `vi_tri`; returns the number closed. If the current tab is
    /// closed, switch to tab `vi_tri`.
    /// Đóng các tab bên phải tab `vi_tri`; trả số tab đã đóng. Tab đang xem bị
    /// đóng thì chuyển sang tab `vi_tri`.
    pub fn dong_tab_ben_phai(&mut self, vi_tri: usize) -> usize {
        if vi_tri + 1 >= self.tab.len() {
            return 0;
        }
        let so = self.tab.len() - vi_tri - 1;
        self.tab.truncate(vi_tri + 1);
        if self.hien > vi_tri {
            self.hien = vi_tri;
        }
        so
    }

    /// Close every tab except tab `vi_tri`; returns the number closed.
    /// Đóng mọi tab trừ tab `vi_tri`; trả số tab đã đóng.
    pub fn dong_tab_khac(&mut self, vi_tri: usize) -> usize {
        if vi_tri >= self.tab.len() {
            return 0;
        }
        let so = self.tab.len() - 1;
        let giu = self.tab.swap_remove(vi_tri);
        self.tab = vec![giu];
        self.hien = 0;
        so
    }

    /// Tabs showing the same address as another one, i.e. those [`Self::don_tab_trung`] would close.
    /// The current tab is always kept, otherwise the leftmost. Split tabs match only when both panes
    /// do; a tab showing search results never matches.
    /// Các tab trùng địa chỉ với tab khác, tức những tab mà [`Self::don_tab_trung`] sẽ đóng. Luôn giữ
    /// tab đang xem, không thì giữ tab ngoài cùng bên trái. Tab chia đôi chỉ tính là trùng khi cả hai
    /// ngăn đều giống; tab đang hiện kết quả tìm thì không bao giờ tính.
    pub fn tab_trung(&self) -> Vec<usize> {
        let khoa = |t: &Tab| {
            let hien = &t.ngan[..if t.chia_doi { 2 } else { 1 }];
            (!hien.iter().any(Ngan::dang_o_tim)).then(|| hien.iter().map(|n| khoa_thu_muc(n.duong_dan())).collect::<Vec<_>>())
        };
        let mut da_co: std::collections::HashSet<_> = khoa(self.tab_hien()).into_iter().collect();
        (0..self.tab.len()).filter(|&i| i != self.hien && khoa(&self.tab[i]).is_some_and(|k| !da_co.insert(k))).collect()
    }

    /// Close the duplicate tabs; returns the folders of the closed ones, left to right.
    /// Đóng các tab trùng; trả thư mục của các tab đã đóng, từ trái sang.
    pub fn don_tab_trung(&mut self) -> Vec<PathBuf> {
        let trung = self.tab_trung();
        let duong = trung.iter().map(|&i| self.tab[i].ngan_hd().duong_dan().to_path_buf()).collect();
        for i in trung.into_iter().rev() {
            self.dong_tab(i);
        }
        duong
    }

    /// Duplicate tab `vi_tri`: the new tab sits right after it, same directory, same back /
    /// forward history, same split; switch to it. Returns the listing requests.
    /// Nhân đôi tab `vi_tri`: tab mới ngay bên phải, cùng thư mục, cùng lịch sử
    /// lùi / tới, cùng chia đôi; chuyển sang nó. Trả các yêu cầu liệt kê.
    pub fn nhan_doi_tab(&mut self, vi_tri: usize) -> Vec<YeuCauLietKe> {
        let Some(goc) = self.tab.get(vi_tri) else { return Vec::new() };
        let (ls_trai, ls_phai) = (goc.ngan[0].lich_su().clone(), goc.ngan[1].lich_su().clone());
        let (chia_doi, hoat_dong, phai_co) = (goc.chia_doi, goc.hoat_dong, goc.ngan[1].da_yeu_cau());
        let (ma_trai, ma_phai) = (self.ma_moi(), self.ma_moi());
        let mut tab = Tab { ngan: [Ngan::moi_voi_lich_su(ma_trai, ls_trai), Ngan::moi_voi_lich_su(ma_phai, ls_phai)], chia_doi, hoat_dong };
        let mut yc = vec![tab.ngan[0].tai_lai()];
        if phai_co {
            yc.push(tab.ngan[1].tai_lai());
        }
        self.tab.insert(vi_tri + 1, tab);
        self.hien = vi_tri + 1;
        yc
    }

    // ----- Session (reopen last time's tabs) -----
    // ----- Phiên (mở lại các tab lần trước) -----

    /// The tabs to save when the window closes, with the current tab's position.
    /// Các tab để lưu khi đóng cửa sổ, kèm vị trí tab đang xem.
    pub fn phien(&self) -> (Vec<TabPhien>, usize) {
        let ds = self
            .tab
            .iter()
            .map(|t| TabPhien {
                trai: t.ngan[0].duong_dan().to_path_buf(),
                phai: t.chia_doi.then(|| t.ngan[1].duong_dan().to_path_buf()),
                hoat_dong: if t.chia_doi { t.hoat_dong } else { 0 },
            })
            .collect();
        (ds, self.hien)
    }

    /// Insert a tab coming from another window at position `vi_tri` and view it. Returns the
    /// listing requests to run.
    /// Chèn một tab từ cửa sổ khác sang vào vị trí `vi_tri` rồi xem nó. Trả các yêu cầu liệt kê
    /// cần chạy.
    pub fn chen_tab(&mut self, vi_tri: usize, p: &TabPhien) -> Vec<YeuCauLietKe> {
        let trai = Ngan::moi(self.ma_moi(), p.trai.clone());
        let phai = Ngan::moi(self.ma_moi(), p.phai.clone().unwrap_or_else(|| p.trai.clone()));
        let mut tab = Tab { ngan: [trai, phai], chia_doi: p.phai.is_some(), hoat_dong: 0 };
        let mut yc = vec![tab.ngan[0].tai_lai()];
        if tab.chia_doi {
            yc.push(tab.ngan[1].tai_lai());
            tab.hoat_dong = p.hoat_dong.min(1);
        }
        let vi_tri = vi_tri.min(self.tab.len());
        self.tab.insert(vi_tri, tab);
        self.hien = vi_tri;
        yc
    }

    /// Replace every tab with the saved session's tabs (skipped if `ds` is empty). If the
    /// first tab already shows the session's first directory it is kept (no re-listing).
    /// Returns the listing requests to run.
    /// Thay mọi tab bằng các tab của phiên đã lưu (bỏ qua nếu `ds` rỗng). Tab
    /// đầu đang mở đúng thư mục của tab đầu phiên thì giữ (khỏi liệt kê lại).
    /// Trả các yêu cầu liệt kê cần chạy.
    pub fn ap_phien(&mut self, ds: &[TabPhien], hien: usize) -> Vec<YeuCauLietKe> {
        if ds.is_empty() {
            return Vec::new();
        }
        let mut yc = Vec::new();
        let mut dau = std::mem::take(&mut self.tab).into_iter().next().filter(|t| !t.chia_doi && t.ngan[0].duong_dan() == ds[0].trai.as_path());
        for p in ds {
            let mut tab = match dau.take() {
                Some(t) => t,
                None => {
                    let trai = Ngan::moi(self.ma_moi(), p.trai.clone());
                    let phai = Ngan::moi(self.ma_moi(), p.trai.clone());
                    Tab { ngan: [trai, phai], chia_doi: false, hoat_dong: 0 }
                }
            };
            if !tab.ngan[0].da_yeu_cau() {
                yc.push(tab.ngan[0].tai_lai());
            }
            if let Some(phai) = &p.phai {
                tab.ngan[1] = Ngan::moi(self.ma_moi(), phai.clone());
                yc.push(tab.ngan[1].tai_lai());
                tab.chia_doi = true;
                tab.hoat_dong = p.hoat_dong.min(1);
            }
            self.tab.push(tab);
        }
        self.hien = hien.min(self.tab.len() - 1);
        yc
    }
}

/// One tab in a saved session.
/// Một tab trong phiên đã lưu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabPhien {
    /// Directory (or virtual location `::{CLSID}`) of the left pane.
    /// Thư mục (hay vị trí ảo `::{CLSID}`) của ngăn trái.
    pub trai: PathBuf,
    /// Some: the tab is split, this is the right pane's directory.
    /// Có: tab đang chia đôi, đây là thư mục của ngăn phải.
    pub phai: Option<PathBuf>,
    /// Active pane (only meaningful when split).
    /// Ngăn đang hoạt động (chỉ có nghĩa khi chia đôi).
    pub hoat_dong: usize,
}

impl TrangThai {

    // ----- Two panes -----
    // ----- Hai ngăn -----

    /// Turn split view on or off. The first time it is turned on, the right pane opens the same directory as
    /// the left pane and needs listing: that request is returned.
    /// Bật hoặc tắt chia đôi. Lần đầu bật, ngăn phải mở cùng thư mục với
    /// ngăn trái và cần liệt kê: trả về yêu cầu đó.
    ///
    /// Settings always takes the whole tab: nothing happens there.
    /// Cài đặt luôn chiếm trọn tab: ở đó không làm gì.
    pub fn bat_tat_chia_doi(&mut self) -> Option<YeuCauLietKe> {
        let ma = self.ma_moi();
        let tab = self.tab_hien_mut();
        if !tab.chia_doi && tab.la_cai_dat() {
            return None;
        }
        tab.chia_doi = !tab.chia_doi;
        if !tab.chia_doi {
            tab.hoat_dong = 0;
            return None;
        }
        if tab.ngan[1].da_yeu_cau() && tab.ngan[1].vi_tri_ao() != Some(ViTriAo::CaiDat) {
            return None;
        }
        tab.ngan[1] = Ngan::moi(ma, tab.ngan[0].duong_dan().to_path_buf());
        Some(tab.ngan[1].tai_lai())
    }

    /// A split tab that reached Settings (Back / Forward, an old session, a tab from another
    /// window) goes back to one pane, with Settings in it. The other pane keeps its directory.
    /// Tab chia đôi mà tới trang Cài đặt (lùi / tới, phiên cũ, tab từ cửa sổ khác) thì về một
    /// ngăn, là ngăn Cài đặt. Ngăn kia vẫn giữ thư mục của nó.
    pub fn giu_cai_dat_mot_ngan(&mut self) -> bool {
        let mut doi = false;
        for tab in self.tab.iter_mut().filter(|t| t.chia_doi && t.la_cai_dat()) {
            if tab.ngan[0].vi_tri_ao() != Some(ViTriAo::CaiDat) {
                tab.ngan.swap(0, 1);
            }
            tab.chia_doi = false;
            tab.hoat_dong = 0;
            doi = true;
        }
        doi
    }

    /// Set the active pane (only meaningful when split).
    /// Đặt ngăn hoạt động (chỉ có nghĩa khi đang chia đôi).
    pub fn kich_hoat_ngan(&mut self, so: usize) {
        let tab = self.tab_hien_mut();
        if so == 0 || (so == 1 && tab.chia_doi) {
            tab.hoat_dong = so;
        }
    }

    /// Swap the two panes; the active pane stays the same pane (it moves to the other side).
    /// Đổi chỗ hai ngăn; ngăn đang hoạt động vẫn là ngăn đó (đi theo sang bên kia).
    pub fn doi_cho_hai_ngan(&mut self) {
        let tab = self.tab_hien_mut();
        if tab.chia_doi {
            tab.ngan.swap(0, 1);
            tab.hoat_dong = 1 - tab.hoat_dong;
        }
    }

    /// Deliver a listing result to the right pane (in any tab). Returns the position
    /// (tab, pane) that received it; `None` if the result is stale or the pane is gone.
    /// Giao kết quả liệt kê cho đúng ngăn (ở bất kỳ tab nào). Trả về vị trí
    /// (tab, ngăn) đã nhận; `None` nếu kết quả đã cũ hoặc ngăn không còn.
    pub fn nhan(&mut self, ket_qua: KetQuaLietKe) -> Option<(usize, usize)> {
        let ma = ket_qua.ma_ngan;
        for (so_tab, tab) in self.tab.iter_mut().enumerate() {
            for (so_ngan, ngan) in tab.ngan.iter_mut().enumerate() {
                if ngan.ma() == ma {
                    return ngan.nhan(ket_qua).then_some((so_tab, so_ngan));
                }
            }
        }
        None
    }

    /// Deliver a batch of search results to the right pane (in any tab). `None`: the batch
    /// is stale or the pane is gone (the caller stops the search source).
    /// Giao một đợt kết quả tìm cho đúng ngăn (ở bất kỳ tab nào). `None`: đợt
    /// đã cũ hoặc ngăn không còn (bên gọi dừng nguồn tìm).
    pub fn nhan_lo(&mut self, lo: LoTim) -> Option<(usize, usize)> {
        let ma = lo.ma_ngan;
        for (so_tab, tab) in self.tab.iter_mut().enumerate() {
            for (so_ngan, ngan) in tab.ngan.iter_mut().enumerate() {
                if ngan.ma() == ma {
                    return ngan.nhan_lo(lo).then_some((so_tab, so_ngan));
                }
            }
        }
        None
    }

    /// IDs of the panes still alive (all tabs), so the caller can stop work for closed panes.
    /// Mã các ngăn còn sống (mọi tab), để bên gọi dừng việc của ngăn đã đóng.
    pub fn cac_ma_ngan(&self) -> Vec<u64> {
        self.tab.iter().flat_map(|t| t.ngan.iter().map(|n| n.ma())).collect()
    }

    /// Whether any pane of the current tab is still loading.
    /// Còn ngăn nào của tab đang hiện chưa tải xong không.
    pub fn dang_tai(&self) -> bool {
        let tab = self.tab_hien();
        tab.ngan[0].dang_tai() || (tab.chia_doi && tab.ngan[1].dang_tai())
    }

    // ----- Display text -----
    // ----- Câu chữ hiển thị -----

    /// Status bar segments: entry count, selected count, latest listing
    /// time.
    /// Các đoạn của thanh trạng thái: số mục, số mục đang chọn, thời gian
    /// liệt kê lần gần nhất.
    pub fn dong_trang_thai(&self) -> Vec<String> {
        let tab = self.tab_hien();
        let mut dong = Vec::new();
        if tab.chia_doi {
            for (so, ten) in [tr("Left pane", "Ngăn trái"), tr("Right pane", "Ngăn phải")].iter().enumerate() {
                let ngan = &tab.ngan[so];
                let chon = match ngan.so_chon() {
                    0 => String::new(),
                    n => crate::trf!(", {n} selected", ", đã chọn {n} mục"),
                };
                dong.push(format!("{ten}: {}{chon}", dem_muc(ngan)));
            }
        } else {
            let ngan = &tab.ngan[0];
            dong.push(dem_muc(ngan));
            let n = ngan.so_chon();
            dong.push(if n == 1 { crate::trf!("{n} item selected", "{n} mục đã chọn") } else { crate::trf!("{n} items selected", "{n} mục đã chọn") });
        }
        let ngan = tab.ngan_hd();
        if ngan.dang_tim() {
            let tieu_de = ngan.tieu_de();
            dong.push(crate::trf!("Searching in {tieu_de}…", "Đang tìm trong {tieu_de}…"));
        } else if ngan.dang_tai() {
            dong.push(tr("Listing…", "Đang liệt kê…").to_string());
        } else if let Some(ms) = ngan.ms() {
            let ms = dinh_dang::mili_giay(ms);
            dong.push(crate::trf!("Listed in {ms}", "Liệt kê: {ms}"));
        }
        dong
    }
}

/// "N results" for a searching pane; over the cap it says only the first part is shown.
/// "N kết quả" của ngăn đang tìm; quá trần thì nói rõ chỉ hiện phần đầu.
fn dem_ket_qua(ngan: &Ngan) -> String {
    let (hien, tong) = (ngan.so_hien(), ngan.tong_ket_qua().max(ngan.so_hien()));
    let (so_tong, so_hien) = (dinh_dang::so_nhom(tong as u64), dinh_dang::so_nhom(hien as u64));
    if tong > hien {
        crate::trf!("{so_tong} results, showing the first {so_hien}", "{so_tong} kết quả, hiện {so_hien} kết quả đầu")
    } else if hien == 1 {
        crate::trf!("{so_hien} result", "{so_hien} kết quả")
    } else {
        crate::trf!("{so_hien} results", "{so_hien} kết quả")
    }
}

/// "12 items", or "5 of 12 items" while filtering; "N results" while searching.
/// "12 mục", hoặc "5 trên 12 mục" khi đang lọc; "N kết quả" khi đang tìm.
fn dem_muc(ngan: &Ngan) -> String {
    if ngan.dang_o_tim() {
        return dem_ket_qua(ngan);
    }
    let (hien, tat_ca) = (ngan.so_hien(), ngan.so_tat_ca());
    if hien == tat_ca {
        if tat_ca == 1 { crate::trf!("{tat_ca} item", "{tat_ca} mục") } else { crate::trf!("{tat_ca} items", "{tat_ca} mục") }
    } else {
        crate::trf!("{hien} of {tat_ca} items", "{hien} trên {tat_ca} mục")
    }
}

/// Comparison key of a folder path: the ways other programs write the same folder (letter case,
/// `/`, a trailing `\`, the `\\?\` prefix) give one key.
/// Khoá so sánh của đường dẫn thư mục: các cách chương trình khác viết cùng một thư mục (hoa
/// thường, `/`, `\` ở cuối, tiền tố `\\?\`) cho ra một khoá.
pub fn khoa_thu_muc(d: &Path) -> String {
    let s = d.to_string_lossy().replace('/', r"\").to_lowercase();
    let s = match s.strip_prefix(r"\\?\unc\") {
        Some(mang) => format!(r"\\{mang}"),
        None => s.strip_prefix(r"\\?\").unwrap_or(&s).to_string(),
    };
    s.trim_end_matches('\\').to_string()
}

#[cfg(test)]
mod kiem_thu {
    use super::*;
    use crate::muc::MucTep;

    fn p(s: &str) -> PathBuf {
        PathBuf::from(s)
    }

    fn tra(tt: &mut TrangThai, yc: &YeuCauLietKe, ten: &[&str]) -> bool {
        let mut muc: Vec<MucTep> = ten.iter().map(|t| MucTep::moi(t.to_string(), false, false, 1, Some(1))).collect();
        crate::sap_xep::sap_xep(&mut muc, yc.sap_xep);
        tt.nhan(KetQuaLietKe { ma_ngan: yc.ma_ngan, the_he: yc.the_he, ket_qua: Ok(muc), ms: 2.0 }).is_some()
    }

    #[test]
    fn chen_tab_tu_cua_so_khac() {
        let (mut tt, _) = TrangThai::moi(p(r"X:\a"));
        tt.them_tab(p(r"X:\b"));
        let t = TabPhien { trai: p(r"X:\c"), phai: Some(p(r"X:\d")), hoat_dong: 1 };
        assert_eq!(tt.chen_tab(1, &t).len(), 2);
        assert_eq!((tt.so_tab(), tt.vi_tri_tab()), (3, 1));
        assert!(tt.tab_hien().chia_doi && tt.tab_hien().hoat_dong == 1);
        assert_eq!(tt.phien().0.iter().map(|t| t.trai.clone()).collect::<Vec<_>>(), [p(r"X:\a"), p(r"X:\c"), p(r"X:\b")]);
        // Position past the end: added last.
        // Vị trí quá cuối: thêm vào cuối.
        assert_eq!(tt.chen_tab(99, &TabPhien { trai: p(r"X:\e"), phai: None, hoat_dong: 0 }).len(), 1);
        assert_eq!(tt.vi_tri_tab(), 3);
    }

    #[test]
    fn tim_tab_dang_mo_san() {
        let (mut tt, _) = TrangThai::moi(p(r"X:\a"));
        let yc = tt.them_tab(p(r"X:\Dự án\"));
        assert!(tra(&mut tt, &yc, &["1.txt", "2.txt"]));
        tt.them_tab(p(r"X:\c"));
        tt.chen_tab(3, &TabPhien { trai: p(r"X:\d"), phai: Some(p(r"X:\e")), hoat_dong: 0 });
        // Case, slashes, trailing separator, verbatim prefix: the same folder.
        // Hoa thường, kiểu gạch, gạch cuối, tiền tố nguyên văn: cùng một thư mục.
        for d in [r"x:\dự án", "X:/DỰ ÁN/", r"\\?\X:\Dự án"] {
            assert_eq!(tt.tim_tab_dang_mo(&p(d)), Some((1, 0)), "{d}");
        }
        assert_eq!(tt.tim_tab_dang_mo(&p(r"X:\Dự án\con")), None);
        assert_eq!(tt.tim_tab_dang_mo(&p(r"X:\e")), Some((3, 1)));
        // Two tabs at the same folder (opened by hand): the current one wins.
        // Hai tab cùng thư mục (tự tay mở): tab đang xem được chọn.
        tt.them_tab(p(r"X:\a"));
        assert_eq!(tt.tim_tab_dang_mo(&p(r"X:\a")), Some((4, 0)));
        // Going there switches tab, refreshes silently and selects the entry.
        // Chuyển tới thì đổi tab, làm mới ngầm và chọn đúng mục.
        let yc = tt.toi_tab_dang_mo((1, 0), Some("2.txt".into())).unwrap();
        assert_eq!((tt.vi_tri_tab(), tt.so_tab()), (1, 5));
        assert!(!tt.ngan_hd().dang_tai());
        assert!(tra(&mut tt, &yc, &["1.txt", "2.txt"]));
        assert_eq!(tt.ngan_hd().muc_chon().map(|m| m.ten.clone()).as_deref(), Some("2.txt"));
        tt.toi_tab_dang_mo((3, 1), None);
        assert_eq!((tt.vi_tri_tab(), tt.tab_hien().hoat_dong), (3, 1));
        // Search results are not the folder itself. / Kết quả tìm không phải chính thư mục đó.
        tt.chon_tab(1);
        assert!(tt.ngan_hd_mut().dat_tim("abc").is_some());
        assert_eq!(tt.tim_tab_dang_mo(&p(r"X:\Dự án")), None);
    }

    #[test]
    fn lan_dung_tang_khi_lam_moi_cung_so_muc() {
        let (mut tt, yc) = TrangThai::moi(p(r"X:\a"));
        assert!(tra(&mut tt, &yc, &["1.jpg", "2.tmp"]));
        let truoc = (tt.ngan_hd().lan_dung(), tt.ngan_hd().so_hien());
        let yc = tt.ngan_hd_mut().tai_lai();
        assert!(tra(&mut tt, &yc, &["1.jpg", "2.jpg"]));
        assert_eq!(tt.ngan_hd().so_hien(), truoc.1);
        assert_ne!(tt.ngan_hd().lan_dung(), truoc.0);
    }

    #[test]
    fn them_dong_chuyen_tab() {
        let (mut tt, _) = TrangThai::moi(p(r"X:\a"));
        tt.them_tab(p(r"X:\b"));
        tt.them_tab(p(r"X:\c"));
        assert_eq!((tt.so_tab(), tt.vi_tri_tab()), (3, 2));
        tt.chon_tab(0);
        assert_eq!(tt.tab_hien().tieu_de(), "a");
        // Closing a tab before the current tab: the current tab stays the same.
        // Đóng tab đứng trước tab đang hiện: tab đang hiện vẫn là nó.
        tt.chon_tab(2);
        assert!(tt.dong_tab(0));
        assert_eq!(tt.tab_hien().tieu_de(), "c");
        // Closing the current tab at the end: falls back to the previous tab.
        // Đóng tab đang hiện ở cuối: lùi về tab trước.
        assert!(tt.dong_tab(1));
        assert_eq!(tt.tab_hien().tieu_de(), "b");
        // The last tab is not closed.
        // Không đóng tab cuối cùng.
        assert!(!tt.dong_tab(0));
        assert_eq!(tt.so_tab(), 1);
    }

    #[test]
    fn moi_tab_nho_thu_muc_va_lich_su_rieng() {
        let (mut tt, _) = TrangThai::moi(p(r"X:\a"));
        tt.ngan_hd_mut().di_toi(p(r"X:\a\con"));
        tt.them_tab(p(r"X:\b"));
        assert!(!tt.ngan_hd().co_the_lui());
        tt.chon_tab(0);
        assert!(tt.ngan_hd().co_the_lui());
        assert_eq!(tt.ngan_hd().duong_dan(), p(r"X:\a\con"));
    }

    #[test]
    fn ket_qua_ve_dung_ngan_du_da_doi_tab() {
        let (mut tt, yc_a) = TrangThai::moi(p(r"X:\a"));
        let yc_b = tt.them_tab(p(r"X:\b"));
        assert!(tra(&mut tt, &yc_a, &["cua_a.txt"]));
        assert!(tra(&mut tt, &yc_b, &["cua_b.txt"]));
        assert_eq!(tt.ngan_hd().muc_hien(0).unwrap().ten, "cua_b.txt");
        tt.chon_tab(0);
        assert_eq!(tt.ngan_hd().muc_hien(0).unwrap().ten, "cua_a.txt");
    }

    #[test]
    fn chia_doi_hai_ngan_doc_lap() {
        let (mut tt, yc) = TrangThai::moi(p(r"X:\a"));
        tra(&mut tt, &yc, &["mot.txt", "hai.txt"]);
        let yc_phai = tt.bat_tat_chia_doi().expect("lần đầu bật phải liệt kê ngăn phải");
        assert_eq!(yc_phai.duong_dan, p(r"X:\a"));
        tra(&mut tt, &yc_phai, &["mot.txt", "hai.txt"]);
        tt.kich_hoat_ngan(1);
        tt.ngan_hd_mut().di_toi(p(r"X:\dich"));
        assert_eq!(tt.tab_hien().ngan[0].duong_dan(), p(r"X:\a"));
        assert_eq!(tt.tab_hien().ngan[1].duong_dan(), p(r"X:\dich"));
        assert!(!tt.tab_hien().ngan[0].co_the_lui());
        assert!(tt.tab_hien().ngan[1].co_the_lui());

        // The left pane's other pane is the right pane (target of move / copy to the other pane).
        // Ngăn bên kia của ngăn trái là ngăn phải (đích của chuyển / chép sang ngăn kia).
        tt.kich_hoat_ngan(0);
        assert_eq!(tt.tab_hien().ngan_kia().duong_dan(), p(r"X:\dich"));

        // Off then on again: the right pane keeps its directory, no re-listing.
        // Tắt rồi bật lại: ngăn phải giữ thư mục, không liệt kê lại.
        assert!(tt.bat_tat_chia_doi().is_none());
        assert_eq!(tt.tab_hien().hoat_dong, 0);
        assert!(tt.bat_tat_chia_doi().is_none());
        assert_eq!(tt.tab_hien().ngan[1].duong_dan(), p(r"X:\dich"));
    }

    #[test]
    fn cai_dat_khong_chia_doi() {
        let cai_dat = ViTriAo::CaiDat.duong();
        let (mut tt, _) = TrangThai::moi(cai_dat.clone());
        assert!(tt.bat_tat_chia_doi().is_none());
        assert!(!tt.tab_hien().chia_doi && tt.tab_hien().la_cai_dat());

        // Settings reached in the right pane: one pane left, with Settings in it.
        // Cài đặt tới ở ngăn phải: còn một ngăn, là ngăn Cài đặt.
        let (mut tt, _) = TrangThai::moi(p(r"X:\a"));
        tt.bat_tat_chia_doi();
        assert!(!tt.giu_cai_dat_mot_ngan());
        tt.kich_hoat_ngan(1);
        tt.ngan_hd_mut().di_toi(cai_dat.clone());
        assert!(tt.giu_cai_dat_mot_ngan());
        let tab = tt.tab_hien();
        assert!(!tab.chia_doi && tab.hoat_dong == 0);
        assert_eq!(tab.ngan[0].duong_dan(), cai_dat);
        assert_eq!(tab.ngan[1].duong_dan(), p(r"X:\a"));

        // An old session with Settings in both panes: one pane; splitting again after leaving
        // Settings does not bring Settings back on the right.
        // Phiên cũ có Cài đặt ở cả hai ngăn: còn một ngăn; rời Cài đặt rồi chia đôi lại thì ngăn
        // phải không hiện lại Cài đặt.
        let (mut tt, _) = TrangThai::moi(p(r"X:\a"));
        tt.ap_phien(&[TabPhien { trai: cai_dat.clone(), phai: Some(cai_dat), hoat_dong: 1 }], 0);
        assert!(tt.giu_cai_dat_mot_ngan());
        tt.ngan_hd_mut().di_toi(p(r"X:\b"));
        assert!(!tt.tab_hien().la_cai_dat());
        assert_eq!(tt.bat_tat_chia_doi().unwrap().duong_dan, p(r"X:\b"));
        assert!(!tt.giu_cai_dat_mot_ngan() && tt.tab_hien().chia_doi);
    }

    #[test]
    fn thanh_trang_thai() {
        crate::ngon_ngu::dat(crate::ngon_ngu::NgonNgu::Vi);
        let (mut tt, yc) = TrangThai::moi(p(r"X:\a"));
        assert_eq!(tt.dong_trang_thai().last().unwrap(), "Đang liệt kê…");
        tra(&mut tt, &yc, &["mot.txt", "hai.txt", "ba.txt"]);
        assert_eq!(tt.dong_trang_thai(), ["3 mục", "0 mục đã chọn", "Liệt kê: 2,0 ms"]);
        tt.ngan_hd_mut().dat_chon(Some(1));
        tt.ngan_hd_mut().dat_loc("a");
        // "hai" and "ba" contain "a"; the selected row (hai.txt) is still there.
        // "hai" và "ba" chứa "a"; hàng chọn (hai.txt) vẫn còn.
        assert_eq!(tt.dong_trang_thai()[..2], ["2 trên 3 mục", "1 mục đã chọn"]);
    }

    #[test]
    fn doi_cho_hai_ngan() {
        let (mut tt, _) = TrangThai::moi(p(r"X:\a"));
        tt.bat_tat_chia_doi();
        tt.kich_hoat_ngan(1);
        tt.ngan_hd_mut().di_toi(p(r"X:\b"));
        tt.doi_cho_hai_ngan();
        assert_eq!(tt.tab_hien().ngan[0].duong_dan(), p(r"X:\b"));
        assert_eq!(tt.tab_hien().hoat_dong, 0);
    }

    #[test]
    fn ket_qua_tim_rieng_tung_ngan_tung_tab() {
        crate::ngon_ngu::dat(crate::ngon_ngu::NgonNgu::Vi);
        let (mut tt, yc) = TrangThai::moi(p(r"X:\a"));
        tra(&mut tt, &yc, &["mot.txt", "hai.txt"]);
        let yc_tim = tt.ngan_hd_mut().dat_tim("mot").unwrap();
        // The new tab is unaffected.
        // Tab mới không bị ảnh hưởng.
        let yc_b = tt.them_tab(p(r"X:\b"));
        tra(&mut tt, &yc_b, &["mot.txt"]);
        assert!(!tt.ngan_hd().dang_o_tim());
        assert_eq!(tt.ngan_hd().so_hien(), 1);
        // A result batch reaches the old tab's pane even while another tab is shown.
        // Đợt kết quả về đúng ngăn của tab cũ dù đang ở tab khác.
        let muc = vec![MucTep::moi("mot2.txt".into(), false, false, 1, None).voi_duong(p(r"X:\a\con\mot2.txt"), "con".into())];
        assert_eq!(tt.nhan_lo(crate::LoTim { ma_ngan: yc_tim.ma_ngan, the_he: yc_tim.the_he, muc, tong_so: 1, xong: true, nguon: "chỉ mục" }), Some((0, 0)));
        tt.chon_tab(0);
        assert_eq!(tt.ngan_hd().so_hien(), 2);
        assert_eq!(tt.dong_trang_thai()[0], "2 kết quả");
        // Closed pane: arriving batches are dropped (the caller stops the search source).
        // Ngăn đã đóng: đợt về bị bỏ (bên gọi dừng nguồn tìm).
        let cu = yc_tim.ma_ngan;
        tt.chon_tab(1);
        assert!(tt.dong_tab(0));
        assert!(!tt.cac_ma_ngan().contains(&cu));
        assert_eq!(tt.nhan_lo(crate::LoTim { ma_ngan: cu, the_he: yc_tim.the_he, ..Default::default() }), None);
    }

    fn ten_tab(tt: &TrangThai) -> Vec<String> {
        tt.cac_tab().iter().map(|t| t.tieu_de()).collect()
    }

    fn bon_tab() -> TrangThai {
        let (mut tt, _) = TrangThai::moi(p(r"X:\a"));
        for t in ["b", "c", "d"] {
            tt.them_tab(p(&format!(r"X:\{t}")));
        }
        tt
    }

    #[test]
    fn vong_tab_va_ctrl_so() {
        let mut tt = bon_tab();
        assert_eq!(tt.vi_tri_tab(), 3);
        tt.ke_tab(1);
        assert_eq!(tt.vi_tri_tab(), 0, "Ctrl+Tab ở tab cuối vòng về đầu");
        tt.ke_tab(-1);
        assert_eq!(tt.vi_tri_tab(), 3, "Ctrl+Shift+Tab ở tab đầu vòng về cuối");
        tt.ke_tab(-1);
        assert_eq!(tt.vi_tri_tab(), 2);
        tt.chon_tab_so(1);
        assert_eq!(tt.vi_tri_tab(), 0);
        tt.chon_tab_so(9);
        assert_eq!(tt.vi_tri_tab(), 3, "Ctrl+9 là tab cuối");
        tt.chon_tab_so(2);
        tt.chon_tab_so(6);
        assert_eq!(tt.vi_tri_tab(), 1, "không có tab 6 thì giữ nguyên");
    }

    #[test]
    fn keo_doi_cho_tab() {
        let mut tt = bon_tab();
        tt.chon_tab(1); // viewing "b" / đang xem "b"
        tt.doi_cho_tab(0, 3);
        assert_eq!(ten_tab(&tt), ["b", "c", "d", "a"]);
        assert_eq!(tt.tab_hien().tieu_de(), "b");
        tt.doi_cho_tab(0, 2);
        assert_eq!(ten_tab(&tt), ["c", "d", "b", "a"]);
        assert_eq!(tt.tab_hien().tieu_de(), "b", "tab đang xem đi theo khi bị kéo");
        tt.doi_cho_tab(3, 0);
        assert_eq!(ten_tab(&tt), ["a", "c", "d", "b"]);
        assert_eq!(tt.tab_hien().tieu_de(), "b");
        tt.doi_cho_tab(1, 99);
        assert_eq!(ten_tab(&tt), ["a", "d", "b", "c"]);
        tt.doi_cho_tab(7, 0);
        assert_eq!(ten_tab(&tt), ["a", "d", "b", "c"]);
    }

    #[test]
    fn tab_nen_dong_ben_phai_dong_khac() {
        let (mut tt, _) = TrangThai::moi(p(r"X:\a"));
        let yc = tt.them_tab_nen(p(r"X:\nen"));
        assert_eq!(yc.duong_dan, p(r"X:\nen"));
        assert_eq!((tt.so_tab(), tt.vi_tri_tab()), (2, 0), "tab mở bằng chuột giữa không lấy chỗ tab đang xem");
        let mut tt = bon_tab();
        assert_eq!(tt.dong_tab_ben_phai(1), 2);
        assert_eq!(ten_tab(&tt), ["a", "b"]);
        assert_eq!(tt.vi_tri_tab(), 1);
        assert_eq!(tt.dong_tab_ben_phai(1), 0);
        let mut tt = bon_tab();
        tt.chon_tab(0);
        assert_eq!(tt.dong_tab_khac(2), 3);
        assert_eq!(ten_tab(&tt), ["c"]);
        assert_eq!(tt.vi_tri_tab(), 0);
    }

    #[test]
    fn don_tab_trung_giu_tab_dang_xem() {
        let mut tt = bon_tab();
        assert!(tt.tab_trung().is_empty() && tt.don_tab_trung().is_empty());
        // a b c d + B\ (other case, trailing slash), a, a | z split. / Thêm B\ (khác hoa thường), a, a | z chia đôi.
        tt.them_tab(p(r"x:\B\"));
        tt.them_tab(p(r"X:\a"));
        tt.them_tab(p(r"X:\a"));
        tt.tab_hien_mut().chia_doi = true;
        tt.tab_hien_mut().ngan[1].di_toi(p(r"X:\z"));
        // Viewing the second "a": it stays, the first one goes. / Đang xem "a" thứ hai: giữ nó, đóng "a" đầu.
        tt.chon_tab(5);
        assert_eq!(tt.tab_trung(), [0, 4]);
        assert_eq!(tt.don_tab_trung(), [p(r"X:\a"), p(r"x:\B\")]);
        assert_eq!(ten_tab(&tt), ["b", "c", "d", "a", "a"]);
        assert_eq!(tt.vi_tri_tab(), 3);
        assert!(!tt.tab_hien().chia_doi && tt.tab_trung().is_empty());
        // The same split twice is a duplicate. / Hai tab chia đôi giống hệt là trùng.
        tt.nhan_doi_tab(4);
        assert_eq!(tt.tab_trung(), [4]);
        assert_eq!(tt.don_tab_trung().len(), 1);
        assert_eq!((tt.so_tab(), tt.vi_tri_tab()), (5, 4));
    }

    #[test]
    fn nhan_doi_giu_lich_su() {
        let (mut tt, _) = TrangThai::moi(p(r"X:\a"));
        tt.ngan_hd_mut().di_toi(p(r"X:\a\b"));
        tt.ngan_hd_mut().di_toi(p(r"X:\a\b\c"));
        tt.ngan_hd_mut().lui();
        tt.them_tab(p(r"X:\z"));
        let yc = tt.nhan_doi_tab(0);
        assert_eq!(yc.len(), 1);
        assert_eq!(yc[0].duong_dan, p(r"X:\a\b"));
        assert_eq!(ten_tab(&tt), ["b", "b", "z"]);
        assert_eq!(tt.vi_tri_tab(), 1);
        let ngan = tt.ngan_hd_mut();
        assert!(ngan.co_the_lui() && ngan.co_the_toi(), "giữ cả nhánh lùi và tới");
        ngan.toi();
        assert_eq!(ngan.duong_dan(), p(r"X:\a\b\c"));
        // The original tab is untouched.
        // Tab gốc không bị đụng.
        tt.chon_tab(0);
        assert_eq!(tt.ngan_hd().duong_dan(), p(r"X:\a\b"));
        // The copy's pane ID is a new ID.
        // Mã ngăn của bản sao là mã mới.
        let ma: Vec<u64> = tt.cac_ma_ngan();
        let mut khac = ma.clone();
        khac.dedup();
        assert_eq!(ma.len(), khac.len());
    }

    #[test]
    fn luu_va_ap_phien() {
        let (mut tt, _) = TrangThai::moi(p(r"X:\a"));
        tt.them_tab(crate::ViTriAo::MayNay.duong());
        tt.them_tab(p(r"X:\c"));
        tt.bat_tat_chia_doi();
        tt.kich_hoat_ngan(1);
        tt.ngan_hd_mut().di_toi(p(r"X:\phai"));
        tt.chon_tab(1);
        let (ds, hien) = tt.phien();
        assert_eq!(hien, 1);
        assert_eq!(ds[2], TabPhien { trai: p(r"X:\c"), phai: Some(p(r"X:\phai")), hoat_dong: 1 });
        assert_eq!(ds[0].phai, None);

        // Reopening: if the first tab has the same directory, that pane is kept, no re-listing.
        // Mở lại: tab đầu trùng thư mục thì giữ ngăn đó, không liệt kê lại.
        let (mut moi, _) = TrangThai::moi(p(r"X:\a"));
        let ma_dau = moi.cac_ma_ngan()[0];
        let yc = moi.ap_phien(&ds, hien);
        assert_eq!(moi.so_tab(), 3);
        assert_eq!(moi.vi_tri_tab(), 1);
        assert_eq!(moi.cac_ma_ngan()[0], ma_dau);
        let duong: Vec<PathBuf> = yc.iter().map(|y| y.duong_dan.clone()).collect();
        assert_eq!(duong, [crate::ViTriAo::MayNay.duong(), p(r"X:\c"), p(r"X:\phai")]);
        assert_eq!(moi.phien(), (ds.clone(), 1));
        let tab = &moi.cac_tab()[2];
        assert!(tab.chia_doi && tab.hoat_dong == 1);

        // First tab with a different directory: everything is rebuilt.
        // Tab đầu khác thư mục: dựng lại cả.
        let (mut khac, _) = TrangThai::moi(p(r"X:\khac"));
        let yc = khac.ap_phien(&ds, 9);
        assert_eq!(yc.len(), 4);
        assert_eq!(khac.vi_tri_tab(), 2);
        assert!(khac.ap_phien(&[], 0).is_empty());
        assert_eq!(khac.so_tab(), 3);
    }
}
