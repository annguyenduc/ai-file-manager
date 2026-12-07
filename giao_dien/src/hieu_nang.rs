//! "Performance" of the navigation pane (Quick access mode): a glance at what Task Manager's
//! Performance tab lists: processor, memory, each physical disk, network, each graphics card.
//! One row each: name, value, a thin bar. Clicking a row opens Task Manager.
//!
//! Readings come from Windows itself: `GetSystemTimes` (processor), `GlobalMemoryStatusEx`
//! (memory) and the performance counters (PDH) that Task Manager also reads: disk active time,
//! bytes per second of the network adapters, utilization of the GPU engines. Graphics cards are
//! numbered in DXGI order with the software adapter left out, like Task Manager.
//!
//! Nothing is measured unless the section is on screen: the section's timer asks for a reading
//! every two seconds, a background thread takes it (the counters can take some milliseconds).
//!
//! "Hiệu năng" của ngăn điều hướng (chế độ Truy cập nhanh): nhìn nhanh những gì thẻ Hiệu năng của
//! Trình quản lý tác vụ liệt kê: bộ xử lý, bộ nhớ, từng ổ đĩa vật lý, mạng, từng card đồ hoạ. Mỗi
//! thứ một hàng: tên, giá trị, một thanh mảnh. Bấm một hàng thì mở Trình quản lý tác vụ.
//!
//! Số đo lấy từ chính Windows: `GetSystemTimes` (bộ xử lý), `GlobalMemoryStatusEx` (bộ nhớ) và
//! các bộ đếm hiệu năng (PDH) mà Trình quản lý tác vụ cũng đọc: thời gian hoạt động của ổ đĩa, số
//! byte mỗi giây của các bộ điều hợp mạng, mức dùng của các máy GPU. Card đồ hoạ được đánh số theo
//! thứ tự DXGI, bỏ bộ điều hợp phần mềm, giống Trình quản lý tác vụ.
//!
//! Không đo gì khi khối này không hiện trên màn hình: bộ hẹn giờ của khối xin một lần đo mỗi hai
//! giây, một luồng nền thực hiện (các bộ đếm có thể mất vài mili giây).

use crate::{CuaSo, HieuNangGD, GD};
use loi::ngon_ngu::{la_tieng_viet, tr};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Duration;

/// One reading of the whole machine.
/// Một lần đo cả máy.
#[derive(Default, Debug, Clone, PartialEq)]
pub struct SoDo {
    /// Processor in use, 0..100.
    /// Bộ xử lý đang dùng, 0..100.
    cpu: f64,
    nho_dung: u64,
    nho_tong: u64,
    /// Physical disks: number, drive letters ("C:", "D: E:", may be empty), active time 0..100.
    /// Ổ đĩa vật lý: số thứ tự, các ký tự ổ ("C:", "D: E:", có thể rỗng), thời gian hoạt động 0..100.
    o_dia: Vec<(u32, String, f64)>,
    /// Bytes per second received and sent by all network adapters; `None`: no counter.
    /// Số byte mỗi giây nhận và gửi của mọi bộ điều hợp mạng; `None`: không có bộ đếm.
    mang: Option<(f64, f64)>,
    /// Graphics cards: name (may be empty), utilization 0..100.
    /// Card đồ hoạ: tên (có thể rỗng), mức dùng 0..100.
    gpu: Vec<(String, f64)>,
}

/// One row of the section.
/// Một hàng của khối.
#[derive(Debug, Clone, PartialEq)]
pub struct Dong {
    pub ten: String,
    pub gia_tri: String,
    /// Bar, 0..1; negative: no bar.
    /// Thanh, 0..1; âm: không có thanh.
    pub ti_le: f32,
    pub goi_y: String,
}

// ---------------------------------------------------------------- pure parts
// ---------------------------------------------------------------- phần thuần

/// A `PhysicalDisk` instance: "0 C:" is disk 0 holding C:, "1 D: E:", "2" (no letter). "_Total"
/// and anything else is not a disk.
/// Một thể hiện của `PhysicalDisk`: "0 C:" là ổ 0 chứa C:, "1 D: E:", "2" (không có ký tự ổ).
/// "_Total" và mọi thứ khác không phải ổ đĩa.
fn o_dia_cua(the_hien: &str) -> Option<(u32, String)> {
    let mut p = the_hien.trim().splitn(2, ' ');
    let so = p.next()?.parse().ok()?;
    Some((so, p.next().unwrap_or_default().trim().to_string()))
}

