# Tính năng và cách dùng

[← README](../../README.md) · [Mục lục tài liệu](../README.md)

## Tính năng

- **Bố cục như File Explorer**: Trang chủ (Thư mục hay dùng + Gần đây), Máy này, ngăn điều hướng, ô địa chỉ dạng mảnh, thanh lệnh, khung chi tiết.
- **Tab và chia đôi**: Ctrl+T / Ctrl+W, chuột giữa mở tab nền, kéo đổi chỗ tab, hai ngăn cạnh nhau; mở lại ứng dụng thì các tab được mở lại.
- **7 kiểu xem**: Chi tiết, Chi tiết gọn, Biểu tượng lớn / vừa / nhỏ, Danh sách, Ô; nhóm, chọn và đổi thứ tự cột, nhớ bố cục theo từng thư mục.
- **Tìm tức thì**: trong thư mục đang mở và mọi thư mục con, hoặc cả máy. Ở bản cài, dịch vụ nền đọc bảng MFT và nhật ký USN của ổ C: nên kết quả cả máy hiện gần như ngay.
- **Cú pháp tìm**: `ext:`, `kind:`, `size:`, `date:`, `name:"…"`; gõ không dấu vẫn tìm ra tên có dấu.
- **Một bảng chuột phải duy nhất**: lệnh của ứng dụng, của Windows và của phần mềm khác (Gửi tới, WinRAR, 7-Zip, Notepad++…) trong cùng một bảng theo giao diện ứng dụng, không trùng lệnh.
- **Khung Xem trước**: các trang Word, Excel, PowerPoint, PDF; tệp chữ và mã nguồn; bên trong tệp zip và thư mục.
- **Kéo thả OLE** sang và từ ứng dụng khác, kéo bằng chuột phải, rê lên tab để chuyển tab.
- **Chép nhanh nhiều tệp nhỏ**: trên ổ SSD, thư mục nhiều tệp được chép và xoá nhiều tệp cùng lúc; ổ quay và ổ chưa rõ loại vẫn chép lần lượt.
- **Cửa sổ chép, chuyển, xoá tách rời**: việc lớn chạy trong cửa sổ riêng, đóng ứng dụng vẫn chạy tiếp.
- **Điện thoại, máy tính bảng, máy ảnh** cắm USB hiện ở Máy này, chép và chuyển hai chiều.
- **Hoàn tác / làm lại có nhật ký trên đĩa**: xoá, chuyển, chép, đổi tên, thư mục mới, nén / giải nén ZIP; mở lại ứng dụng vẫn hoàn tác được.
- **Hộp trùng tên** như File Explorer (thay / bỏ qua / chọn từng tệp).
- **Khung Agent**: khung dạng cửa sổ dòng lệnh nối với CLI `claude` hoặc `agy` thật, ba mức quyền.
- **Giao diện song ngữ**: tiếng Anh và tiếng Việt. Mặc định theo ngôn ngữ hiển thị của Windows; đổi trong Cài đặt.
- **Bộ cài dạng wizard** có bảo trì (sửa đổi / cài lại / gỡ) và chế độ cài không giao diện.

## Dùng hằng ngày

**Ngăn điều hướng**: hai thẻ ở đầu ngăn. *Truy cập nhanh* (mặc định) gồm các lối tắt bấm một lần là tới, không mở xổ: Trang chủ, Màn hình nền và Máy này (cùng Mạng, Thư viện khi bật), rồi các cụm bấm vào tiêu đề để mở hay thu gọn: *Đã ghim* (thư mục ghim vào Truy cập nhanh, khi có), *Cá nhân* (Tải về, Tài liệu, Ảnh, Nhạc, Video, Thùng rác) và *Đám mây* (OneDrive, cùng các ổ và thư mục đã ghim của Google Drive hay dịch vụ đám mây khác). Trong một cụm, kéo hàng hoặc chuột phải › *Đưa lên* / *Đưa xuống* để đổi thứ tự; chuột phải vào thư mục › *Ghim vào Truy cập nhanh* / *Bỏ ghim khỏi Truy cập nhanh*. Dưới các lối tắt là hai khối mở ra đóng lại được. *Cây thư mục* chỉ gồm các ổ đĩa, mỗi ổ mở xuống theo thư mục thật, và tự mở tới thư mục đang xem. Khối *Hiệu năng* cho nhìn nhanh bộ xử lý, bộ nhớ, từng ổ đĩa, mạng và từng card đồ hoạ như thẻ Hiệu năng của Trình quản lý tác vụ (chỉ đo khi khối đang hiện; bấm một hàng để mở Trình quản lý tác vụ). Khối *Công cụ hệ thống* gom những thứ có khi bấm chuột phải vào nút Start hoặc màn hình nền: Ứng dụng đã cài, Tuỳ chọn nguồn, Trình xem sự kiện, Hệ thống, Trình quản lý thiết bị, Kết nối mạng, Quản lý đĩa, Quản lý máy tính, Terminal (mở tại thư mục đang xem; bản quản trị thì Windows hỏi trước), Trình quản lý tác vụ, Cài đặt Windows, Chạy lệnh, Cài đặt màn hình, Cá nhân hoá.

