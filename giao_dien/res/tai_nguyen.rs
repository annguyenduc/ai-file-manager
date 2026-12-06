// Hand-built .res resource file (Windows binary format), passed straight to
// the MSVC linker (link.exe accepts .res files). No rc.exe needed, no extra
// crate. Shared by the build.rs of giao_dien (quanlytep.exe) and bo_cai
// (the installer) via `include!`.
//
// Contents: the images of the .ico file (RT_ICON 1..n), the icon group (RT_GROUP_ICON 1),
// version info (RT_VERSION 1), and the manifest (RT_MANIFEST 1) if present.
// Tệp tài nguyên .res (định dạng nhị phân của Windows) dựng bằng tay, đưa
// thẳng cho trình liên kết MSVC (link.exe nhận tệp .res). Không cần rc.exe,
// không thêm crate nào. Dùng chung cho build.rs của giao_dien (quanlytep.exe)
// và bo_cai (bộ cài) bằng `include!`.
//
// Gồm: các ảnh của tệp .ico (RT_ICON 1..n), nhóm biểu tượng (RT_GROUP_ICON 1),
// thông tin phiên bản (RT_VERSION 1), và manifest (RT_MANIFEST 1) nếu có.

const RT_ICON: u16 = 3;
const RT_GROUP_ICON: u16 = 14;
const RT_VERSION: u16 = 16;
const RT_MANIFEST: u16 = 24;
/// Vietnamese.
/// Tiếng Việt.
const NGON_NGU: u16 = 0x042A;

fn u16le(v: &mut Vec<u8>, x: u16) {
    v.extend_from_slice(&x.to_le_bytes());
}
fn u32le(v: &mut Vec<u8>, x: u32) {
    v.extend_from_slice(&x.to_le_bytes());
}
fn dem4(v: &mut Vec<u8>) {
    while v.len() % 4 != 0 {
        v.push(0);
    }
}

/// One resource entry (type and name are numbers).
/// Một mục tài nguyên (loại và tên là số).
fn muc(ra: &mut Vec<u8>, loai: u16, ten: u16, ngon_ngu: u16, du_lieu: &[u8]) {
    u32le(ra, du_lieu.len() as u32);
    u32le(ra, 32);
    u16le(ra, 0xFFFF);
    u16le(ra, loai);
    u16le(ra, 0xFFFF);
    u16le(ra, ten);
    u32le(ra, 0); // DataVersion
    u16le(ra, 0x1030); // MOVEABLE | PURE | DISCARDABLE
    u16le(ra, ngon_ngu);
    u32le(ra, 0); // Version
    u32le(ra, 0); // Characteristics
    ra.extend_from_slice(du_lieu);
    dem4(ra);
}

/// A .res file from an .ico file, the version strings (key, value), a version in
/// "a.b.c" form, and a manifest (if any).
/// Tệp .res từ tệp .ico, các chuỗi phiên bản (khoá, giá trị), phiên bản dạng
/// "a.b.c", và manifest (nếu có).
fn tai_nguyen(ico: &[u8], chuoi_phien_ban: &[(&str, &str)], ban: &str, manifest: Option<&str>) -> Vec<u8> {
    let mut ra = Vec::new();
    // Empty entry at the start of the file, marking a 32-bit .res file.
    // Mục rỗng đầu tệp, đánh dấu tệp .res 32 bit.
    ra.extend_from_slice(&[0, 0, 0, 0, 0x20, 0, 0, 0, 0xFF, 0xFF, 0, 0, 0xFF, 0xFF, 0, 0]);
    ra.extend_from_slice(&[0u8; 16]);

    let so = u16::from_le_bytes([ico[4], ico[5]]) as usize;
    let mut nhom = Vec::new();
    u16le(&mut nhom, 0);
    u16le(&mut nhom, 1);
    u16le(&mut nhom, so as u16);
    for i in 0..so {
        let m = &ico[6 + 16 * i..6 + 16 * (i + 1)];
        let dai = u32::from_le_bytes([m[8], m[9], m[10], m[11]]) as usize;
        let vt = u32::from_le_bytes([m[12], m[13], m[14], m[15]]) as usize;
        let id = (i + 1) as u16;
        muc(&mut ra, RT_ICON, id, NGON_NGU, &ico[vt..vt + dai]);
        nhom.extend_from_slice(&m[..12]); // width, height, color count, reserved, planes, bit count, size / rộng, cao, số màu, dự trữ, mặt phẳng, bit, cỡ
        u16le(&mut nhom, id);
    }
    muc(&mut ra, RT_GROUP_ICON, 1, NGON_NGU, &nhom);
    muc(&mut ra, RT_VERSION, 1, NGON_NGU, &phien_ban(ban, chuoi_phien_ban));
    if let Some(m) = manifest {
        // Neutral language, as rc.exe writes the manifest; ID 1 = CREATEPROCESS_MANIFEST_RESOURCE_ID.
        // Ngôn ngữ trung tính như rc.exe ghi manifest; ID 1 = CREATEPROCESS_MANIFEST_RESOURCE_ID.
        muc(&mut ra, RT_MANIFEST, 1, 0, m.as_bytes());
    }
    ra
}