/// A `GPU Engine` instance (`pid_1234_luid_0x00000000_0x0000C2F1_phys_0_eng_3_engtype_3D`): the
/// card it belongs to (its LUID, high and low part) and the engine on that card.
/// Một thể hiện của `GPU Engine` (`pid_1234_luid_0x00000000_0x0000C2F1_phys_0_eng_3_engtype_3D`):
/// card mà nó thuộc về (LUID của card, phần cao và phần thấp) và máy trên card đó.
fn may_gpu_cua(the_hien: &str) -> Option<((u32, u32), &str)> {
    let sau = &the_hien[the_hien.find("luid_")? + "luid_".len()..];
    let mut p = sau.split('_');
    let hex = |s: &str| u32::from_str_radix(s.trim_start_matches("0x").trim_start_matches("0X"), 16).ok();
    let luid = (hex(p.next()?)?, hex(p.next()?)?);
    Some((luid, sau.find("eng_").map(|i| &sau[i..]).unwrap_or_default()))
}

/// Utilization of each card, the way Task Manager counts it: an engine is as busy as all the
/// processes on it together, a card as busy as its busiest engine.
/// Mức dùng của từng card, đếm như Trình quản lý tác vụ: một máy bận bằng tổng mọi tiến trình
/// trên nó, một card bận bằng máy bận nhất của nó.
fn muc_gpu(the_hien: &[(String, f64)]) -> BTreeMap<(u32, u32), f64> {
    let mut theo_may: BTreeMap<((u32, u32), &str), f64> = BTreeMap::new();
    for (ten, v) in the_hien {
        if let Some(khoa) = may_gpu_cua(ten) {
            *theo_may.entry(khoa).or_default() += v.max(0.0);
        }
    }
    let mut ra: BTreeMap<(u32, u32), f64> = BTreeMap::new();
    for ((luid, _), v) in theo_may {
        let o = ra.entry(luid).or_default();
        *o = o.max(v.min(100.0));
    }
    ra
}

/// One decimal, with the decimal mark of the app's language.
/// Một chữ số thập phân, dùng dấu thập phân theo ngôn ngữ của ứng dụng.
fn so1(v: f64) -> String {
    let s = format!("{v:.1}");
    if la_tieng_viet() {
        s.replace('.', ",")
    } else {
        s
    }
}

/// Network speed in bits per second, the unit Task Manager shows.
/// Tốc độ mạng theo bit mỗi giây, đơn vị mà Trình quản lý tác vụ hiện.
fn toc_do(byte_giay: f64) -> String {
    let bit = byte_giay.max(0.0) * 8.0;
    if bit >= 1e9 {
        format!("{} Gb/s", so1(bit / 1e9))
    } else if bit >= 1e6 {
        format!("{} Mb/s", so1(bit / 1e6))
    } else {
        format!("{:.0} kb/s", bit / 1e3)
    }
}

fn phan_tram(v: f64) -> String {
    format!("{:.0}%", v.clamp(0.0, 100.0))
}

