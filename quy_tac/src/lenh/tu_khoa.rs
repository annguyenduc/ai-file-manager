// Bảng từ khoá cho việc `lenh`. Ghi có dấu, cách nhau bằng dấu chấm phẩy.
// Dấu `!` ở đầu: chỉ khớp khi người dùng gõ có dấu (bỏ dấu thì dễ lẫn với từ khác).
use super::phan_loai::Loai;

pub const NHOM: &[(&str, Loai)] = &[
    (
        "mở; open; xem; đọc; chạy; bật; coi; khởi động; khởi chạy; view; mở giúp; mở hộ; xem thử; mở thử; \
         cho xem; ngó; !dòm; launch; mo ra",
        Loai::Mo,
    ),
    (
        "gửi; gởi; gữi; send; mail; email; share; chia sẻ; chuyển tiếp; forward; fw; đính kèm; attach; \
         qua zalo; chuyển; đưa; !bắn; !quăng; !đẩy; !ném; gửi đi; gửi cho; gửi tới; gửi qua; gửi sang; nộp; goi",
        Loai::Gui,
    ),
    (
        "đổi tên; đặt tên; sửa tên; đặt lại tên; sửa lại tên; đổi lại tên; chỉnh tên; chỉnh lại tên; \
         rename; viết lại tên; tên; làm lại tên; chỉnh sửa tên; chỉnh sửa lại tên; đánh lại tên; \
         sửa giúp tên; sửa hộ tên; sửa cái tên; đổi cái tên; đổi giúp tên; đặt giúp tên; sắp xếp lại tên",
        Loai::Ten,
    ),
    ("chuẩn hoá; chuẩn hóa; chuẩn; chuan hoa", Loai::Chuan),
    ("đồng bộ; đồng nhất; thống nhất; nhất quán; đồng loạt", Loai::Dong),
    (
        "theo mẫu; tệp mẫu; file mẫu; giống; cùng kiểu; cùng dạng; cùng một kiểu; cùng một dạng; \
         cùng 1 kiểu; cùng 1 dạng; theo tệp; theo file; như tệp; như file; theo kiểu; theo tên; \
         theo cái; y như; y hệt; làm mẫu; theo đúng tệp; theo đúng mẫu; cùng tên; cùng một tên; \
         cùng 1 tên; theo cùng; cùng cách; cùng một cách; như cái; theo bản; theo dạng của; một kiểu; 1 kiểu; \n         một dạng; như nhau; đồng đều; thành một kiểu",
        Loai::DongMau,
    ),
    ("rác; dọn; dọn dẹp; dọn sạch; dọn giúp; clean; cleanup; clean up", Loai::Rac),
    (
        "tệp tạm; file tạm; làm sạch; tệp thừa; file thừa; trùng lặp; tệp trùng; file trùng; \
         linh tinh; vô dụng; dư thừa; đồ thừa; bản sao thừa; không cần thiết; thừa thãi; !thừa; xoá được; \n         xóa được; bỏ được; bỏ đi được; không cần nữa; không dùng nữa; không cần dùng; không dùng tới; \n         không dùng đến; tệp bỏ; đồ bỏ; nào trùng; bị trùng; trùng nhau; trùng tên",
        Loai::RacYeu,
    ),
    ("xoá; xóa; delete; remove; del; loại bỏ; xoá bỏ; xóa bỏ; huỷ; hủy", Loai::Xoa),
    (
        "nén; zip; rar; giải nén; unzip; extract; in; print; sao chép; copy; chép; di chuyển; move; \
         tạo; tìm; search; convert; xuất; đổi đuôi; đổi định dạng; chuyển đổi; tải; upload; download; \
         sao lưu; backup; ký số; ký tên; mã hoá; mã hóa; mật khẩu; gộp; ghép; merge; !nối; tách; split; \
         dịch; tóm tắt; so sánh; sắp xếp; !đếm; ghim; lưu; scan; quét; chỉnh sửa; soạn; khôi phục; \
         phục hồi; format; phân loại; gắn nhãn; đánh dấu; thu nhỏ; resize; xoay; đặt lịch; !nhắc; \
         hẹn giờ; !cắt; !dán; !ẩn; !khoá; !khóa; !vẽ; !viết; !tính; !cài; cài đặt; gỡ cài đặt; \
         !thêm; !chèn; in ra; đổi màu; ghi đĩa; đổi sang; chuyển sang; chuyển thành; \
         chuyển vào; chuyển ra; chuyển về; lưu thành; xuất ra; !kéo; !thả; mua; !bán; đặt mật khẩu; \
         kiểm tra chính tả; sửa lỗi; sửa nội dung; !tắt; !đóng; đặt làm; gọi điện; tra cứu; \
         đổi phông; đổi font; căn lề; đánh số trang",
        Loai::Ngoai,
    ),
];

