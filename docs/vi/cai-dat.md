# Cài đặt, chạy và gỡ bỏ

[← README](../../README.md) · [Mục lục tài liệu](../README.md)

> Trong Windows (menu Start, Ứng dụng đã cài đặt) và trong giao diện tiếng Việt, phần mềm hiện tên **Quản lý tệp**; tệp chương trình là `quanlytep.exe`.

## Tải về và cài đặt

Tải ở [trang Releases](https://github.com/gabeohp91/ai-file-manager/releases/latest). Chọn một trong hai:

### a) Trình cài đặt `AIFileManager-1.6.0-setup.exe` (nên dùng)

Nháy đúp tệp. Windows hỏi quyền quản trị (UAC) đúng một lần. Các trang:

1. Chào mừng (đóng AI File Manager nếu đang mở).
2. Giấy phép: đánh dấu đồng ý mới đi tiếp được.
3. Nơi cài: mặc định `C:\Program Files\QuanLyTep`. Chọn nơi khác thì thư mục phải mới hoặc trống; bộ cài khoá quyền để chỉ quản trị ghi được.
4. Thành phần và tuỳ chọn:
   - Chỉ mục nhanh (mặc định bật, xem [Dữ liệu ứng dụng ghi ra](du-lieu.md#dữ-liệu-ứng-dụng-ghi-ra));
   - Lối tắt trong menu Start (mặc định bật, cho mọi tài khoản);
   - Lối tắt trên màn hình nền (mặc định tắt);
   - *Dùng Quản lý tệp để mở thư mục thay File Explorer* (mặc định tắt, xem [Dữ liệu và thay đổi hệ thống](du-lieu.md#mở-thư-mục-bằng-ai-file-manager-thay-file-explorer));
   - Mở ứng dụng sau khi cài.
5. Sẵn sàng: tóm tắt mọi lựa chọn. Bấm Cài đặt.
6. Đang cài: có thanh tiến độ. Bấm Huỷ thì mọi việc đã làm được trả lại.
7. Xong: có ô "Mở Quản lý tệp" và "Xem hướng dẫn".

Enter là nút chính (Tiếp / Cài đặt), Esc là Huỷ.

Cài xong có `quanlytep.exe` (ứng dụng), `quanlytep_chimuc.exe` (chỉ mục nhanh), `quanlytep_chimuc_kiem.exe` (công cụ kiểm chỉ mục), `go_cai_dat.exe` (bộ gỡ, bảo trì), hướng dẫn, giấy phép, và mục "Quản lý tệp" trong Cài đặt Windows › Ứng dụng › Ứng dụng đã cài đặt. Máy còn bản cài cũ ở `%LOCALAPPDATA%\Programs\QuanLyTep` thì bộ cài tự gỡ bản đó; cài đặt cá nhân giữ nguyên.

**Bảo trì**: chạy lại tệp setup, hoặc Cài đặt Windows › Ứng dụng › Quản lý tệp › Sửa đổi. Ba lựa chọn: *Sửa đổi* (thêm / bỏ thành phần, không chép lại tệp), *Cài lại / Cập nhật* (chép lại tệp chương trình từ tệp setup đang chạy, giữ cài đặt, chỉ mục và dữ liệu), *Gỡ cài đặt*. AI File Manager đang mở thì bộ cài báo đóng ứng dụng trước.

**Cài không giao diện** (cửa sổ lệnh quản trị):

```
AIFileManager-1.6.0-setup.exe /S
```

| Cờ | Ý nghĩa |
|---|---|
| `--thu-muc="E:\Ung dung\QuanLyTep"` | nơi cài khác |
| `--khong-chi-muc` / `--chi-muc` | bỏ / có chỉ mục nhanh |
| `--khong-loi-tat-start` / `--loi-tat-start` | tắt / bật lối tắt menu Start |
| `--loi-tat-desktop` / `--khong-loi-tat-desktop` | bật / tắt lối tắt màn hình nền |
| `--mo-thu-muc-mac-dinh` / `--tat-mo-thu-muc` | bật / tắt mở thư mục bằng AI File Manager |
| `--khong-mo` | không mở ứng dụng sau khi cài |
| `--sua` | sửa đổi bản đang cài (với `/S`: không hỏi) |
| `--go` | gỡ (với `/S`: không hỏi) |
| `--cho <giây>` | ứng dụng đang mở thì chờ đóng (mặc định 30) |
| `--thu-khong-ghi` | chỉ in các bước sẽ làm, không ghi gì |
| `--help` | xem hết |

Cờ thành phần không ghi thì: cài mới theo mặc định, cài lại / sửa đổi giữ như bản đang cài. Mã thoát: 0 xong, 1 lỗi, 2 sai tham số, 3 tệp cài hỏng, 5 AI File Manager đang mở.

> **Cảnh báo SmartScreen**: tệp chưa ký số nên Windows có thể hiện "Windows đã bảo vệ PC của bạn". Bấm *Thông tin thêm* → *Vẫn chạy*. Trình duyệt cũng có thể báo tệp "không thường được tải". Chỉ chạy tệp tải từ trang Releases của repo này.

### b) Bản zip `AIFileManager-1.6.0-win64.zip` (không cài)

Giải nén vào một thư mục riêng (ví dụ `D:\QuanLyTep`) rồi nháy đúp `quanlytep.exe`. Không ghi gì vào registry. Bản zip không có chỉ mục nhanh và không bật được mở thư mục bằng AI File Manager.

## Cách chạy

- Windows 10 hoặc 11, 64 bit. Không cần cài Visual C++ Redistributable (thư viện C đã liên kết tĩnh trong tệp chạy).
- Mở sẵn một thư mục: `quanlytep.exe --thu-muc "D:\Dự án"`
- Mở chia đôi hai ngăn: `quanlytep.exe --thu-muc "D:\A" --chia-doi --thu-muc-phai "D:\B"`
- Xem mọi tham số: `quanlytep.exe --help`
- Đang mở sẵn một cửa sổ mà chạy lại `quanlytep.exe "D:\Dự án"` thì cửa sổ đang mở tới tab đang mở sẵn thư mục đó, chưa có thì thêm tab mới (như trình duyệt). Muốn mỗi lần một cửa sổ riêng: Cài đặt › Chung › Mở thư mục mới trong › Cửa sổ mới.

## Gỡ bỏ

**Bản cài bằng bộ cài**: Cài đặt Windows › Ứng dụng › Ứng dụng đã cài đặt › Quản lý tệp › Gỡ cài đặt, hoặc chọn *Gỡ cài đặt* ở trang Bảo trì. Windows hỏi UAC một lần. Trang Gỡ cài đặt có hai ô:

- *Giữ cài đặt cá nhân* (mặc định chọn): bỏ chọn thì xoá cả `%LOCALAPPDATA%\QuanLyTep\` (cài đặt, tab, nhật ký hoàn tác, hình xem trước).
- *Giữ chỉ mục đã lập* (mặc định không chọn): chọn thì giữ `C:\ProgramData\QuanLyTep\` để cài lại không phải lập chỉ mục từ đầu.

Bộ gỡ dừng chỉ mục nhanh, xoá tác vụ "QuanLyTep ChiMuc", xoá thư mục cài, lối tắt, mục gỡ, trả lại cách mở thư mục như cũ (nếu đã bật).

Gỡ không giao diện (cửa sổ lệnh quản trị): `"C:\Program Files\QuanLyTep\go_cai_dat.exe" --go /S` (thêm `--xoa-du-lieu` để xoá cả cài đặt cá nhân, `--giu-chi-muc` để giữ chỉ mục).

**Bản zip**: đóng ứng dụng, xoá thư mục chứa `quanlytep.exe`, xoá thư mục dữ liệu `%LOCALAPPDATA%\QuanLyTep\` (dán dòng này vào ô địa chỉ để mở nhanh).