/// The rows of one reading.
/// Các hàng của một lần đo.
fn dung_dong(so: &SoDo) -> Vec<Dong> {
    let ti_le = |v: f64| (v / 100.0).clamp(0.0, 1.0) as f32;
    let gb = |b: u64| so1(b as f64 / (1u64 << 30) as f64);
    let mut ra = vec![Dong {
        ten: tr("Processor", "Bộ xử lý").to_string(),
        gia_tri: phan_tram(so.cpu),
        ti_le: ti_le(so.cpu),
        goi_y: tr("Processor in use", "Mức dùng bộ xử lý").to_string(),
    }];
    if so.nho_tong > 0 {
        ra.push(Dong {
            ten: tr("Memory", "Bộ nhớ").to_string(),
            gia_tri: format!("{}/{} GB", gb(so.nho_dung), gb(so.nho_tong)),
            ti_le: (so.nho_dung as f64 / so.nho_tong as f64).clamp(0.0, 1.0) as f32,
            goi_y: loi::trf!("{} of memory in use", "Đang dùng {} bộ nhớ", phan_tram(so.nho_dung as f64 * 100.0 / so.nho_tong as f64)),
        });
    }
    for (i, ky_tu, v) in &so.o_dia {
        ra.push(Dong {
            ten: if ky_tu.is_empty() { loi::trf!("Disk {}", "Ổ đĩa {}", i) } else { loi::trf!("Disk {} ({})", "Ổ đĩa {} ({})", i, ky_tu) },
            gia_tri: phan_tram(*v),
            ti_le: ti_le(*v),
            goi_y: tr("Active time of the disk", "Thời gian hoạt động của ổ đĩa").to_string(),
        });
    }
    if let Some((nhan, gui)) = so.mang {
        ra.push(Dong {
            ten: tr("Network", "Mạng").to_string(),
            gia_tri: format!("↓ {}  ↑ {}", toc_do(nhan), toc_do(gui)),
            ti_le: -1.0,
            goi_y: tr("Received and sent by all network adapters", "Nhận về và gửi đi của mọi bộ điều hợp mạng").to_string(),
        });
    }
    for (i, (ten, v)) in so.gpu.iter().enumerate() {
        ra.push(Dong {
            ten: format!("GPU {i}"),
            gia_tri: phan_tram(*v),
            ti_le: ti_le(*v),
            goi_y: if ten.is_empty() { tr("Graphics card in use", "Mức dùng card đồ hoạ").to_string() } else { ten.clone() },
        });
    }
    ra
}

// ---------------------------------------------------------------- readings from Windows
// ---------------------------------------------------------------- số đo từ Windows

/// Idle time and total time of all processors since boot (100 ns units).
/// Thời gian rảnh và tổng thời gian của mọi bộ xử lý từ lúc khởi động (đơn vị 100 ns).
fn thoi_gian_cpu() -> Option<(u64, u64)> {
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::System::Threading::GetSystemTimes;
    let rong = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    let (mut ranh, mut nhan, mut nguoi_dung) = (rong, rong, rong);
    // SAFETY: three valid out pointers to plain structs.
    // SAFETY: ba con trỏ ra hợp lệ tới các cấu trúc thuần.
    if unsafe { GetSystemTimes(&mut ranh, &mut nhan, &mut nguoi_dung) } == 0 {
        return None;
    }
    let so = |t: FILETIME| (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime);
    // Kernel time includes idle time.
    // Thời gian nhân đã gồm thời gian rảnh.
    Some((so(ranh), so(nhan) + so(nguoi_dung)))
}

/// Memory in use and installed, in bytes.
/// Bộ nhớ đang dùng và tổng bộ nhớ, tính bằng byte.
fn bo_nho() -> Option<(u64, u64)> {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    // SAFETY: plain struct, zeroed then given its size as the API asks.
    // SAFETY: cấu trúc thuần, để 0 rồi đặt kích thước như API yêu cầu.
    unsafe {
        let mut m: MEMORYSTATUSEX = std::mem::zeroed();
        m.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
        (GlobalMemoryStatusEx(&mut m) != 0).then(|| (m.ullTotalPhys.saturating_sub(m.ullAvailPhys), m.ullTotalPhys))
    }
}

/// The performance counters (PDH) of one query: disks, network, GPU engines. A counter this
/// Windows does not have stays 0 and reads as empty.
/// Các bộ đếm hiệu năng (PDH) của một truy vấn: ổ đĩa, mạng, máy GPU. Bộ đếm mà bản Windows này
/// không có thì giữ 0 và đọc ra rỗng.
struct BoDem {
    truy_van: isize,
    o_dia: isize,
    nhan: isize,
    gui: isize,
    gpu: isize,
}