**Trang chủ và Máy này**: Trang chủ có khối "Thư mục hay dùng" (thư mục Windows ghi nhận hay mở, trừ thư mục ghim và thư mục cá nhân vì đã là lối tắt ở ngăn điều hướng) và khối "Gần đây", lọc theo loại bằng dãy nút dưới tiêu đề (Tài liệu, Bảng tính, Trình chiếu, PDF, Hình ảnh, Bản vẽ). Máy này có khối "Ổ đĩa và thiết bị" (mỗi ổ kèm biểu tượng của Windows, thanh dung lượng và dòng "x GB còn trống trong tổng số y GB") và, khi có, khối "Vị trí mạng"; các thư mục quen nằm ở Trang chủ và ngăn trái, như Windows 11. Cả hai trang và ngăn trái dùng đúng biểu tượng File Explorer đang hiện. Chọn nơi mở ứng dụng ở Cài đặt › Chung › Mở ứng dụng tại.

**Tìm**: Ctrl+F, Ctrl+E hoặc F3. Viên bên trái ô chọn chế độ *Thư mục* (thư mục đang mở VÀ mọi thư mục con) hoặc *Cả máy* (theo tên trên các ổ đã chọn, bánh răng trong ô). Esc xoá ô tìm, về thư mục. Nút phễu có ba cột Loại, Ngày sửa, Cỡ; bấm một ô thì ứng dụng ghi điều kiện vào ô tìm. Gõ tay cũng được, ghép nhiều điều kiện bằng dấu cách:

| Cú pháp | Ý nghĩa |
|---|---|
| `ext:pdf` hoặc `*.pdf` | theo đuôi tệp |
| `kind:anh` | theo loại: `thu_muc`, `tai_lieu`, `anh`, `nhac`, `video`, `nen`, `chuong_trinh` |
| `size:>10MB` hoặc `size:lon` | theo cỡ: `rong`, `rat_nho`, `nho`, `vua`, `lon`, `rat_lon`, `khong_lo` |
| `date:hom_nay` hoặc `date:>2026-01-01` | theo ngày: `hom_qua`, `tuan_nay`, `thang_nay`, `nam_nay`… |
| `name:"bản vẽ"` hoặc `"bản vẽ"` | cả cụm đúng thứ tự |

Chữ thường không cần dấu: `ban ve` vẫn tìm ra `Bản vẽ`.

**Chuột phải**: một bảng duy nhất cho mọi lệnh. Hàng nút trên cùng có Cắt, Chép, Đổi tên, Sao chép đường dẫn, Chia sẻ, Xoá; bên dưới xếp theo nhóm: mở (Mở bằng, Sửa, In, tab mới, cửa sổ mới, Terminal), nén (ZIP, WinRAR, 7-Zip), ứng dụng khác (Notepad++, PDF24…), Windows (Gửi tới, Tạo lối tắt, Cấp quyền truy cập, Khôi phục bản trước…) và Thuộc tính. Cắt, chép, dán, đổi tên, xoá đi qua ứng dụng nên hoàn tác được. Giữ Shift để có thêm lệnh mở rộng của Windows. Lâu không mở bảng thì lần đầu có thể thêm vài hàng sau một thoáng, vì có ứng dụng trả lời Windows chậm. Phím Menu hoặc Shift+F10 mở bảng tại mục đang chọn; Alt+Enter mở hộp Thuộc tính. Chuột phải vào tab có Tab mới, Nhân đôi tab, Đóng tab, Đóng các tab bên phải, Đóng các tab khác.

