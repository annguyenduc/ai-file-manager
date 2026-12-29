# Dữ liệu và thay đổi hệ thống

[← README](../../README.md) · [Mục lục tài liệu](../README.md)

## Dữ liệu ứng dụng ghi ra

**Ứng dụng (quyền thường)** chỉ ghi vào thư mục riêng của tài khoản `%LOCALAPPDATA%\QuanLyTep\`: kho hình xem trước (`xem_truoc.sqlite`), chỉ mục tìm cả máy (`chi_muc`), nhật ký hoàn tác (`nhat_ky`), các tab để mở lại (`phien`), cài đặt (`cai_dat.txt`), kiểu xem từng thư mục (`xem_thu_muc.txt`) và đường dẫn đã gõ (`dia_chi_da_go.txt`). Muốn để dữ liệu chỗ khác: `quanlytep.exe --du-lieu "D:\DuLieuQuanLyTep"`. Ứng dụng chỉ ghi registry (HKCU) khi bạn bật *Mở thư mục bằng AI File Manager*.

**Chỉ mục nhanh (chỉ có ở bản cài bằng bộ cài)**:

- `quanlytep_chimuc.exe` chạy nền bằng tác vụ "QuanLyTep ChiMuc" mỗi khi tài khoản đã cài đăng nhập, quyền cao nhất nên không hỏi UAC. Không có cửa sổ, không cần mạng.
- Nó **chỉ đọc tên tệp** của ổ C: (bảng MFT và nhật ký USN), không đọc nội dung tệp, rồi trả lời ô tìm qua một ống có tên chỉ tài khoản của bạn mở được, chỉ cho phép hỏi (không cho ghi gì).
- Dữ liệu ở `C:\ProgramData\QuanLyTep\ChiMuc\` (chỉ quản trị và SYSTEM ghi được, bạn chỉ đọc): `chi_muc_C.bin` (tên tệp của ổ C:), `moc_C.txt`, `nhat_ky.txt` (chỉ số đếm và thời gian, không có tên tệp).
- Khi chỉ mục nhanh trả lời thì phần ổ C: của ô tìm gần như tức thì và chỉ hiện mục bạn có quyền xem; không có, đang lập hay ngừng giữa chừng thì tự quay về chỉ mục thường, không báo lỗi. Trạng thái hiện ở thanh trạng thái và trong bảng chọn ổ (bánh răng trong ô tìm "Cả máy").
- Kiểm chỉ mục nhanh (cửa sổ lệnh thường): `"C:\Program Files\QuanLyTep\quanlytep_chimuc_kiem.exe" trang-thai`

## Mở thư mục bằng AI File Manager thay File Explorer

Mặc định tắt. Bật ở bộ cài, hoặc trong ứng dụng: Cài đặt › Chung › *Mở thư mục bằng Quản lý tệp*. Không cần quyền quản trị, áp ngay, chỉ cho tài khoản của bạn, chỉ ở bản đã cài bằng bộ cài.

Khi bật:

- Nháy đúp thư mục hay ổ đĩa (trên màn hình nền, trong File Explorer) và lệnh "mở thư mục" của ứng dụng khác sẽ mở bằng AI File Manager. Ứng dụng đang mở thì tới tab đang mở sẵn thư mục đó, chưa có mới thêm tab mới.
- Win+E có đặt, nhưng Windows 11 từ bản 26200 trở đi bỏ qua cài đặt này cho Win+E, nên Win+E có thể vẫn mở File Explorer.
- Ứng dụng gọi thẳng `explorer.exe` ("Hiện trong thư mục", "Open with File Explorer"): khi AI File Manager đang chạy, nó nhận ra cửa sổ File Explorer vừa mở, mở thư mục đó ở đây, chọn đúng tệp rồi đóng cửa sổ kia (cửa sổ File Explorer có thể loé lên một thoáng). Chỉ theo dõi sự kiện cửa sổ của Windows, không cài gì vào chương trình khác. Tắt riêng ở Cài đặt › Chung › *Nhận cả thư mục ứng dụng khác mở bằng File Explorer*.
- Không đổi: File Explorer do bạn tự mở (Win+E, thanh tác vụ); thư mục ảo (Thùng rác, Control Panel); mọi thứ khi AI File Manager chưa chạy mà ứng dụng gọi thẳng `explorer.exe`.
- Vẫn mở được File Explorer: trong File Explorer chuột phải thư mục › *Mở trong cửa sổ mới*; hoặc bấm biểu tượng File Explorer trên thanh tác vụ.

Chỉ ghi vào `HKCU\Software\Classes` (Directory, Drive và khoá Win+E). Giá trị cũ được lưu trước khi ghi (`HKCU\Software\QuanLyTep`, giá trị `MoThuMucSaoLuu`); tắt, hoặc gỡ ứng dụng, thì trả lại đúng như cũ. Nếu ứng dụng không mở được khi bạn nháy đúp thư mục, nó tự mở thư mục đó bằng File Explorer.

Rủi ro còn lại: thư mục cài bị xoá tay (không qua gỡ) thì nháy đúp thư mục sẽ báo lỗi không tìm thấy chương trình. Cách chữa, theo thứ tự: (1) cài lại bằng bộ cài, rồi tắt mục này hoặc gỡ ứng dụng cho đúng cách; (2) hoặc trả lại bằng tay: Win+R, gõ `cmd`, Enter, rồi chạy:

```
reg delete "HKCU\Software\Classes\Directory\shell\open" /f
reg delete "HKCU\Software\Classes\Directory\shell" /ve /f
reg delete "HKCU\Software\Classes\Drive\shell\open" /f
reg delete "HKCU\Software\Classes\Drive\shell" /ve /f
reg delete "HKCU\Software\Classes\CLSID\{52205fd8-5dfb-447d-801a-d0b52f2e83e1}" /f
```

Dòng nào báo "unable to find" thì bỏ qua. Không cần quyền quản trị, không cần khởi động lại. (Nếu trước khi bật, một chương trình khác như Files hay Total Commander đã đặt các khoá này, cài lại chương trình đó.)