impl BoDem {
    fn mo() -> Option<BoDem> {
        use windows_sys::Win32::System::Performance::{PdhAddEnglishCounterW, PdhOpenQueryW};
        let mut truy_van = 0isize;
        // SAFETY: null data source = live counters; valid out pointer.
        // SAFETY: nguồn dữ liệu null = bộ đếm trực tiếp; con trỏ ra hợp lệ.
        if unsafe { PdhOpenQueryW(std::ptr::null(), 0, &mut truy_van) } != 0 {
            return None;
        }
        // English counter names work on every display language of Windows.
        // Tên bộ đếm tiếng Anh chạy được trên mọi ngôn ngữ hiển thị của Windows.
        let them = |duong: &str| {
            let rong: Vec<u16> = duong.encode_utf16().chain(std::iter::once(0)).collect();
            let mut bo_dem = 0isize;
            // SAFETY: the query handle is live, the path is NUL-terminated, valid out pointer.
            // SAFETY: handle truy vấn còn sống, đường dẫn kết thúc bằng NUL, con trỏ ra hợp lệ.
            if unsafe { PdhAddEnglishCounterW(truy_van, rong.as_ptr(), 0, &mut bo_dem) } == 0 {
                bo_dem
            } else {
                0
            }
        };
        Some(BoDem {
            truy_van,
            o_dia: them(r"\PhysicalDisk(*)\% Idle Time"),
            nhan: them(r"\Network Interface(*)\Bytes Received/sec"),
            gui: them(r"\Network Interface(*)\Bytes Sent/sec"),
            gpu: them(r"\GPU Engine(*)\Utilization Percentage"),
        })
    }

    /// Takes a sample of every counter; rates need two samples.
    /// Lấy một mẫu của mọi bộ đếm; các tốc độ cần hai mẫu.
    fn thu(&self) -> bool {
        // SAFETY: the query handle is live.
        // SAFETY: handle truy vấn còn sống.
        unsafe { windows_sys::Win32::System::Performance::PdhCollectQueryData(self.truy_van) == 0 }
    }

    /// Every instance of one counter with its value from the last two samples.
    /// Mọi thể hiện của một bộ đếm kèm giá trị tính từ hai mẫu gần nhất.
    fn mang(&self, bo_dem: isize) -> Vec<(String, f64)> {
        use windows_sys::Win32::System::Performance::{
            PdhGetFormattedCounterArrayW, PDH_CSTATUS_NEW_DATA, PDH_CSTATUS_VALID_DATA, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_MORE_DATA,
        };
        // PDH_FMT_NOCAP100: a busy multi-engine counter may go over 100; it is capped here instead.
        // PDH_FMT_NOCAP100: bộ đếm nhiều máy khi bận có thể vượt 100; việc chặn làm ở đây.
        const DINH_DANG: u32 = PDH_FMT_DOUBLE | 0x8000;
        if bo_dem == 0 {
            return Vec::new();
        }
        let (mut byte, mut so) = (0u32, 0u32);
        // SAFETY: asks only for the size (null buffer, size 0).
        // SAFETY: chỉ hỏi kích thước (vùng đệm null, cỡ 0).
        let kq = unsafe { PdhGetFormattedCounterArrayW(bo_dem, DINH_DANG, &mut byte, &mut so, std::ptr::null_mut()) };
        if kq != PDH_MORE_DATA || byte == 0 {
            return Vec::new();
        }
        // u64 storage: the items hold pointers and doubles, so they need 8-byte alignment.
        // Lưu bằng u64: các mục chứa con trỏ và số thực kép nên cần căn 8 byte.
        let mut dem = vec![0u64; byte as usize / 8 + 1];
        let muc = dem.as_mut_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>();
        // SAFETY: the buffer is at least `byte` bytes and aligned for the items.
        // SAFETY: vùng đệm dài ít nhất `byte` byte và căn đúng cho các mục.
        if unsafe { PdhGetFormattedCounterArrayW(bo_dem, DINH_DANG, &mut byte, &mut so, muc) } != 0 {
            // The set of instances grew in between: the next reading gets it.
            // Tập thể hiện vừa lớn lên giữa hai lời gọi: lần đo sau sẽ lấy được.
            return Vec::new();
        }
        (0..so as usize)
            .filter_map(|i| {
                // SAFETY: PDH filled `so` items; each name is a NUL-terminated string inside the
                // same buffer, which lives until the end of this function.
                // SAFETY: PDH đã ghi `so` mục; mỗi tên là chuỗi kết thúc bằng NUL nằm trong chính
                // vùng đệm, vùng này sống tới hết hàm.
                unsafe {
                    let m = &*muc.add(i);
                    if m.FmtValue.CStatus != PDH_CSTATUS_VALID_DATA && m.FmtValue.CStatus != PDH_CSTATUS_NEW_DATA {
                        return None;
                    }
                    let mut dai = 0usize;
                    while *m.szName.add(dai) != 0 {
                        dai += 1;
                    }
                    Some((String::from_utf16_lossy(std::slice::from_raw_parts(m.szName, dai)), m.FmtValue.Anonymous.doubleValue))
                }
            })
            .collect()
    }
}