**Khung Xem trước**: Word, Excel, PowerPoint, PDF hiện từng trang, lật bằng ‹ › hoặc lăn chuột. Tệp chữ và mã nguồn hiện phần đầu, tệp zip và thư mục liệt kê bên trong. Chỗ ngắt trang Word có thể lệch chút ít so với Word; biểu đồ và ảnh EMF / WMF không được vẽ.

**Kéo thả**: kéo mục vào thư mục, sang ngăn kia, vào lối tắt / ổ đĩa ở ngăn trái, hoặc sang ứng dụng khác (và ngược lại). Cùng ổ là chuyển, khác ổ là chép; giữ Ctrl để chép, Shift để chuyển, Alt để tạo lối tắt. Kéo bằng chuột phải: thả ra thì hỏi Sao chép / Di chuyển / Tạo lối tắt / Huỷ. Rê mục đang kéo lên một tab chừng nửa giây thì chuyển sang tab đó.

**Hoàn tác, Làm lại**: Ctrl+Z hoàn tác việc gần nhất (bấm tiếp để lùi dần); Ctrl+Y (hoặc Ctrl+Shift+Z) làm lại. Cũng có ở nút "…" của thanh lệnh. Làm việc mới thì không làm lại được nữa. Nhật ký hoàn tác được lưu nên mở lại ứng dụng vẫn hoàn tác được.

**Trùng tên khi dán, thả, chuyển sang ngăn kia**: hỏi như File Explorer: "Thay các tệp ở đích", "Bỏ qua các tệp này" hoặc "Để tôi chọn từng tệp" (bảng hai cột; đánh dấu cả hai thì bản mang tới thêm " (2)"). Thư mục cùng tên thì gộp. Thay vẫn hoàn tác được vì bản ở đích vào Thùng rác trước; ổ không có Thùng rác (USB, ổ mạng) thì chỉ bỏ qua hoặc giữ cả hai. Tạo mới trùng tên thì tự thêm " (2)".

**Cửa sổ chép, chuyển, xoá**: việc lớn mở một cửa sổ riêng có tốc độ kèm đồ thị, dung lượng, số tệp, thời gian đã chạy và còn lại, danh sách từng tệp; việc xong ngay thì không bật cửa sổ. Có *Tạm dừng* và *Huỷ*; bấm × khi còn việc thì cửa sổ chỉ thu nhỏ. Đóng AI File Manager thì việc vẫn chạy tới khi xong, mở lại vẫn hoàn tác được. Tệp bị lỗi thì chọn Thử lại, Bỏ qua, Bỏ qua mọi lỗi hoặc Dừng. Việc cùng ổ xếp hàng, khác ổ chạy song song. Chép với điện thoại dùng cửa sổ của Windows.

**Xoá ở ổ không có Thùng rác** (USB, thẻ nhớ, ổ mạng): Delete hỏi xoá vĩnh viễn ngay, như File Explorer.

**Điện thoại, máy ảnh**: cắm cáp, mở khoá và chọn "Truyền tệp" trên thông báo USB; thiết bị hiện ở Máy này. Duyệt, chép và chuyển hai chiều, đổi tên, tạo thư mục, xoá như thư mục thường. Xoá trên thiết bị là xoá hẳn nên luôn hỏi trước; không có Hoàn tác và hình thu nhỏ; mở tệp là mở bản sao chỉ đọc trên máy; ô tìm chỉ lọc trong thư mục đang mở.

**Nén / giải nén ZIP**: chọn mục, "…" › Nén thành tệp ZIP (tạo .zip cạnh các mục và vào đổi tên ngay). Chọn tệp .zip, "…" › Giải nén tất cả (mỗi tệp giải vào thư mục mới cùng tên, cạnh nó). Cả hai hoàn tác được.

**Cài đặt**: nút bánh răng ở góc phải thanh lệnh mở trang Cài đặt trong một tab; bấm lần nữa khi đang xem trang đó thì đóng tab và quay về tab trước.

