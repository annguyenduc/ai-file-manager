# Nhật ký thay đổi

**Tiếng Việt** · [English](#english)

## 1.2.2 (2026-12-11)

**Sửa lỗi**

- Khung Agent tự xoay xở khi CLI không nhận mô hình hay mức suy luận đã chọn (thường sau khi agy hoặc Claude Code cập nhật): lượt thất bại trước khi làm gì (0 token, chưa chạy công cụ) với lỗi nói về mô hình hay mức thì được gửi lại, bỏ đúng thứ bị từ chối (`--effort`, `--model`, hoặc cả hai), kèm một dòng báo đã chạy theo mặc định của CLI. Cách chạy được được nhớ cho lựa chọn đó, lần sau dùng luôn.
- Khi agy hoặc Claude Code vừa được cập nhật (nhận ra qua tệp chương trình, không chạy gì), ứng dụng bỏ những gì đã tính cho bản cũ và tự hỏi lại danh sách mô hình, các mức.
- Lời báo lỗi của Claude Code không còn dính chữ "success" ở đầu.

## 1.2.1 (2026-12-11)

**Sửa lỗi**

- Khung Agent với Antigravity CLI 1.5.29 trở lên không còn báo "invalid model selection … conflicts with --effort". Bản agy mới liệt kê mỗi mức suy luận thành một mô hình riêng (`claude-opus-5-5-low`, `-medium`, `-high`). Ứng dụng giờ gộp chúng lại thành một mô hình kèm các mức nó nhận, chọn mức thì tự hạ về mức gần nhất mô hình có, và không gửi `--effort` cho mô hình không có mức (như Orchestrator). Lựa chọn cũ đã lưu kiểu `…-medium` vẫn dùng được.

## 1.2.0 (2026-12-11)

**Mới**

- Khung Agent có dòng trạng thái theo thời gian thực: đang suy nghĩ (số token), đang viết tệp nào và đã viết bao nhiêu, đang chờ máy chủ, đang thử lại khi máy chủ quá tải, lệnh nào đang chạy. Im lặng quá một phút thì dòng chuyển màu cảnh báo.
- Gửi câu khi Agent đang chạy thì câu được xếp hàng chờ (hiện ngay dưới bản ghi, bấm để sửa, × để bỏ) và tự gửi khi lượt xong. Ctrl+Enter dừng lượt đang chạy và gửi câu ngay.
- Dừng một lượt đã suy nghĩ lâu thì được hỏi lại trước, vì dừng giữa chừng sẽ mất phần suy nghĩ đó.
- Bấm lại vào tên của tệp đang chọn (chờ một nhịp, không phải nháy đúp) để đổi tên, như File Explorer. Tắt được trong Cài đặt.
- Tuỳ chọn mới trong Cài đặt: nháy đúp vào chỗ trống để lên thư mục cha (mặc định vẫn là quay lại).
- Xem nhanh tệp Markdown được dàn đầy đủ: tiêu đề theo cỡ, danh sách lồng nhau, ô việc, trích dẫn, bảng, khối mã, vạch kẻ; bấm liên kết để mở.
- Sửa tệp ngay trong Xem nhanh rõ ràng hơn: nút Sửa, chế độ Song song cho Markdown (sửa bên trái, xem kết quả bên phải khi gõ), thanh định dạng (đậm, nghiêng, gạch, tiêu đề, danh sách, việc, trích dẫn, mã, liên kết, bảng, vạch kẻ; Ctrl+B / Ctrl+I / Ctrl+K), chân tấm báo "Chưa lưu" / "Đã lưu".
- Trang chủ lọc tệp Gần đây theo loại: Tài liệu, Bảng tính, Trình chiếu, PDF, Hình ảnh, Bản vẽ.

**Thay đổi**

- Ngăn trái có hai thẻ Truy cập nhanh và Cây thư mục; Truy cập nhanh là mặc định. Truy cập nhanh gồm các lối tắt bấm một lần là tới, không mở xổ: Trang chủ, OneDrive, Máy này (cùng Mạng, Thư viện khi bật), Đã ghim, Thư mục cá nhân, rồi Hiệu năng và Công cụ hệ thống. Cây thư mục chỉ còn các ổ đĩa, mỗi ổ mở xuống theo thư mục thật.
- Trang chủ không lặp lại các lối tắt đã có ở ngăn trái: khối đầu là Thư mục hay dùng (các thư mục Windows ghi nhận hay mở, trừ thư mục ghim và thư mục cá nhân).

**Sửa lỗi**

- Ô đổi tên tự xuống dòng khi tên dài, không còn mất chữ; tên dán vào có xuống dòng thì được gộp thành một dòng.

## 1.1.0 (2026-12-09)

**Mới**

- Xem nhanh: chọn một tệp rồi bấm phím cách để xem trọn tệp trên một tấm lớn. Word, Excel, PowerPoint, PDF và hình hiện theo cỡ tấm, lật trang bằng ← →; ↑ ↓ sang tệp trước hay sau; phím cách hoặc Esc để đóng.
- Sửa tệp .txt, .md, .csv ngay trong Xem nhanh, với hai chế độ Thô và Định dạng (Markdown được dàn, CSV thành bảng). Ctrl+S để lưu; đóng khi chưa lưu thì được hỏi trước. Mỗi lần lưu, bản trước được giữ trong thư mục dữ liệu (`ban_sao_sua`); mã hoá và kiểu xuống dòng của tệp được giữ nguyên; tệp vừa đổi ở nơi khác thì không bị ghi đè.
- Khung Agent hiện hạn mức sử dụng còn lại của CLI, cho chọn mô hình và mức suy luận ngay trên khung.
- Mở và nối tiếp hội thoại có sẵn của Claude Code và Antigravity (app, IDE, CLI). Trước khi gửi, ứng dụng kiểm hội thoại có đang mở ở nơi khác không: với Claude Code thì tách sang nhánh mới, với Antigravity thì chờ nơi kia đóng, để hai bên không ghi đè nhau.

## 1.0.4 (2026-12-09)

**Mới**

- Kéo chuột từ chỗ trống, hoặc từ phần trống của một hàng chưa chọn, để chọn nhiều mục, ở mọi kiểu xem của thư mục. Kéo quá mép thì danh sách tự cuộn; giữ Shift để thêm, Ctrl để đảo.

**Thay đổi**

- Bấm vào chỗ trống thì bỏ chọn, như File Explorer.

## 1.0.3 (2026-12-09)

**Sửa lỗi**

- F5 làm mới dù con trỏ đang ở đâu, kể cả trong ô nhập Agent hay ô địa chỉ (trừ lúc đang đổi tên).
- Phím không còn mất tác dụng sau khi khung Xem trước, khung Agent hoặc Cây đóng lại.

**Thay đổi**

- Danh sách chớp một nhịp khi làm mới.
- F5 làm mới cả các mục ghim ở ngăn điều hướng; ở kết quả tìm cả máy thì tìm lại.

## 1.0.2 (2026-12-08)

**Mới**

- *Sắp xếp › Thêm…* mở bảng *Chọn chi tiết* như File Explorer: hơn 300 thuộc tính Windows (tác giả, album, kiểu máy ảnh, kích thước ảnh…), có ô lọc gõ không dấu hoặc gõ tên tiếng Anh. Mục đã đánh dấu dùng được để sắp xếp, nhóm và hiện thành cột ở kiểu *Chi tiết*.
- *Nhóm theo* nằm ở bảng con của *Sắp xếp*, có thêm *Ngày tạo*.

**Sửa lỗi**

- *Xem › Hiện* mở ngay cạnh bảng chính, bảng chính không còn biến mất.
- Tên ổ Google Drive bỏ phần đuôi bị cắt dở.

## 1.0.1 (2026-12-08)

- Chữ lớn hơn.
- Cài đặt *Tỷ lệ giao diện*: theo Windows hoặc từ 100% đến 250%.
- Trang Cài đặt lấp đầy cửa sổ và luôn một ngăn.
- Chữ không còn ra ngoài khung khi cỡ chữ lớn hoặc cửa sổ nhỏ.

## 1.0.0 (2026-12-06)

- Bản phát hành đầu tiên.

---

<a id="english"></a>

# Changelog

## 1.2.2 (2026-12-11)

**Fixed**

- The Agent pane copes when a CLI refuses the chosen model or reasoning level (usually after agy or Claude Code is updated): a turn that fails before doing anything (0 tokens, no tool run) with an error about the model or the level is sent again without exactly what was refused (`--effort`, `--model`, or both), with a line saying it ran on the CLI's default. What worked is remembered for that choice and used next time.
- When agy or Claude Code has just been updated (seen from its program file, nothing is run), the app drops what it worked out for the old one and asks again for the models and levels.
- Claude Code error messages no longer start with a stray "success".

## 1.2.1 (2026-12-11)

**Fixed**

- The Agent pane with Antigravity CLI 1.5.29 or later no longer fails with "invalid model selection … conflicts with --effort". The new agy lists every reasoning level as its own model (`claude-opus-5-5-low`, `-medium`, `-high`). The app now folds them into one model with the levels it accepts, steps a chosen level down to the nearest one the model has, and sends no `--effort` for a model without levels (such as Orchestrator). A saved choice like `…-medium` keeps working.

## 1.2.0 (2026-12-11)

**New**

- The Agent pane has a live status line: thinking (token count), which file is being written and how much so far, waiting for the server, retrying while the server is overloaded, which command is running. After a minute of silence the line turns to a warning colour.
- A prompt sent while the Agent is running is queued (shown under the transcript; click to edit, × to remove) and sent when the turn ends. Ctrl+Enter stops the running turn and sends the prompt at once.
- Stopping a turn that has been thinking for a while asks first, because stopping midway loses that thinking.
- Click the name of the selected file again (after a pause, not a double-click) to rename it, as in File Explorer. Can be turned off in Settings.
- New option in Settings: double-click empty space to go up to the parent folder (going back stays the default).
- Quick look lays Markdown out in full: headings in their sizes, nested lists, task boxes, quotes, tables, code blocks, rules; links open on click.
- Editing in Quick look is clearer: an Edit button, a Side by side view for Markdown (edit on the left, the result on the right as you type), a formatting bar (bold, italic, strikethrough, headings, lists, tasks, quote, code, link, table, rule; Ctrl+B / Ctrl+I / Ctrl+K), and a footer that says "Not saved" / "Saved".
- Home filters Recent files by type: Documents, Spreadsheets, Presentations, PDF, Pictures, Drawings.

**Changes**

- The left pane has two tabs, Quick access and Folder tree; Quick access is the default. Quick access holds shortcuts that open in one click and do not expand: Home, OneDrive, This PC (with Network and Libraries when shown), Pinned, Personal folders, then Performance and System tools. The Folder tree holds only the drives, each opening down through its real folders.
- Home no longer repeats the shortcuts of the left pane: its first section is Frequent folders (folders Windows sees you open often, minus the pinned and personal folders).

**Fixes**

- The rename box wraps long names onto more lines instead of cutting them off; a pasted name with line breaks is joined into one line.

## 1.1.0 (2026-12-09)

**New**

- Quick look: select a file and press Space to see all of it on a large sheet. Word, Excel, PowerPoint, PDF and pictures are drawn at the size of the sheet, pages turned with ← →; ↑ ↓ go to the file before or after; Space or Esc closes.
- Edit .txt, .md and .csv files right in Quick look, in two views, Raw and Formatted (Markdown laid out, CSV as a table). Ctrl+S saves; closing with unsaved changes asks first. Each save keeps the previous version in the data folder (`ban_sao_sua`); the file's encoding and line endings are kept; a file changed elsewhere meanwhile is not overwritten.
- The Agent pane shows the CLI's usage left and lets you pick the model and reasoning effort right there.
- Open and continue existing conversations from Claude Code and Antigravity (app, IDE, CLI). Before sending, the app checks whether the conversation is open elsewhere: a Claude Code one continues on a new branch, an Antigravity one waits until the other side closes it, so the two never overwrite each other.

## 1.0.4 (2026-12-09)

**New**

- Drag the mouse from empty space, or from the empty part of a row that is not selected, to select several items, in every folder view. The list scrolls by itself past an edge; hold Shift to add, Ctrl to toggle.

**Changed**

- A click on empty space clears the selection, like File Explorer.

## 1.0.3 (2026-12-09)

**Fixed**

- F5 refreshes wherever the keyboard is, including the Agent prompt and the address bar (except while renaming).
- Keys no longer stop working after the Preview pane, Agent pane or Tree closes.

**Changed**

- The list blinks once when refreshed.
- F5 also refreshes the pinned items in the navigation pane, and runs a whole-PC search again.

## 1.0.2 (2026-12-08)

**New**

- *Sort › More…* opens *Choose details*, like File Explorer: 300+ Windows properties (authors, album, camera model, dimensions…) with a filter box. Ticked ones can be used to sort and group, and show as columns in *Details* view.
- *Group by* is now a submenu of *Sort* and adds *Date created*.

**Fixed**

- *View › Show* opens right beside its menu, which no longer disappears.
- Google Drive names drop their cut-off ending.

## 1.0.1 (2026-12-08)

- Larger text.
- *Interface scale* setting: follow Windows, or 100% to 250%.
- Settings fills the window and always has one pane.
- Text no longer runs outside its frame at large text sizes or in small windows.

## 1.0.0 (2026-12-06)

- First release.