impl Drop for BoDem {
    fn drop(&mut self) {
        // SAFETY: closes the query this value owns, once (its counters go with it).
        // SAFETY: đóng truy vấn do giá trị này giữ, một lần (các bộ đếm của nó đi theo).
        unsafe {
            windows_sys::Win32::System::Performance::PdhCloseQuery(self.truy_van);
        }
    }
}

/// The graphics cards in DXGI order, software adapters left out: LUID (high, low part) and name.
/// Empty when DXGI cannot be asked. `dxgi.dll` is loaded here, not at startup.
/// Các card đồ hoạ theo thứ tự DXGI, bỏ bộ điều hợp phần mềm: LUID (phần cao, phần thấp) và tên.
/// Rỗng khi không hỏi được DXGI. `dxgi.dll` được nạp ở đây, không phải lúc khởi động.
fn card_do_hoa() -> Vec<((u32, u32), String)> {
    use std::ffi::c_void;
    use windows_sys::core::GUID;
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

    /// `DXGI_ADAPTER_DESC1` (dxgi.h).
    #[repr(C)]
    struct MoTa {
        ten: [u16; 128],
        hang: u32,
        thiet_bi: u32,
        he_con: u32,
        ban: u32,
        nho_hinh: usize,
        nho_he_thong: usize,
        nho_chung: usize,
        luid_thap: u32,
        luid_cao: i32,
        co: u32,
    }
    /// `DXGI_ADAPTER_FLAG_SOFTWARE`.
    const PHAN_MEM: u32 = 2;
    /// IID_IDXGIFactory1.
    const IID: GUID = GUID::from_u128(0x770aae78_f26f_4dba_a829_253c83d1b387);
    // Slots in the COM method tables (IUnknown 0..2, IDXGIObject 3..6, then the interface's own).
    // Vị trí trong bảng phương thức COM (IUnknown 0..2, IDXGIObject 3..6, rồi tới của chính giao diện).
    const RELEASE: usize = 2;
    const ENUM_ADAPTERS1: usize = 12;
    const GET_DESC1: usize = 10;

    type TaoNhaMay = unsafe extern "system" fn(*const GUID, *mut *mut c_void) -> i32;
    type Release = unsafe extern "system" fn(*mut c_void) -> u32;
    type EnumAdapters1 = unsafe extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> i32;
    type GetDesc1 = unsafe extern "system" fn(*mut c_void, *mut MoTa) -> i32;

    /// The method in slot `so` of a COM object's table.
    /// Phương thức ở vị trí `so` trong bảng của một đối tượng COM.
    unsafe fn phuong_thuc(doi_tuong: *mut c_void, so: usize) -> *const c_void {
        // SAFETY: the caller passes a live COM object; its first field points to the method table.
        // SAFETY: nơi gọi đưa vào một đối tượng COM còn sống; trường đầu của nó trỏ tới bảng phương thức.
        unsafe { *(*doi_tuong.cast::<*const *const c_void>()).add(so) }
    }

    let mut ra = Vec::new();
    let ten_dll: Vec<u16> = "dxgi.dll\0".encode_utf16().collect();
    // SAFETY: `CreateDXGIFactory1`, `IDXGIFactory1::EnumAdapters1`, `IDXGIAdapter1::GetDesc1` and
    // `Release` are called with the signatures and table slots dxgi.h declares; every object
    // obtained is released exactly once; `MoTa` has the layout of `DXGI_ADAPTER_DESC1`.
    // SAFETY: `CreateDXGIFactory1`, `IDXGIFactory1::EnumAdapters1`, `IDXGIAdapter1::GetDesc1` và
    // `Release` được gọi đúng chữ ký và vị trí bảng mà dxgi.h khai báo; mỗi đối tượng lấy được
    // được giải phóng đúng một lần; `MoTa` có bố cục của `DXGI_ADAPTER_DESC1`.
    unsafe {
        let dll = LoadLibraryW(ten_dll.as_ptr());
        if dll.is_null() {
            return ra;
        }
        let Some(ham) = GetProcAddress(dll, c"CreateDXGIFactory1".as_ptr().cast()) else { return ra };
        let tao: TaoNhaMay = std::mem::transmute(ham);
        let mut nha_may: *mut c_void = std::ptr::null_mut();
        if tao(&IID, &mut nha_may) < 0 || nha_may.is_null() {
            return ra;
        }
        let liet_ke: EnumAdapters1 = std::mem::transmute(phuong_thuc(nha_may, ENUM_ADAPTERS1));
        for i in 0..16 {
            let mut card: *mut c_void = std::ptr::null_mut();
            if liet_ke(nha_may, i, &mut card) < 0 || card.is_null() {
                break;
            }
            let mo_ta: GetDesc1 = std::mem::transmute(phuong_thuc(card, GET_DESC1));
            let mut m: MoTa = std::mem::zeroed();
            if mo_ta(card, &mut m) >= 0 && m.co & PHAN_MEM == 0 {
                let dai = m.ten.iter().position(|&c| c == 0).unwrap_or(m.ten.len());
                ra.push(((m.luid_cao as u32, m.luid_thap), String::from_utf16_lossy(&m.ten[..dai]).trim().to_string()));
            }
            let nha: Release = std::mem::transmute(phuong_thuc(card, RELEASE));
            nha(card);
        }
        let nha: Release = std::mem::transmute(phuong_thuc(nha_may, RELEASE));
        nha(nha_may);
    }
    ra
}