**Tỷ lệ giao diện**: Cài đặt › Giao diện › Tỷ lệ giao diện đặt cỡ của chữ, biểu tượng và các nút trong riêng ứng dụng này. *Theo Windows* (mặc định) dùng tỷ lệ màn hình đặt trong Cài đặt Windows › Hệ thống › Màn hình; thấy nhỏ quá hay to quá thì ghim một mức từ 100% tới 250%. Đổi là áp ngay, không phải mở lại. Ứng dụng cũng theo mục "Cỡ chữ" trong phần Trợ năng của Windows. Khi chữ lớn hoặc cửa sổ hẹp, giao diện tự xếp lại thay vì cắt chữ: hàng lựa chọn dài gập thành một nút xổ xuống, điều khiển trong thẻ Cài đặt xuống dưới phần chữ, ô địa chỉ dồn các thư mục đầu vào "…".

**Tuỳ chọn thư mục**: các công tắc của hộp Folder Options trong File Explorer nằm trong Cài đặt, ở đúng nhóm của chúng; ô tìm của Cài đặt tìm ra theo tên. *Chung*: bấm một lần để mở mục (Ctrl / Shift vẫn là chọn), hiện thanh trạng thái. *Giao diện*: đường dẫn đầy đủ trên tiêu đề tab. *Tệp và thư mục*: ẩn tệp hệ thống được bảo vệ, tô màu tên tệp NTFS được nén hoặc mã hoá, biểu tượng loại tệp trên hình thu nhỏ, gợi ý khi rê chuột vào mục (loại, kích thước, ngày; thư mục có thêm dung lượng), xem trước tài liệu ở khung xem trước, gõ trong danh sách thì chọn mục hay đưa vào ô tìm. *Ngăn điều hướng*: ẩn ổ trống, hiện chữ ổ đĩa, hiện Máy này, hiện Mạng. *Tìm kiếm*: không dùng chỉ mục khi tìm tên tệp, tìm cả thư mục hệ thống, luôn tìm cả tên lẫn nội dung tệp. Cài đặt › Nâng cao › *Khôi phục tuỳ chọn thư mục mặc định* đưa tất cả về mặc định của Windows. Không đưa sang vì không áp dụng ở đây: luôn hiện menu, chạy tiến trình riêng, trình hướng dẫn chia sẻ, thông báo của nhà cung cấp đồng bộ.

**Kiểu xem, Hiện, Nhóm theo**: nút Xem có Chi tiết, Chi tiết gọn, Biểu tượng lớn / vừa / nhỏ, Danh sách, Ô; Ctrl+Shift+1…8 như File Explorer; Ctrl + lăn chuột đổi cỡ. Xem › Hiện: ô đánh dấu, đuôi tên tệp, mục ẩn, khung bên phải. Sắp xếp › Thêm…: chọn trong mọi thuộc tính Windows (tác giả, album, kiểu máy ảnh…) để sắp xếp, nhóm và làm cột. Sắp xếp › Nhóm theo: không, tên, ngày sửa, loại, kích thước, ngày tạo; bấm tiêu đề nhóm để thu gọn / mở. Kiểu Chi tiết: chuột phải hàng tiêu đề để chọn cột, đổi thứ tự; kéo mép tiêu đề để đổi bề rộng; Ctrl + dấu cộng (bàn phím số) giãn vừa nội dung. Bố cục, sắp xếp, nhóm được nhớ theo từng thư mục.

**Tab và mở lại phiên**: Ctrl+T tab mới, Ctrl+W đóng tab, Ctrl+Tab / Ctrl+Shift+Tab chuyển vòng, Ctrl+1…8 tới tab thứ mấy, Ctrl+9 tab cuối, Ctrl+Shift+T mở lại tab vừa đóng; kéo tab để đổi chỗ. Nút hình chổi cạnh nút + (hoặc chuột phải vào tab › *Dọn tab trùng địa chỉ*) đóng các tab mở cùng một địa chỉ, giữ lại một. Bấm chuột giữa vào thư mục (ở mọi kiểu xem, ngăn trái, ô địa chỉ) hoặc chọn thư mục rồi bấm Ctrl+Enter thì mở trong tab nền; chuột giữa vào tab thì đóng. Đóng cửa sổ rồi mở lại: các tab, tab đang xem và chia đôi được mở lại; đổi ở Cài đặt › Chung › Khi mở lại. Tab Cài đặt luôn một ngăn, không chia đôi.

