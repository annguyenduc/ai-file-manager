//! Gập tên để so khớp: chữ thường, bỏ dấu tiếng Việt.
//!
//! Dùng đúng hàm `loi::bo_dau::gap` của lõi để ô tìm của ứng dụng và chỉ mục
//! cho cùng một kết quả. Tên toàn ASCII (phần lớn tên trên ổ hệ thống) đi
//! đường nhanh, không cấp phát.

/// Gập `ten` (UTF-8) rồi thêm vào `dich`, kết thúc bằng byte 0.
pub fn gap_vao(dich: &mut Vec<u8>, ten: &[u8]) {
    if ten.is_ascii() {
        dich.extend(ten.iter().map(|b| b.to_ascii_lowercase()));
    } else {
        let s = String::from_utf8_lossy(ten);
        dich.extend_from_slice(loi::bo_dau::gap(&s).as_bytes());
    }
    dich.push(0);
}

impl crate::cay::Cay {
    /// Dựng khối tên đã gập từ khối tên gốc, chia nhiều luồng theo khúc mục.
    /// Gọi sau khi lập hoặc nạp cây (khi `gap` còn rỗng).
    pub fn dung_gap(&mut self) {
        let n = self.vt_ten.len();
        let so_luong = std::thread::available_parallelism().map(|v| v.get()).unwrap_or(4).clamp(1, 16);
        let khuc = n.div_ceil(so_luong).max(1 << 16);
        let blob = &self.blob;
        let vt_ten = &self.vt_ten;
        let phan: Vec<(Vec<u8>, Vec<u32>)> = std::thread::scope(|s| {
            let cac: Vec<_> = (0..n)
                .step_by(khuc)
                .map(|a| {
                    let b = (a + khuc).min(n);
                    s.spawn(move || {
                        let mut g = Vec::with_capacity(blob.len() / n.max(1) * (b - a) + 64);
                        let mut vt = Vec::with_capacity(b - a);
                        for e in a..b {
                            vt.push(g.len() as u32);
                            let o = vt_ten[e];
                            if o == crate::cay::KHONG {
                                g.push(0);
                                continue;
                            }
                            let o = o as usize;
                            let j = memchr::memchr(0, &blob[o..]).unwrap_or(blob.len() - o);
                            gap_vao(&mut g, &blob[o..o + j]);
                        }
                        (g, vt)
                    })
                })
                .collect();
            cac.into_iter().map(|h| h.join().expect("luồng gập tên")).collect()
        });
        let tong: usize = phan.iter().map(|p| p.0.len()).sum();
        let mut gap = Vec::with_capacity(tong + tong / 16);
        let mut vt_gap = Vec::with_capacity(n + n / 32);
        for (g, vt) in phan {
            let nen = gap.len() as u32;
            vt_gap.extend(vt.into_iter().map(|v| v + nen));
            gap.extend_from_slice(&g);
        }
        self.gap = gap;
        self.vt_gap = vt_gap;
    }
}

/// Tách truy vấn thành các từ đã gập, bỏ từ rỗng và từ trùng; từ dài trước.
pub fn tach_tu(truy_van: &str) -> Vec<Vec<u8>> {
    let gap = loi::bo_dau::gap(truy_van);
    let mut tu: Vec<Vec<u8>> = Vec::new();
    for t in gap.split_whitespace() {
        let t = t.as_bytes().to_vec();
        if !tu.contains(&t) {
            tu.push(t);
        }
    }
    // Từ dài nhất đi đầu: dùng nó để quét khối tên, các từ còn lại kiểm trên từng tên.
    tu.sort_by(|a, b| b.len().cmp(&a.len()));
    // Từ nằm trọn trong từ khác thì thừa.
    let mut gon: Vec<Vec<u8>> = Vec::new();
    for t in tu {
        if !gon.iter().any(|g| memchr::memmem::find(g, &t).is_some()) {
            gon.push(t);
        }
    }
    gon
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn gap_ascii_va_co_dau() {
        let mut v = Vec::new();
        gap_vao(&mut v, "ReadMe.TXT".as_bytes());
        gap_vao(&mut v, "Báo Cáo TIẾN ĐỘ.docx".as_bytes());
        assert_eq!(v, b"readme.txt\0bao cao tien do.docx\0");
    }

    #[test]
    fn tach_tu_gon() {
        let t = tach_tu("  Báo   cáo báo  ");
        assert_eq!(t, vec![b"bao".to_vec(), b"cao".to_vec()]);
        let t = tach_tu("tiến tiến độ ti");
        assert_eq!(t, vec![b"tien".to_vec(), b"do".to_vec()]);
        assert!(tach_tu("   ").is_empty());
    }
}
