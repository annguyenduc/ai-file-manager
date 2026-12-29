# Nhật ký thay đổi

**Tiếng Việt** · [English](#english)

## 1.6.0 (2026-12-27)

**Mới**

- Nút dọn tab (hình chổi, cạnh nút +): đóng các tab đang mở cùng một địa chỉ, chỉ giữ một. Nút mờ đi khi không có tab trùng. Tab đang xem luôn được giữ, tab chia đôi chỉ tính là trùng khi cả hai ngăn giống nhau, Ctrl+Shift+T mở lại tab vừa đóng. Có cả trong menu chuột phải của tab.

**Thay đổi**

- Agent dùng Antigravity ở mức "Cho sửa tệp" nay xoá, đổi tên, chuyển tệp và sửa được shortcut (.lnk). Những việc này phải chạy lệnh, mà trước đây mức này cấm mọi lệnh nên phải bật Toàn quyền. Lệnh chạy trong vùng cách ly của Antigravity, chỉ ghi được trong thư mục làm việc.

**Sửa lỗi**

- Khi Antigravity bị chặn lúc sửa tệp, ứng dụng không còn báo nhầm là cần Toàn quyền, và làm mới danh sách sau khi Agent sửa tệp xong.
- Mở nhiều tab thì tab tự hẹp lại, không còn tràn che mất nút + và các nút cửa sổ.
- Tệp chạy không còn mang đường dẫn thư mục của máy dựng.

## 1.5.0 (2026-12-27)

**Mới**

- Chép, chuyển, xoá việc lớn chạy trong một cửa sổ riêng, tách khỏi ứng dụng: đóng Quản lý tệp thì việc vẫn chạy tiếp tới khi xong. Mở lại ứng dụng thì thấy việc đang chạy và vẫn Hoàn tác được.
- Cửa sổ hiện tốc độ kèm đồ thị, dung lượng, số tệp, thời gian đã chạy và còn lại, danh sách từng tệp, tiến độ trên thanh tác vụ. Có Tạm dừng, Huỷ; bấm X khi còn việc thì cửa sổ thu nhỏ chứ không dừng việc.
- Một tệp bị lỗi (đang mở ở chương trình khác, không có quyền…) không làm hỏng cả việc nữa: chọn Thử lại, Bỏ qua, Bỏ qua mọi lỗi hoặc Dừng.
- Nhiều việc cùng ổ thì xếp hàng, khác ổ thì chạy song song. Máy không tự ngủ khi đang có việc.
- Việc nhỏ xong trong chớp mắt thì không bật cửa sổ.

**Sửa lỗi**

- Tệp lớn chép qua tên tạm rồi mới đổi về tên thật, nên việc bị đứt giữa chừng không để lại tệp trông như đủ mà thiếu dữ liệu.
- Bấm Delete trên thẻ nhớ, USB, ổ mạng (ổ không có Thùng rác) thì hỏi xoá vĩnh viễn ngay như File Explorer, không còn báo "không xoá được" rồi bắt bấm Shift+Delete. Tệp quá lớn hoặc đường dẫn quá dài so với Thùng rác cũng vậy.
- Chọn nhiều mục mà chỉ một phần không vào được Thùng rác: chỉ phần đó xoá hẳn, các mục khác vẫn vào Thùng rác.

## 1.4.0 (2026-12-26)

**Mới**

- Nhận điện thoại, máy tính bảng, máy ảnh cắm qua cáp USB. Thiết bị hiện ở Máy này, cây thư mục và ô địa chỉ, tự hiện khi cắm và tự mất khi rút.
- Trên thiết bị duyệt được như thư mục thường, chép và chuyển hai chiều (kéo thả, sao chép, dán, chia đôi), đổi tên, tạo thư mục, xoá. Điện thoại không có Thùng rác nên xoá là xoá hẳn, ứng dụng luôn hỏi trước.
- Mở một tệp trên thiết bị thì mở bản sao chỉ đọc trên máy. Muốn sửa thì chép tệp về máy trước.
- Điện thoại cần mở khoá và chọn "Truyền tệp" trên thông báo USB; đang ở chế độ chỉ sạc thì Windows không cho thấy tệp.

**Sửa lỗi**

- Hai ngăn mở từ dòng lệnh nhận đúng Trang chủ, Máy này ở ngăn phải.

## 1.3.1 (2026-12-22)

**Sửa lỗi**

- Kết quả tìm trong thư mục có hình thu nhỏ (ảnh, video, tài liệu, thư mục có ảnh bên trong), chỉ nạp cho phần đang nhìn thấy nên tìm ra nhiều vẫn nhẹ.
- Mở một thư mục từ kết quả tìm rồi bấm Lùi thì về lại đúng kết quả đó: còn chữ đã gõ, không phải tìm lại, thư mục vừa mở được chọn sẵn. Áp dụng cho cả tìm trong thư mục và tìm cả máy.
- Lùi, Tới giữ đúng chỗ đang cuộn thay vì nhảy lên đầu, ở mọi kiểu xem, cả hai ngăn, thư mục thường cũng như kết quả tìm.

## 1.3.0 (2026-12-16)

**Mới**

- Nhận cả thư mục mà ứng dụng khác mở thẳng bằng File Explorer (các nút kiểu "Hiện trong thư mục", "Open with File Explorer"): thư mục mở trong ứng dụng, chọn đúng tệp đó, cửa sổ File Explorer kia tự đóng. Có tác dụng khi ứng dụng đang chạy và "Mở thư mục bằng Quản lý tệp" đang bật; File Explorer do bạn tự mở (Win+E, thanh tác vụ, hoặc từ một cửa sổ File Explorer) thì để yên. Tắt được ở Cài đặt › Chung › *Nhận cả thư mục ứng dụng khác mở bằng File Explorer*.
- Thư mục do ứng dụng khác mở thì tới tab đang mở sẵn thư mục đó, kể cả tab ở cửa sổ khác của ứng dụng; chưa có mới mở tab mới. Nhiều tab cùng một thư mục chỉ có khi bạn tự mở trong ứng dụng.
- Ngăn trái: Màn hình nền lên ngay dưới Trang chủ; "Thư mục cá nhân" gọn lại thành *Cá nhân*; OneDrive cùng các ổ, thư mục đã ghim của Google Drive và dịch vụ đám mây khác nằm trong cụm mới *Đám mây* ở dưới. Các cụm bấm vào tiêu đề để mở, thu gọn như khối Hiệu năng, và nhớ cho lần sau. Cụm *Đã ghim* chỉ hiện khi có thư mục ghim khác.

**Sửa lỗi**

- Hình thu nhỏ hiện ngay sau F5, không cần chuyển tab rồi quay lại: trước đây tệp vừa tải xong được đổi tên thành ảnh, hoặc ảnh đang ghi dở lúc mở thư mục, chỉ hiện biểu tượng loại tệp. Ảnh đang bị ứng dụng khác giữ được tự thử lại, ảnh đổi nội dung thì có hình mới.
- Thư mục Tải về, Tài liệu… đã dời sang ổ khác hiện đúng biểu tượng của nó ở ngăn trái thay vì biểu tượng thư mục thường.
- Trở lại một tab có mục đang chọn, hoặc mở tới một tệp, thì danh sách cuộn tới đúng mục đó.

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

## 1.6.0 (2026-12-27)

**New**

- Tidy tabs button (the broom next to +): closes tabs open at the same address and keeps one. It is dimmed when there are no duplicates. The tab you are viewing is always kept, a split tab only counts as a duplicate when both panes match, and Ctrl+Shift+T reopens what was closed. Also in the tab's right-click menu.

**Changed**

- With Antigravity at the "Edit files" level, the Agent can now delete, rename and move files and edit shortcuts (.lnk). These need a command, and this level used to block every command, so Full access was required. Commands run in Antigravity's sandbox and can only write inside the working folder.

**Fixed**

- When Antigravity is blocked while editing a file, the app no longer wrongly says Full access is needed, and it refreshes the list after the Agent edits files.
- With many tabs open, tabs now get narrower instead of running over the + button and the window buttons.
- The program files no longer carry folder paths of the PC they were built on.

## 1.5.0 (2026-12-27)

**New**

- Larger copy, move and delete jobs run in their own window, separate from the app: closing AI File Manager no longer stops them. Open the app again to see a running job, and undo it afterwards as usual.
- The window shows the speed with a chart, data, file count, elapsed and remaining time, the list of files, and progress on the taskbar. Pause and Cancel are there; the X button minimizes the window while a job is running, it doesn't stop it.
- One failing file (open in another program, access denied…) no longer ruins the whole job: choose Try again, Skip, Skip all errors or Stop.
- Jobs on the same drive wait in line; jobs on different drives run side by side. The PC doesn't fall asleep while a job is running.
- Small jobs that finish in an instant don't open a window.

**Fixed**

- Large files are copied under a temporary name and renamed at the end, so an interrupted job never leaves a file that looks complete but isn't.
- Delete on a memory card, USB stick or network drive (no Recycle Bin) asks to delete permanently right away, like File Explorer, instead of failing and requiring Shift+Delete. The same goes for files too large, or paths too long, for the Recycle Bin.
- When only some of the selected items can't go to the Recycle Bin, only those are deleted permanently; the others still go there.

## 1.4.0 (2026-12-26)

**New**

- Phones, tablets and cameras plugged in over USB are recognized. They show in This PC, the folder tree and the address bar, appear when plugged in and go away when unplugged.
- A device can be browsed like any folder, with copy and move in both directions (drag and drop, copy, paste, split view), rename, new folder and delete. A phone has no Recycle Bin, so deleting is permanent and the app always asks first.
- Opening a file on a device opens a read-only copy on the PC. To edit it, copy it to the PC first.
- The phone must be unlocked and set to "File transfer" in its USB notification; in charge-only mode Windows doesn't show its files.

**Fixed**

- Split view started from the command line accepts Home and This PC in the right pane.

## 1.3.1 (2026-12-22)

**Fixed**

- Results of a search inside a folder show thumbnails (pictures, videos, documents, folders with pictures inside), loaded only for the part in view so large result lists stay light.
- Opening a folder from search results and pressing Back returns to those same results: the typed text is still there, nothing is searched again, and the folder just opened is selected. Works for both folder search and whole-computer search.
- Back and Forward keep the scroll position instead of jumping to the top, in every view, in both panes, for ordinary folders and search results alike.

## 1.3.0 (2026-12-16)

**New**

- Folders that other apps open straight in File Explorer (buttons like "Show in folder", "Open with File Explorer") are taken over too: the folder opens in the app with that file selected, and the File Explorer window closes by itself. Works while the app is running and "Open folders with AI File Manager" is on; File Explorer windows you open yourself (Win+E, the taskbar, or from a File Explorer window) are left alone. Can be turned off in Settings › General.
- A folder opened by another app goes to the tab that already shows it, even in another window of the app; only otherwise does a new tab open. The same folder in several tabs is only ever your own doing inside the app.
- Left pane: Desktop sits right under Home; "Personal folders" is now *Personal*; OneDrive and the pinned drives and folders of Google Drive and other cloud services are in a new *Cloud* cluster below it. Click a cluster's heading to open or fold it, like Performance; the choice is remembered. *Pinned* shows only when other folders are pinned.

**Fixed**

- Thumbnails appear right after F5, without switching tabs and back: a download just renamed to a picture, or a picture still being written when the folder was opened, used to keep its file type icon. A picture another app is holding is tried again by itself, and a picture whose content changed gets a new thumbnail.
- Downloads, Documents… moved to another drive show their own icon in the left pane instead of the plain folder icon.
- Coming back to a tab with a selected item, or opening straight to a file, scrolls the list to that item.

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
