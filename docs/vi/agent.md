# Khung Agent

[← README](../../README.md) · [Mục lục tài liệu](../README.md)

![Khung Agent đề xuất cách sắp xếp một thư mục](../images/agent.png)

Mục *Agent* ở khung bên phải là một cửa sổ dòng lệnh nối thẳng với CLI thật: Claude Code (lệnh `claude`) hoặc Antigravity CLI (lệnh `agy`). Lượt dùng tính vào tài khoản của bạn.

**Thiết lập, tài khoản, mô hình**: Cài đặt › Agent có một thẻ riêng cho mỗi CLI, và mọi việc làm ngay trên thẻ, không mở cửa sổ dòng lệnh nào. Trên máy chưa có CLI nào, khung Agent hiện *Thiết lập Agent* kèm hai nút dẫn tới đó.

1. **Cài đặt** chạy ngầm lệnh chính thức, lệnh được ghi sẵn trên thẻ: `irm https://claude.ai/install.ps1 | iex` cho Claude Code, `irm https://antigravity.google/cli/install.ps1 | iex` cho Antigravity CLI. Không cần quyền quản trị; những gì lệnh in ra hiện từng dòng ngay trên thẻ.
2. **Đăng nhập** chạy ngầm `claude auth login` (cần gói Claude Pro, Max, Team hoặc Enterprise, hoặc tài khoản Console) hoặc `agy acp --login` (tài khoản Google). Thẻ hiện các dòng của lệnh, nút *Mở liên kết* cho trang đăng nhập, và một ô để dán mã khi lệnh hỏi. Nếu cách chạy ngầm không qua được, *Đăng nhập trong cửa sổ dòng lệnh* chạy đúng lệnh đó trong một cửa sổ PowerShell.
3. Gõ yêu cầu vào khung.

Mỗi thẻ còn có:

- **Trạng thái**: phiên bản, đường dẫn, tài khoản và gói đang đăng nhập; các nút *Cập nhật* (chạy ngầm `claude update` / `agy update`), *Làm mới*, và *Dừng* khi một lệnh đang chạy.
- **Mô hình**: danh sách do chính CLI trả về, kèm mô tả của nó; cũng gõ được một tên khác. *Mặc định của CLI* nghĩa là không gửi `--model`.
- **Mức suy luận**: Mặc định, Thấp, Vừa, Cao, Rất cao, Tối đa, gửi bằng `--effort`. Khi mô hình không nhận mức đã chọn, thẻ ghi rõ mức sẽ gửi thay.
- **Hạn mức còn lại**: kỳ 5 giờ, tuần, theo từng nhóm mô hình, kèm giờ tính lại.
- **Cài đặt của chính CLI**: mô hình và mức suy luận ghi trong `settings.json` của CLI, và nút *Mở tệp* (Notepad). Ứng dụng không bao giờ sửa tệp này.

Mô hình và mức suy luận được chọn riêng cho từng CLI. Không gì được tải về hay chạy trước khi bạn bấm nút. Tài khoản, danh sách mô hình và hạn mức do chính CLI trả lời mỗi lần thẻ hiện ra (không tốn lượt dùng); ứng dụng không lưu chúng, và khi một bản CLI không trả lời thì thẻ ghi rõ là CLI không báo.

- CLI chạy trong thư mục đang xem, hoặc ở gốc dự án nếu thư mục đó thuộc một dự án có bộ não (xem dưới). Đi sang nơi khác thì phiên vẫn ở chỗ cũ; bấm "Chuyển (/cd)" để đổi: cuộc đang dở được cất, chuyển về thì hiện lại.
- *Hội thoại (n)* liệt kê các cuộc Claude Code và Antigravity CLI đã làm ở thư mục đó; chọn một cuộc để xem lại và làm tiếp. *+ Mới* mở cuộc mới. Cuộc làm trong Antigravity IDE không có trong danh sách.
- Kéo tệp hay thư mục (từ ứng dụng hoặc File Explorer) thả vào khung để đính kèm, rồi gõ việc cần làm. Agent làm trên tệp gốc, không tạo bản sao.
- Enter gửi, Shift+Enter xuống dòng, ↑ / ↓ gọi lại câu cũ. Esc, Ctrl+C (khi không bôi chữ) hoặc nút Dừng dừng lượt đang chạy.
- Cài đặt › Agent: CLI nào chạy trong khung, thẻ của từng CLI (ở trên), mức quyền khi mở, và có mở sẵn phiên cùng ứng dụng hay không. Mọi thứ khác vẫn nằm trong tệp cài đặt của chính CLI; ô nhập đối số tuỳ ý được chủ động bỏ ra, vì có thể vượt qua các mức quyền.