/// Câu hỏi thông tin: không phải yêu cầu làm một trong năm việc.
pub const CAU_HOI: &str = "dung lượng; kích thước; thuộc tính; bao nhiêu; thời tiết; mấy giờ; là gì; \
    tại sao; vì sao; ở đâu; thế nào; bao giờ; khi nào; ai tạo; ai sửa; của ai; nghĩa là";

/// Đồng bộ lên nơi khác (không phải đồng bộ tên theo tệp mẫu).
pub const NOI_DONG_BO_KHAC: &str = "đám mây; máy chủ; điện thoại; drive; cloud; onedrive; dropbox; \
    server; icloud; lên mạng; máy khác; ổ cứng; usb; sharepoint; nas";

/// Loại tệp người dùng hay gọi tên -> các đuôi tương ứng.
pub const LOAI_TEP: &[(&str, &[&str])] = &[
    ("excel; exel; ecxel; bảng tính; xlsx; xls", &["xlsx", "xls", "xlsm", "xlsb"]),
    ("word; docx; văn bản; wod", &["docx", "doc", "docm"]),
    ("pdf", &["pdf"]),
    ("cad; autocad; dwg; dxf; bản vẽ; acad", &["dwg", "dxf"]),
    (
        "ảnh; hình; hình ảnh; jpg; jpeg; png; photo; image; ảnh chụp; tấm ảnh; bức ảnh; tấm hình",
        &["jpg", "jpeg", "png", "gif", "bmp", "tif", "tiff", "heic", "webp"],
    ),
    ("powerpoint; ppt; pptx; slide; trình chiếu; thuyết trình; power point", &["pptx", "ppt", "ppsx"]),
    ("video; phim; clip; mp4", &["mp4", "mov", "avi", "mkv", "wmv"]),
    ("âm thanh; ghi âm; nhạc; mp3; audio", &["mp3", "wav", "m4a", "wma"]),
    ("tệp nén; file nén; zip; rar; 7z", &["zip", "rar", "7z"]),
    ("txt; text; văn bản thuần; notepad", &["txt"]),
    ("bộ cài; cài đặt; exe; msi; setup; chương trình cài", &["exe", "msi"]),
    ("csv", &["csv"]),
    ("sketchup; skp", &["skp"]),
    ("revit; rvt", &["rvt"]),
    ("photoshop; psd", &["psd"]),
];

/// Tên gọi tắt của ứng dụng: khoá là một chữ trong tên ứng dụng (không dấu, viết thường).
pub const BI_DANH: &[(&str, &str)] = &[
    ("autocad", "cad; acad; auto cad; autocad"),
    ("word", "ms word; winword; wod; word"),
    ("excel", "exel; ecxel; excel; ex cel"),
    ("powerpoint", "ppt; power point; powerpoint; pp"),
    ("acrobat", "adobe reader; acrobat reader; trinh doc pdf; phan mem doc pdf; phan mem pdf; adobe pdf"),
    ("foxit", "foxit reader; foxit"),
    ("notepad", "note pad; notepad; not pad"),
    ("notepad++", "notepad++; npp; notepad plus"),
    ("chrome", "trinh duyet; gg chrome; chrome"),
    ("edge", "trinh duyet; edge"),
    ("firefox", "trinh duyet; firefox"),
    ("photoshop", "ps; pts; photoshop"),
    ("illustrator", "ai; illustrator"),
    ("sketchup", "su; sketch up; sketchup"),
    ("photos", "trinh xem anh; phan mem xem anh"),
    ("photo", "trinh xem anh; phan mem xem anh"),
    ("paint", "paint"),
    ("code", "vscode; vs code"),
    ("revit", "revit"),
    ("outlook", "outlook"),
    ("winrar", "winrar"),
    ("vlc", "vlc"),
    ("project", "ms project"),
    ("onenote", "one note"),
    ("3ds", "3dsmax; 3d max; 3ds max"),
    ("libreoffice", "libre office; libre"),
    ("wps", "wps"),
];