/// Takes the readings; lives on the measuring thread.
/// Thực hiện các lần đo; sống trên luồng đo.
struct MayDo {
    cpu_truoc: Option<(u64, u64)>,
    bo_dem: Option<BoDem>,
    card: Vec<((u32, u32), String)>,
}

impl MayDo {
    fn moi() -> MayDo {
        let may = MayDo { cpu_truoc: thoi_gian_cpu(), bo_dem: BoDem::mo(), card: card_do_hoa() };
        if let Some(b) = &may.bo_dem {
            b.thu();
        }
        may
    }

    fn do_mot_lan(&mut self) -> SoDo {
        let mut so = SoDo::default();
        let cpu = thoi_gian_cpu();
        if let (Some((ranh_0, tong_0)), Some((ranh_1, tong_1))) = (self.cpu_truoc, cpu) {
            let tong = tong_1.saturating_sub(tong_0);
            if tong > 0 {
                so.cpu = (100.0 * (1.0 - ranh_1.saturating_sub(ranh_0) as f64 / tong as f64)).clamp(0.0, 100.0);
            }
        }
        self.cpu_truoc = cpu;
        if let Some((dung, tong)) = bo_nho() {
            (so.nho_dung, so.nho_tong) = (dung, tong);
        }
        let Some(b) = self.bo_dem.as_ref().filter(|b| b.thu()) else { return so };
        so.o_dia = b.mang(b.o_dia).iter().filter_map(|(ten, ranh)| o_dia_cua(ten).map(|(i, ky_tu)| (i, ky_tu, (100.0 - ranh).clamp(0.0, 100.0)))).collect();
        so.o_dia.sort_by_key(|o| o.0);
        if b.nhan != 0 && b.gui != 0 {
            let tong = |bo_dem| b.mang(bo_dem).iter().map(|(_, v)| v.max(0.0)).sum::<f64>();
            so.mang = Some((tong(b.nhan), tong(b.gui)));
        }
        let muc = muc_gpu(&b.mang(b.gpu));
        so.gpu = if self.card.is_empty() {
            muc.values().map(|v| (String::new(), *v)).collect()
        } else {
            self.card.iter().map(|(luid, ten)| (ten.clone(), muc.get(luid).copied().unwrap_or(0.0))).collect()
        };
        so
    }
}

// ---------------------------------------------------------------- the section in the pane
// ---------------------------------------------------------------- khối trong ngăn

thread_local! {
    static HANG: Rc<VecModel<HieuNangGD>> = Rc::new(VecModel::default());
    static GUI: RefCell<Option<Sender<()>>> = const { RefCell::new(None) };
    /// Screenshot scripts put made-up rows: real readings stop.
    /// Kịch bản chụp ảnh đặt các hàng bịa: ngừng đo thật.
    static GIA: Cell<bool> = const { Cell::new(false) };
    static LAN_CUOI: RefCell<Option<SoDo>> = const { RefCell::new(None) };
}