Chọn CLI là chạy đúng lệnh của CLI đó như gõ trong cửa sổ dòng lệnh: giữ nguyên cài đặt, MCP, skill của bạn. Khi Claude Code cần xin phép (chạy lệnh, xem thư mục ngoài thư mục làm việc…), khung hiện "Cho phép …?" kèm ba nút: *Cho phép*, *Cho phép cả phiên* (không hỏi lại việc giống vậy tới khi đóng phiên, không ghi vào cài đặt của Claude Code), *Từ chối*. Phiên Claude Code trong khung bật sẵn công cụ PowerShell (`CLAUDE_CODE_USE_POWERSHELL_TOOL=1`) để lệnh Windows chạy thẳng; bạn đã tự đặt biến này thì giữ theo bạn.

**Bộ não dự án.** Thư mục gần nhất có chứa `.agents`, `.agent`, `_agents` hoặc `_agent` là gốc dự án, và thư mục đó là bộ não của nó: quy tắc và hiểu biết mà agent theo trước tiên. Lần đầu khung hỏi "Tin thư mục này?". Bộ não mặc định chỉ đọc:

- Claude Code hỏi trước mỗi lần ghi vào đó và cho xem nội dung sẽ ghi.
- Antigravity bị chặn ghi; bấm dòng *Bộ não* › *Cho ghi trong một lượt* để mở. Ở mức Cho sửa tệp, lệnh nào có tên thư mục bộ não cũng bị chặn; luật này chỉ xét chữ của câu lệnh, nên lệnh cố ý viết vòng vẫn có thể lọt. Ở mức Toàn quyền, lệnh shell của nó vẫn với tới được bộ não và ứng dụng không chặn được; hộp xác nhận có nói rõ.

Ba mức quyền (viên màu ở đầu khung, hoặc `/quyen`) là chế độ quyền của CLI:

![Bảng chọn mức quyền](../images/agent-quyen.png)

- **Chỉ đọc** (mặc định): không sửa tệp. Việc khác Claude Code sẽ hỏi; Antigravity thì chặn.
- **Cho sửa tệp**: Claude Code chạy chế độ auto, tự làm việc an toàn (đọc, liệt kê, sửa tệp, lệnh xem) và chỉ hỏi hoặc chặn việc rủi ro. Cần Claude Code bản 2.1.336 trở lên; bản cũ hơn thì tự sửa tệp, chạy lệnh vẫn hỏi (khung sẽ nhắc cập nhật). Antigravity (từ 1.6.0): tự sửa nội dung tệp ở mọi nơi; xoá, đổi tên, chuyển tệp và chạy lệnh thì trong vùng cách ly của nó, chỉ ghi được trong thư mục làm việc (và thư mục tạm).
- **Toàn quyền**: mọi công cụ, kể cả chạy lệnh. Ứng dụng chạy CLI với cờ `--dangerously-skip-permissions`: CLI làm mọi việc mà không hỏi lại, kể cả ngoài thư mục đang xem, và **không có hoàn tác**. Mỗi lần bật đều phải xác nhận; mức này không được nhớ (mở lại ứng dụng là về mức mặc định).

Bước bị chặn vì thiếu quyền (Antigravity, hoặc công cụ sửa tệp ở mức Chỉ đọc) hiện nền vàng kèm liên kết đổi mức.

Lệnh gõ tại chỗ (ứng dụng tự làm):

| Lệnh | Việc |
|---|---|
| `/claude`, `/anti` (`/agy`) | đổi CLI |
| `/moi` | phiên mới |
| `/dung` | dừng lượt đang chạy |
| `/quyen chi-doc \| sua-tep \| toan-quyen` | đổi mức quyền |
| `/model <tên>` | đổi mô hình cho cuộc đang mở (`/model mac-dinh`: về lựa chọn trên thẻ) |
| `/cd` | chuyển phiên sang thư mục đang xem |
| `/xoa` | xoá màn hình |
| `/giup` | trợ giúp |

Câu khác bắt đầu bằng "/" được gửi nguyên văn cho CLI.

> CLI đọc được tệp trong thư mục làm việc theo mức quyền, và gửi những gì nó đọc cho máy chủ của nó (Anthropic hoặc Google) dưới tài khoản của bạn. Đừng mở phiên ở thư mục có dữ liệu không được phép gửi ra ngoài.
