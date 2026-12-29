# Dựng từ mã nguồn

[← README](../../README.md) · [Mục lục tài liệu](../README.md)

## Dựng từ mã nguồn

Cần: Windows 10/11 x64, [Rust](https://rustup.rs) (stable, bộ MSVC) và Visual Studio Build Tools (gói C++). Python 3 tuỳ chọn (lập danh sách giấy phép bên thứ ba khi đóng gói).

```powershell
git clone https://github.com/gabeohp91/ai-file-manager.git
cd ai-file-manager
cargo build --release --workspace       # dựng mọi crate
cargo test  --workspace --release       # chạy bộ kiểm thử
.\target\release\quanlytep.exe          # chạy ứng dụng
.\dong_goi\dong_goi.ps1                 # đóng gói setup.exe và win64.zip (sau cargo build --release)
```

Lần dựng release đầu khá lâu. Dựng bản để phát hành thì dùng `.\dong_goi\dung_phat_hanh.ps1`: dựng, bỏ đường dẫn của máy bạn khỏi tệp chạy, rồi đóng gói.

## Cấu trúc mã nguồn

Tên crate, module, hàm, biến bằng tiếng Việt; chú thích trong mã đang được chuyển sang song ngữ (tiếng Anh trên, tiếng Việt dưới). Chuỗi hiện cho người dùng viết bằng tiếng Anh trong tệp `.slint` (`@tr(...)`), bản dịch tiếng Việt được gói vào khi dựng.

| Crate | Vai trò |
|---|---|
| `loi` | lõi: liệt kê thư mục, thao tác tệp, nhật ký hoàn tác, cài đặt |
| `giao_dien` | giao diện Slint và tệp chạy `quanlytep` (`THIET_KE.md` là luật thiết kế) |
| `tim` | tìm kiếm: phân tích câu tìm, chỉ mục cả máy, client chỉ mục nhanh |
| `quy_tac` | quy tắc: chuẩn hoá tên, đồng bộ tên, dọn rác, kế hoạch có hoàn tác |
| `xem_truoc` | kho hình xem trước (SQLite) |
| `agent_lon` | khung Agent: nói chuyện với CLI `claude` / `agy` |
| `chi_muc_nen` | dịch vụ chỉ mục nhanh (MFT + USN, ống có tên) và công cụ kiểm |
| `bo_cai` | bộ cài wizard và bộ gỡ |
| `tich_hop` | tích hợp shell Windows (mở thư mục, menu chuột phải) |
| `dong_goi` | script đóng gói (`dong_goi.ps1`), hướng dẫn (`DOC_TRUOC.txt`) |
| `thu_nghiem` | script thử và chẩn đoán |