fn ve(so: &SoDo) {
    let ds: Vec<HieuNangGD> = dung_dong(so).into_iter().map(|d| HieuNangGD { ten: d.ten.into(), gia_tri: d.gia_tri.into(), ti_le: d.ti_le, goi_y: d.goi_y.into() }).collect();
    HANG.with(|m| {
        if m.row_count() == ds.len() {
            for (i, d) in ds.into_iter().enumerate() {
                if m.row_data(i).as_ref() != Some(&d) {
                    m.set_row_data(i, d);
                }
            }
        } else {
            m.set_vec(ds);
        }
    });
}

fn dat(so: SoDo) {
    ve(&so);
    LAN_CUOI.with(|l| *l.borrow_mut() = Some(so));
}

/// Wires the section of the navigation pane.
/// Nối khối của ngăn điều hướng.
pub fn noi(ui: &CuaSo) {
    let gd = ui.global::<GD>();
    HANG.with(|m| gd.set_hieu_nang(ModelRc::from(m.clone())));
    gd.on_nhip_hieu_nang(nhip);
    gd.on_mo_quan_ly_tac_vu(|| crate::cong_cu::chay_ma("quan_ly_tac_vu"));
}

/// Language changed: the rows' texts are made here.
/// Đổi ngôn ngữ: chữ trên các hàng được tạo ở đây.
pub fn doi_ngon_ngu() {
    LAN_CUOI.with(|l| {
        if let Some(so) = l.borrow().as_ref() {
            ve(so);
        }
    });
}

/// The section is on screen and asks for a reading (its timer, every two seconds).
/// Khối đang hiện trên màn hình và xin một lần đo (bộ hẹn giờ của nó, hai giây một lần).
fn nhip() {
    if GIA.get() {
        return;
    }
    GUI.with(|g| {
        let mut g = g.borrow_mut();
        if g.as_ref().is_none_or(|gui| gui.send(()).is_err()) {
            let (gui, nhan) = channel::<()>();
            let duoc = std::thread::Builder::new().name("hieu_nang".into()).spawn(move || luong_do(nhan)).is_ok();
            *g = duoc.then(|| {
                let _ = gui.send(());
                gui
            });
        }
    });
}

fn luong_do(nhan: Receiver<()>) {
    let mut may = MayDo::moi();
    // The first reading needs a little time between its two samples.
    // Lần đo đầu cần một chút thời gian giữa hai mẫu của nó.
    std::thread::sleep(Duration::from_millis(500));
    while nhan.recv().is_ok() {
        while nhan.try_recv().is_ok() {}
        let so = may.do_mot_lan();
        // Made-up rows put meanwhile (screenshot scripts) stay.
        // Các hàng bịa vừa được đặt trong lúc đó (kịch bản chụp ảnh) thì giữ nguyên.
        let dat_neu_that = move || {
            if !GIA.get() {
                dat(so);
            }
        };
        if slint::invoke_from_event_loop(dat_neu_that).is_err() {
            break;
        }
    }
}

