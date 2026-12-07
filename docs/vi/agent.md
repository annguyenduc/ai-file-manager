# Khung Agent

[← README](../../README.md) · [Mục lục tài liệu](../README.md)

![Khung Agent đề xuất cách sắp xếp một thư mục](../images/agent.png)

Mục *Agent* ở khung bên phải là một cửa sổ dòng lệnh nối thẳng với CLI thật: Claude Code (lệnh `claude`) hoặc Antigravity CLI (lệnh `agy`). Lượt dùng tính vào tài khoản của bạn.

**Thiết lập lần đầu**: trên máy chưa có CLI nào, khung hiện *Thiết lập Agent* kèm hai nút, và Cài đặt › Agent có một thẻ cho mỗi CLI:

1. **Cài đặt** mở một cửa sổ PowerShell chạy lệnh chính thức, lệnh được ghi sẵn trên thẻ: `irm https://claude.ai/install.ps1 | iex` cho Claude Code, `irm https://antigravity.google/cli/install.ps1 | iex` cho Antigravity CLI. Không cần quyền quản trị, và ứng dụng tự nhận ra khi chương trình đã có.
2. **Đăng nhập** mở `claude auth login` (làm tiếp trong trình duyệt; cần gói Claude Pro, Max, Team hoặc Enterprise, hoặc tài khoản Console) hoặc mở `agy`, ở lần chạy đầu nó đăng nhập bằng tài khoản Google.
3. Gõ yêu cầu vào khung.

Thẻ còn cho biết phiên bản, đường dẫn, Claude Code đã đăng nhập hay chưa, và có các nút *Cập nhật*, *Tệp cài đặt* (tệp `settings.json` của chính CLI, mở bằng Notepad), *Kiểm tra lại*. Không gì được tải về hay chạy trước khi bạn bấm nút.

- CLI chạy trong thư mục của ngăn đang dùng lúc mở phiên (ghi ở đầu khung). Đi sang thư mục khác thì phiên vẫn ở thư mục cũ; bấm "Chuyển (/cd)" để đổi.
- Enter gửi, Shift+Enter xuống dòng, ↑ / ↓ gọi lại câu cũ. Esc, Ctrl+C (khi không bôi chữ) hoặc nút Dừng dừng lượt đang chạy.
- Cài đặt › Agent: CLI, mô hình (Mặc định / Nhanh / Kỹ, hoặc một tên chính xác gửi bằng `--model`), mức suy luận (`--effort`: low, medium, high, xhigh, max), mức quyền khi mở, và có mở sẵn phiên cùng ứng dụng hay không. Mọi thứ khác vẫn nằm trong tệp cài đặt của chính CLI, ứng dụng không bao giờ sửa tệp đó; ô nhập đối số tuỳ ý được chủ động bỏ ra, vì có thể vượt qua các mức quyền.

Chọn CLI là chạy đúng lệnh của CLI đó như gõ trong cửa sổ dòng lệnh: giữ nguyên cài đặt, MCP, skill của bạn. Khi Claude Code cần xin phép (chạy lệnh, xem thư mục ngoài thư mục làm việc…), khung hiện "Cho phép …?" kèm ba nút: *Cho phép*, *Cho phép cả phiên* (không hỏi lại việc giống vậy tới khi đóng phiên, không ghi vào cài đặt của Claude Code), *Từ chối*. Phiên Claude Code trong khung bật sẵn công cụ PowerShell (`CLAUDE_CODE_USE_POWERSHELL_TOOL=1`) để lệnh Windows chạy thẳng; bạn đã tự đặt biến này thì giữ theo bạn.

Ba mức quyền (viên màu ở đầu khung, hoặc `/quyen`) là chế độ quyền của CLI:

![Bảng chọn mức quyền](../images/agent-quyen.png)

- **Chỉ đọc** (mặc định): không sửa tệp. Việc khác Claude Code sẽ hỏi; Antigravity thì chặn.
- **Cho sửa tệp**: Claude Code chạy chế độ auto, tự làm việc an toàn (đọc, liệt kê, sửa tệp, lệnh xem) và chỉ hỏi hoặc chặn việc rủi ro. Cần Claude Code bản 2.1.336 trở lên; bản cũ hơn thì tự sửa tệp, chạy lệnh vẫn hỏi (khung sẽ nhắc cập nhật). Antigravity: tự sửa tệp, chạy lệnh bị chặn.
- **Toàn quyền**: mọi công cụ, kể cả chạy lệnh. Ứng dụng chạy CLI với cờ `--dangerously-skip-permissions`: CLI làm mọi việc mà không hỏi lại, kể cả ngoài thư mục đang xem, và **không có hoàn tác**. Mỗi lần bật đều phải xác nhận; mức này không được nhớ (mở lại ứng dụng là về mức mặc định).

Bước bị chặn vì thiếu quyền (Antigravity, hoặc công cụ sửa tệp ở mức Chỉ đọc) hiện nền vàng kèm liên kết đổi mức.

Lệnh gõ tại chỗ (ứng dụng tự làm):

| Lệnh | Việc |
|---|---|
| `/claude`, `/anti` (`/agy`) | đổi CLI |
| `/moi` | phiên mới |
| `/dung` | dừng lượt đang chạy |
| `/quyen chi-doc \| sua-tep \| toan-quyen` | đổi mức quyền |
| `/model <tên>` | đổi mô hình (`/model mac-dinh`: để CLI tự chọn) |
| `/cd` | chuyển phiên sang thư mục đang xem |
| `/xoa` | xoá màn hình |
| `/giup` | trợ giúp |

Câu khác bắt đầu bằng "/" được gửi nguyên văn cho CLI.

> CLI đọc được tệp trong thư mục làm việc theo mức quyền, và gửi những gì nó đọc cho máy chủ của nó (Anthropic hoặc Google) dưới tài khoản của bạn. Đừng mở phiên ở thư mục có dữ liệu không được phép gửi ra ngoài.
