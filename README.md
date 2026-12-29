# AI File Manager

**Tiếng Việt** · [English](#english)

Trình quản lý tệp cho Windows có một AI Agent làm việc ngay trong thư mục bạn đang mở.

[![Made with Slint](https://raw.githubusercontent.com/slint-ui/slint/master/logo/MadeWithSlint-logo-whitebg.png)](https://slint.dev)

![Khung Agent đề xuất cách sắp xếp một thư mục lộn xộn](docs/images/agent.png)

AI File Manager giữ bố cục quen thuộc của File Explorer, thêm tab, chia đôi và tìm tức thì. Điểm cốt lõi là khung Agent: nó chạy Claude Code hoặc Antigravity CLI thật ngay trong thư mục đang xem, nên bạn hỏi và giao việc về tệp mà không phải rời cửa sổ.

> Phiên bản **1.6.0** · Windows 10/11 64 bit · Viết bằng Rust, giao diện [Slint](https://slint.dev) · Giấy phép MIT

## Khác biệt ở đâu

### 1. Agent làm việc ngay trong thư mục

- **Dùng đúng CLI của bạn.** Khung Agent chạy lệnh `claude` hoặc `agy` như khi gõ trong cửa sổ dòng lệnh, giữ nguyên tài khoản, cài đặt, MCP và skill. Lượt dùng tính vào tài khoản của bạn.
- **Biết bạn đang ở đâu.** Phiên mở tại thư mục của ngăn đang dùng. Kéo tệp vào khung để đính kèm; hội thoại được lưu theo từng thư mục.
- **Bạn giữ quyền kiểm soát.** Mặc định là *Chỉ đọc*: Agent không sửa tệp cho tới khi bạn nâng mức quyền. Mức *Toàn quyền* phải xác nhận mỗi lần bật và không được nhớ.

| Ba mức quyền | Mỗi CLI một thẻ: đăng nhập, mô hình, mức suy luận, hạn mức |
|---|---|
| ![Bảng chọn mức quyền của khung Agent](docs/images/agent-quyen.png) | ![Thẻ Claude Code trong Cài đặt › Agent: tài khoản, mô hình, mức suy luận, hạn mức còn lại (dữ liệu mẫu)](docs/images/cai-dat-agent.png) |

Cài đặt › Agent có một thẻ cho mỗi CLI: cài, đăng nhập, chọn mô hình và mức suy luận, xem hạn mức còn lại, tất cả ngay trên thẻ. Chi tiết: [Khung Agent](docs/vi/agent.md).

### 2. Làm việc với tệp nhanh hơn

| Tab và chia đôi hai ngăn | Tìm tức thì, gõ không dấu vẫn ra | Xem trước Word, Excel, PowerPoint, PDF |
|---|---|---|
| ![Hai ngăn cạnh nhau](docs/images/chia-doi.png) | ![Gõ "bao cao" tìm ra "Báo cáo"](docs/images/tim-kiem.png) | ![Khung Xem trước hiện trang tài liệu Word](docs/images/xem-truoc.png) |

- **Tìm cả máy gần như tức thì** ở bản cài: một dịch vụ nền đọc bảng MFT của ổ C:, chỉ đọc tên tệp.
- **Chép, chuyển, xoá trong cửa sổ riêng**: thấy tốc độ, thời gian còn lại, từng tệp; tạm dừng được, và vẫn chạy tiếp khi đóng ứng dụng.
- **Nhận điện thoại, máy ảnh cắm USB** và duyệt như thư mục thường.
- **Hoàn tác có nhật ký trên đĩa**: xoá, chuyển, chép, đổi tên vẫn hoàn tác được sau khi mở lại ứng dụng.
- **Một bảng chuột phải duy nhất** gom lệnh của ứng dụng, của Windows và của phần mềm khác.
- **Giao diện tiếng Việt và tiếng Anh**, sáng và tối.

Danh sách đầy đủ: [Tính năng và cách dùng](docs/vi/su-dung.md).

## Tải về

Lấy tệp ở [trang Releases](https://github.com/gabeohp91/ai-file-manager/releases/latest):

- `AIFileManager-1.6.0-setup.exe`: bộ cài (nên dùng), kèm chỉ mục tìm nhanh.
- `AIFileManager-1.6.0-win64.zip`: bản không cài, giải nén rồi chạy `quanlytep.exe`.

Tệp chưa ký số nên Windows SmartScreen có thể cảnh báo: bấm *More info* → *Run anyway*. Trong menu Start và trong giao diện tiếng Việt, ứng dụng hiện tên **Quản lý tệp**.

## Bắt đầu với Agent

1. Mở một thư mục, bấm nút khung bên phải rồi chọn mục *Agent*.
2. Chưa có CLI: bấm *Cài đặt* rồi *Đăng nhập* trên thẻ Claude Code hoặc Antigravity CLI (Cài đặt › Agent).
3. Gõ yêu cầu, ví dụ: “Thư mục này đang lộn xộn, đề xuất cách sắp xếp”.

CLI gửi những gì nó đọc cho máy chủ của nó (Anthropic hoặc Google) dưới tài khoản của bạn. Đừng mở phiên ở thư mục có dữ liệu không được phép gửi ra ngoài.

## Tài liệu

- [Khung Agent](docs/vi/agent.md)
- [Tính năng và cách dùng](docs/vi/su-dung.md)
- [Cài đặt, chạy và gỡ bỏ](docs/vi/cai-dat.md)
- [Dữ liệu và thay đổi hệ thống](docs/vi/du-lieu.md)
- [Dựng từ mã nguồn](docs/vi/ma-nguon.md)
- [Nhật ký thay đổi](CHANGELOG.md)

## Giấy phép

- Mã nguồn AI File Manager: [Giấy phép MIT](LICENSE), © Nguyễn Duy Tùng (duytung.vn).
- Giao diện dựng bằng **[Slint](https://slint.dev)**, dùng theo **Giấy phép Slint Royalty-free 2.0**. Phần ghi công mà giấy phép đó yêu cầu là huy hiệu “Made with Slint” ở đầu trang này. Phân phối bản đã sửa thì phải đặt huy hiệu đó ở trang công khai của bạn, hiện thành phần `AboutSlint` của Slint trong ứng dụng, hoặc dùng giấy phép Slint khác (GPL-3.0 hoặc thương mại).
- Giấy phép thư viện bên thứ ba: `GIAY_PHEP_BEN_THU_BA.txt`, kèm trong bộ cài và bản zip.
- Claude Code và Antigravity thuộc chủ sở hữu tương ứng; dự án này không liên kết với Anthropic hay Google.

---

<a id="english"></a>

# AI File Manager (English)

[Tiếng Việt](#ai-file-manager) · **English**

A Windows file manager with an AI agent that works right in the folder you have open.

AI File Manager keeps the familiar File Explorer layout and adds tabs, a split view and instant search. Its core is the Agent panel: it runs the real Claude Code or Antigravity CLI in the folder you are looking at, so you can ask about your files and hand off work without leaving the window.

> Version **1.6.0** · Windows 10/11 64-bit · Written in Rust with a [Slint](https://slint.dev) user interface · MIT License

The screenshots above show the Vietnamese interface; the app also runs in English.

## What is different

### 1. An agent that works in the folder

- **Your own CLI.** The panel runs `claude` or `agy` exactly as a terminal would, with your account, settings, MCP servers and skills. Usage counts against your account.
- **It knows where you are.** The session opens in the active pane's folder. Drag files into the panel to attach them; conversations are saved per folder.
- **You stay in control.** The default level is *Read only*: the agent edits no file until you raise the permission level. *Full access* must be confirmed every time it is turned on and is never remembered.

Settings › Agent has one card per CLI: install, sign in, choose the model and reasoning effort, see what is left of your plan's limits, all on the card. Details: [Agent panel](docs/en/agent.md).

### 2. Faster work with files

- **Tabs and split view**, with tabs restored when the app reopens.
- **Instant search** in the folder or across the PC. Typing without Vietnamese accents still matches accented names. Installed copies read the MFT of drive C: (file names only) for near-instant whole-PC results.
- **Preview pane** for Word, Excel, PowerPoint and PDF pages, text and code.
- **Copy, move and delete in their own window**: speed, time left and each file; can be paused, and keeps going after the app is closed.
- **Phones and cameras over USB**, browsed like ordinary folders.
- **Undo with a journal on disk**: delete, move, copy and rename stay undoable after a restart.
- **One right-click menu** with the commands of the app, of Windows and of other apps.
- **English and Vietnamese interface**, light and dark.

Full list: [Features and everyday use](docs/en/usage.md).

## Download

Get the files from the [Releases page](https://github.com/gabeohp91/ai-file-manager/releases/latest):

- `AIFileManager-1.6.0-setup.exe`: installer (recommended), includes the fast search index.
- `AIFileManager-1.6.0-win64.zip`: portable, unzip and run `quanlytep.exe`.

The files are not code-signed, so Windows SmartScreen may warn: click *More info* → *Run anyway*. In the Start menu the app is listed under its Vietnamese name **Quản lý tệp**.

## Start with the Agent

1. Open a folder, click the right-pane button and choose *Agent*.
2. No CLI yet: press *Install*, then *Sign in* on the Claude Code or Antigravity CLI card (Settings › Agent).
3. Type a request, for example: “This folder is a mess, suggest how to organize it”.

The CLI sends what it reads to its own servers (Anthropic or Google) under your account. Do not open a session in a folder whose data must not leave your PC.

## Documentation

- [Agent panel](docs/en/agent.md)
- [Features and everyday use](docs/en/usage.md)
- [Install, run and uninstall](docs/en/install.md)
- [Data and system changes](docs/en/data.md)
- [Build from source](docs/en/source.md)
- [Changelog](CHANGELOG.md#english)

## License

- AI File Manager source code: [MIT License](LICENSE), © Nguyễn Duy Tùng (duytung.vn).
- The user interface is built with **[Slint](https://slint.dev)**, used under the **Slint Royalty-free License 2.0**. The attribution that license requires is the “Made with Slint” badge at the top of this page. If you distribute a modified build, show that badge on your own public page, show Slint's `AboutSlint` widget in the app, or obtain another Slint license (GPL-3.0 or commercial).
- Licenses of third-party libraries: `GIAY_PHEP_BEN_THU_BA.txt`, shipped with the installer and the zip.
- Claude Code and Antigravity belong to their respective owners; this project is not affiliated with Anthropic or Google.