fn utf16z(s: &str) -> Vec<u8> {
    let mut v = Vec::new();
    for c in s.encode_utf16().chain(std::iter::once(0)) {
        u16le(&mut v, c);
    }
    v
}

/// One VS_VERSIONINFO block: wLength, wValueLength, wType, key, value, child blocks.
/// Một khối của VS_VERSIONINFO: wLength, wValueLength, wType, khoá, giá trị, các khối con.
fn khoi(khoa: &str, gia_tri: &[u8], do_dai_gia_tri: u16, kieu: u16, con: &[Vec<u8>]) -> Vec<u8> {
    let mut v = vec![0, 0];
    u16le(&mut v, do_dai_gia_tri);
    u16le(&mut v, kieu);
    v.extend_from_slice(&utf16z(khoa));
    dem4(&mut v);
    v.extend_from_slice(gia_tri);
    for c in con {
        dem4(&mut v);
        v.extend_from_slice(c);
    }
    let dai = v.len() as u16;
    v[..2].copy_from_slice(&dai.to_le_bytes());
    v
}

fn chuoi(khoa: &str, gia_tri: &str) -> Vec<u8> {
    let g = utf16z(gia_tri);
    khoi(khoa, &g, (g.len() / 2) as u16, 1, &[])
}

fn phien_ban(ban: &str, chuoi_phien_ban: &[(&str, &str)]) -> Vec<u8> {
    let so: Vec<u32> = ban.split('.').map(|s| s.parse().unwrap_or(0)).collect();
    let (lon, nho, va) = (so[0], so.get(1).copied().unwrap_or(0), so.get(2).copied().unwrap_or(0));
    let mut co_dinh = Vec::new();
    for x in [
        0xFEEF_04BD,
        0x0001_0000,
        (lon << 16) | nho,
        va << 16,
        (lon << 16) | nho,
        va << 16,
        0x3F,
        0,
        0x0004_0004, // VOS_NT_WINDOWS32
        1,           // VFT_APP
        0,
        0,
        0,
    ] {
        u32le(&mut co_dinh, x);
    }
    let con: Vec<Vec<u8>> = chuoi_phien_ban.iter().map(|(k, v)| chuoi(k, v)).collect();
    let bang = khoi("042A04B0", &[], 0, 1, &con);
    let chuoi_tep = khoi("StringFileInfo", &[], 0, 1, &[bang]);
    let mut dich = Vec::new();
    u16le(&mut dich, NGON_NGU);
    u16le(&mut dich, 0x04B0);
    let bien = khoi("VarFileInfo", &[], 0, 1, &[khoi("Translation", &dich, 4, 0, &[])]);
    khoi("VS_VERSION_INFO", &co_dinh, co_dinh.len() as u16, 0, &[chuoi_tep, bien])
}