/// Screenshot scripts: fixed, made-up rows instead of this PC's readings.
/// Kịch bản chụp ảnh: các hàng bịa cố định thay cho số đo của máy này.
pub fn dat_gia() {
    GIA.set(true);
    dat(SoDo {
        cpu: 12.0,
        nho_dung: 9 << 30,
        nho_tong: 32 << 30,
        o_dia: vec![(0, "C:".into(), 3.0), (1, "D:".into(), 0.0)],
        mang: Some((1.5e5, 4.0e4)),
        gpu: vec![("GPU".into(), 8.0)],
    });
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn doc_the_hien_o_dia() {
        assert_eq!(o_dia_cua("0 C:"), Some((0, "C:".to_string())));
        assert_eq!(o_dia_cua("1 D: E:"), Some((1, "D: E:".to_string())));
        assert_eq!(o_dia_cua("3"), Some((3, String::new())));
        assert_eq!(o_dia_cua("_Total"), None);
        assert_eq!(o_dia_cua(""), None);
    }

    #[test]
    fn gpu_tinh_nhu_trinh_quan_ly_tac_vu() {
        let ds = |v: &[(&str, f64)]| v.iter().map(|(t, x)| (t.to_string(), *x)).collect::<Vec<_>>();
        let muc = muc_gpu(&ds(&[
            // Card A: two processes on the 3D engine add up; the decoder is busier alone.
            // Card A: hai tiến trình trên máy 3D cộng lại; máy giải mã một mình bận hơn.
            ("pid_10_luid_0x00000000_0x0000C2F1_phys_0_eng_0_engtype_3D", 20.0),
            ("pid_11_luid_0x00000000_0x0000C2F1_phys_0_eng_0_engtype_3D", 15.0),
            ("pid_10_luid_0x00000000_0x0000C2F1_phys_0_eng_3_engtype_VideoDecode", 50.0),
            // Card B: over 100 is capped.
            // Card B: vượt 100 thì chặn lại.
            ("pid_12_luid_0x00000001_0x0000AAAA_phys_0_eng_0_engtype_3D", 80.0),
            ("pid_13_luid_0x00000001_0x0000AAAA_phys_0_eng_0_engtype_3D", 70.0),
            ("khong_phai_gpu", 99.0),
        ]));
        assert_eq!(muc.len(), 2);
        assert_eq!(muc[&(0, 0xC2F1)], 50.0);
        assert_eq!(muc[&(1, 0xAAAA)], 100.0);
        assert_eq!(may_gpu_cua("pid_1_luid_0xZZ_0x1_phys_0_eng_0_engtype_3D"), None);
    }

    #[test]
    fn chu_cua_cac_hang() {
        assert_eq!(phan_tram(12.4), "12%");
        assert_eq!(phan_tram(250.0), "100%");
        assert_eq!(toc_do(100.0), "1 kb/s");
        assert!(toc_do(1.0e6).ends_with(" Mb/s") && toc_do(1.0e6).starts_with('8'), "{}", toc_do(1.0e6));
        assert!(toc_do(2.0e8).ends_with(" Gb/s"), "{}", toc_do(2.0e8));
        let ds = dung_dong(&SoDo {
            cpu: 33.3,
            nho_dung: 8 << 30,
            nho_tong: 16 << 30,
            o_dia: vec![(0, "C:".into(), 5.0), (2, String::new(), 0.0)],
            mang: Some((0.0, 0.0)),
            gpu: vec![("Card thử".into(), 40.0), (String::new(), 0.0)],
        });
        assert_eq!(ds.len(), 7);
        assert_eq!(ds[0].gia_tri, "33%");
        assert!((ds[0].ti_le - 0.333).abs() < 1e-6);
        assert!((ds[1].ti_le - 0.5).abs() < 1e-6);
        assert!(ds[1].gia_tri.ends_with("/16.0 GB") || ds[1].gia_tri.ends_with("/16,0 GB"), "{}", ds[1].gia_tri);
        assert!(ds[2].ten.ends_with("0 (C:)") && ds[3].ten.ends_with(" 2"), "{} | {}", ds[2].ten, ds[3].ten);
        // The network row has no bar.
        // Hàng mạng không có thanh.
        assert!(ds[4].ti_le < 0.0 && ds[4].gia_tri.contains('↓') && ds[4].gia_tri.contains('↑'));
        assert_eq!((ds[5].ten.as_str(), ds[5].goi_y.as_str(), ds[6].ten.as_str()), ("GPU 0", "Card thử", "GPU 1"));
        assert!(!ds[6].goi_y.is_empty());
        // A PC without the counters still shows processor and memory.
        // Máy không có các bộ đếm vẫn hiện bộ xử lý và bộ nhớ.
        assert_eq!(dung_dong(&SoDo { nho_tong: 1 << 30, ..SoDo::default() }).len(), 2);
    }

    #[test]
    fn do_that_tren_may_nay() {
        // Reads this PC for real: processor and memory must always come back sensible.
        // Đo thật trên máy này: bộ xử lý và bộ nhớ lúc nào cũng phải ra số hợp lý.
        let mut may = MayDo::moi();
        std::thread::sleep(Duration::from_millis(300));
        let so = may.do_mot_lan();
        assert!((0.0..=100.0).contains(&so.cpu), "{so:?}");
        assert!(so.nho_tong > 0 && so.nho_dung <= so.nho_tong, "{so:?}");
        assert!(so.o_dia.iter().all(|o| (0.0..=100.0).contains(&o.2)), "{so:?}");
        assert!(so.gpu.iter().all(|g| (0.0..=100.0).contains(&g.1)), "{so:?}");
        println!("{so:?}");
    }
}