**Ô địa chỉ**: mũi tên sau mỗi mảnh mở danh sách thư mục con; mũi tên đầu mở Trang chủ, thư mục quen, Máy này, ổ đĩa; mảnh "…" mở các mảnh bị ẩn. Bấm chỗ trống, Alt+D, Ctrl+L hoặc F4 để gõ, có gợi ý (↑ ↓ chọn, Tab nhận để gõ tiếp, Enter đi, Esc thôi). Nhận đường dẫn thường hoặc tương đối, `\\máy\thư_mục`, `%BIẾN%` (ví dụ `%TEMP%`), `shell:tên` (ví dụ `shell:Downloads`), đường dẫn tệp (mở thư mục chứa và chọn tệp), và lệnh `cmd`, `powershell`, `wt` (mở ở thư mục đang xem).

## Phím tắt

Bấm F1 (hoặc Cài đặt › Nâng cao › Phím tắt) để xem đủ mọi phím tắt. Hay dùng nhất:

| Phím | Việc |
|---|---|
| Ctrl+Shift+N | Thư mục mới |
| F2 | Đổi tên (Enter đồng ý, Esc thôi) |
| Ctrl+X / C / V | Cắt / Chép / Dán (dùng chung bảng tạm với File Explorer) |
| Delete | Xoá vào Thùng rác |
| Shift+Delete | Xoá vĩnh viễn (hỏi lại; **không hoàn tác được**) |
| Ctrl+Z / Ctrl+Y | Hoàn tác / Làm lại |
| Ctrl+A | Chọn hết; Ctrl+bấm, Shift+bấm chọn thêm / chọn một đoạn |
| Kéo chuột từ chỗ trống | Quét chọn nhiều mục; giữ Shift để thêm, Ctrl để đảo |
| Ctrl+Shift+C | Sao chép đường dẫn |
| Alt+Enter | Thuộc tính |
| Alt+Trái / Phải / Lên, Backspace | Lùi / Tới / Lên thư mục cha; Backspace = Lùi |
| Tab | Đổi ngăn khi chia đôi |
| F5 / F11 | Tải lại / Toàn màn hình |
| Ctrl+N | Cửa sổ mới |
| Ctrl+Shift+T | Mở lại tab vừa đóng |
| Ctrl+Enter | Mở thư mục đang chọn trong tab nền |
| Ctrl+B | Hiện / ẩn ngăn điều hướng |
| Alt+Q | Ngăn điều hướng: Truy cập nhanh ↔ Cây thư mục |
| Alt+S | Bật / tắt chia đôi |
| Alt+P / Alt+A | Mở / đóng khung Xem trước / khung Agent |
| Ctrl+dấu phẩy | Mở / đóng Cài đặt |

**Chuột**: chuột giữa vào thư mục mở tab nền, chuột giữa vào tab thì đóng tab; nút Lùi / Tới của chuột hoạt động ở mọi chỗ trong cửa sổ; Ctrl + lăn chuột đổi cỡ kiểu xem (Nội dung, Ô, Chi tiết, Danh sách, rồi biểu tượng nhỏ tới rất lớn).

**Bàn di chuột (laptop)**: cuộn hai ngón mượt theo từng điểm ảnh; chụm / tách hai ngón đổi cỡ kiểu xem như Ctrl + lăn chuột; chạm hai ngón là chuột phải. Bàn di chuột không có nút giữa, nên mỗi việc của chuột giữa đều có lối khác: Ctrl+Enter hoặc chuột phải › *Mở trong tab mới* để mở tab, dấu × hoặc Ctrl+W để đóng tab. Muốn có chuột giữa thật: Cài đặt Windows › Bluetooth & thiết bị › Bàn di chuột › Cử chỉ ba ngón › Chạm › *Nút chuột giữa*. Vuốt ba, bốn ngón là của Windows (đổi cửa sổ, màn hình nền), ứng dụng không nhận được.

## Chưa có ở bản này

- Lệnh tệp chưa dùng được ngay trên danh sách kết quả tìm "Cả máy" (mở thư mục chứa tệp trước).
