//! Đọc luồng stream-json của hai CLI (mỗi dòng một JSON) thành sự kiện chung cho khung
//! "terminal": chữ chạy dần, công cụ bắt đầu / xong, bị từ chối quyền, hết lượt.
//!
//! **Antigravity** (đã ghi thật bằng agy 1.5.23, xem kiểm thử `agy_that`):
//! `{"event":"init","conversation_id":..,"init":{"model","cwd","permission_mode",..}}` lúc mở;
//! `{"event":"step_update","step_update":{"step_index","state":"ACTIVE|DONE|ERROR","step_type":
//! "agent_response|tool|user_input|system_message", "text_delta", "tool_name", "tool_info":
//! {"name","parameters","output","error":{"message"}}, "usage"}}` trong lượt; và mỗi lượt một
//! `{"event":"result","result":{"status":"SUCCESS|ERROR","response","error","duration_seconds",
//! "usage":{"input_tokens","output_tokens"},"finished_reason"}}`.
//!
//! **Claude Code** (`-p --input-format stream-json --output-format stream-json --verbose
//! --include-partial-messages`; theo tài liệu SDK, chưa chạy thật ở máy này):
//! `{"type":"system","subtype":"init","session_id","model","cwd",..}`;
//! `{"type":"stream_event","event":{"type":"content_block_delta","delta":{"type":"text_delta",
//! "text"}}}` (chữ chạy dần); `{"type":"assistant","message":{"id","content":[{"type":"text"},
//! {"type":"tool_use","id","name","input"}]}}`; `{"type":"user","message":{"content":[{"type":
//! "tool_result","tool_use_id","content","is_error"}]}}`; và mỗi lượt một `{"type":"result",
//! "subtype":"success|error_*","is_error","result","duration_ms","total_cost_usd","usage",
//! "session_id","permission_denials":[{"tool_name","tool_use_id","tool_input"}]}`.

use crate::noi_chay::NoiChay;
use serde_json::Value;
use std::collections::{HashMap, HashSet};

/// Kết thúc một lượt.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct KetThuc {
    pub thanh_cong: bool,
    /// Lời báo lỗi nguyên văn khi không thành công.
    pub loi: String,
    pub giay: Option<f64>,
    pub token_vao: Option<u64>,
    pub token_ra: Option<u64>,
    /// Chi phí (USD) nếu CLI báo (Claude Code).
    pub chi_phi: Option<f64>,
    /// Mã phiên để nối tiếp.
    pub phien: Option<String>,
    /// Lượt bị ngắt giữa chừng (agy: finished_reason = interrupted).
    pub bi_ngat: bool,
}

/// Một sự kiện đã hiểu.
#[derive(Debug, Clone, PartialEq)]
pub enum SuKien {
    /// Phiên đã khởi động.
    Init { phien: Option<String>, mo_hinh: String, thu_muc: String, che_do_quyen: String },
    /// Một mẩu chữ trả lời (chạy dần).
    Chu(String),
    /// Công cụ bắt đầu (hoặc có thêm chi tiết): `ten` là tên hiện (Bash, Edit, Read...),
    /// `ten_goc` là tên của CLI, `tom_tat` là lệnh / tệp / mẫu tìm.
    CongCu { id: String, ten: String, ten_goc: String, tom_tat: String },
    /// Công cụ xong: nội dung kết quả (đã là chữ), có lỗi không.
    KetQuaCongCu { id: String, noi_dung: String, loi: bool },
    /// Công cụ bị từ chối vì mức quyền.
    TuChoi { id: String, ten: String, ten_goc: String, tom_tat: String, ly_do: String },
    /// CLI hỏi xin phép dùng một công cụ (chỗ terminal hiện "Do you want to proceed?").
    /// `ma` là mã câu hỏi để trả lời bằng [`dong_tra_loi_quyen`]; `dau_vao` là tham số của
    /// công cụ (gửi lại nguyên khi cho phép); `goi_y` là các luật CLI đề xuất cho "luôn cho phép".
    XinPhep { ma: String, id: String, ten: String, ten_goc: String, tom_tat: String, ly_do: String, dau_vao: Value, goi_y: Option<Value> },
    /// CLI rút lại một câu hỏi xin phép (lượt bị dừng).
    HuyXinPhep { ma: String },
    /// Yêu cầu điều khiển mà ứng dụng không hỗ trợ: phải trả lỗi ([`dong_bao_loi_yeu_cau`])
    /// để CLI không chờ mãi.
    YeuCauLa { ma: String, loai: String },
    /// Lượt xong.
    XongLuot(KetThuc),
    /// Tiến độ giữa lượt (chỉ để hiện dòng trạng thái, không vào bản ghi).
    TienDo(TienDo),
}

/// Điều mô hình đang làm lúc chưa có chữ hay công cụ nào để hiện (Claude Code báo qua các
/// tin `system` và `stream_event`).
#[derive(Debug, Clone, PartialEq)]
pub enum TienDo {
    /// Đã gửi yêu cầu, đang chờ máy chủ trả lời.
    ChoMayChu,
    /// Đang suy nghĩ; `token` là số token suy nghĩ ước lượng của khối này.
    SuyNghi { token: u64 },
    /// Đang viết tham số cho công cụ (nội dung tệp, lệnh...): `byte` đã nhận, `tom_tat` là tệp /
    /// lệnh nếu đã đọc được.
    VietThamSo { ten: String, byte: usize, tom_tat: String },
    /// Đang viết chữ trả lời.
    VietChu,
    /// Đang tóm gọn hội thoại cho vừa ngữ cảnh.
    TomGon,
    /// Máy chủ báo lỗi, CLI sẽ thử lại sau `cho_ms`.
    ThuLai { lan: u64, toi_da: u64, cho_ms: u64, ma_loi: Option<u64>, loi: String },
}

fn chu(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        khac => khac.to_string(),
    }
}

fn so(v: Option<&Value>) -> Option<u64> {
    v.and_then(Value::as_u64)
}

/// Rút gọn một chuỗi về một dòng, tối đa `n` ký tự.
pub fn mot_dong(s: &str, n: usize) -> String {
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if s.chars().count() <= n {
        s
    } else {
        s.chars().take(n).collect::<String>() + "…"
    }
}

/// Tên hiện của công cụ agy (cho giống Claude Code: Bash, Edit, Read...).
pub fn ten_hien_agy(ten: &str) -> String {
    match ten {
        "run_command" | "send_command_input" | "command_status" => "Shell",
        "write_file" | "write_to_file" => "Write",
        "edit_file" | "replace_file_content" | "multi_replace_file_content" | "sed_file" => "Edit",
        "read_file" | "view_file" => "Read",
        "list_dir" => "List",
        "grep_search" => "Grep",
        "find_by_name" => "Glob",
        "read_url_content" => "WebFetch",
        "search_web" => "WebSearch",
        "notebook_edit" => "NotebookEdit",
        khac => khac,
    }
    .to_string()
}

/// Tệp / lệnh đọc được từ phần đầu JSON tham số đang nhận dần (chưa trọn nên không phân tích
/// JSON được): giá trị chuỗi đầu tiên của một khoá đáng hiện, khi đã có dấu nháy đóng.
fn tom_tat_dang_viet(json: &str) -> String {
    for khoa in ["\"file_path\"", "\"command\"", "\"notebook_path\"", "\"path\"", "\"pattern\"", "\"url\"", "\"query\"", "\"description\""] {
        let Some(vt) = json.find(khoa) else { continue };
        let sau = &json[vt + khoa.len()..];
        let Some(mo) = sau.find('"') else { continue };
        let gia_tri = &sau[mo + 1..];
        let mut ket = String::new();
        let mut thoat = false;
        for c in gia_tri.chars() {
            if thoat {
                ket.push(match c {
                    'n' | 't' | 'r' => ' ',
                    khac => khac,
                });
                thoat = false;
            } else if c == '\\' {
                thoat = true;
            } else if c == '"' {
                return mot_dong(&ket, 80);
            } else {
                ket.push(c);
            }
        }
    }
    String::new()
}

/// Phần đáng hiện của tham số công cụ: lệnh, tệp, mẫu tìm, địa chỉ...
fn tom_tat_tham_so(tham_so: &Value) -> String {
    const KHOA: [&str; 22] = [
        "command",
        "CommandLine",
        "file_path",
        "notebook_path",
        "TargetFile",
        "AbsolutePath",
        "Path",
        "path",
        "DirectoryPath",
        "File",
        "pattern",
        "Pattern",
        "Query",
        "query",
        "SearchPath",
        "url",
        "Url",
        "description",
        "prompt",
        "SearchDirectory",
        "Input",
        "skill",
    ];
    for k in KHOA {
        if let Some(s) = tham_so.get(k).and_then(Value::as_str) {
            if !s.trim().is_empty() {
                let mut t = mot_dong(s, 300);
                // Grep: thêm nơi tìm.
                if k == "pattern" {
                    if let Some(p) = tham_so.get("path").and_then(Value::as_str) {
                        t = format!("{t}  ({})", mot_dong(p, 120));
                    }
                }
                return t;
            }
        }
    }
    if let Some(ds) = tham_so.get("todos").and_then(Value::as_array) {
        let n = ds.len();
        return if n == 1 { ::loi::trf!("{n} task", "{n} việc") } else { ::loi::trf!("{n} tasks", "{n} việc") };
    }
    match tham_so {
        Value::Object(o) if o.is_empty() => String::new(),
        Value::Null => String::new(),
        khac => mot_dong(&khac.to_string(), 200),
    }
}

/// Chữ của nội dung kết quả công cụ Claude (chuỗi, hoặc mảng các khối text / image).
fn chu_ket_qua(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Array(ds) => {
            let mut ra = Vec::new();
            for k in ds {
                match k.get("type").and_then(Value::as_str) {
                    Some("text") => ra.push(chu(k.get("text").unwrap_or(&Value::Null))),
                    Some("image") => ra.push(::loi::ngon_ngu::tr("[image]", "[hình]").into()),
                    // ToolSearch trả danh sách công cụ vừa nạp: hiện tên, không hiện JSON thô.
                    Some("tool_reference") => {
                        let ten = k.get("tool_name").and_then(Value::as_str).unwrap_or("?");
                        ra.push(::loi::trf!("↳ loaded tool {ten}", "↳ nạp công cụ {ten}"));
                    }
                    _ => ra.push(chu(k)),
                }
            }
            ra.join("\n")
        }
        khac => chu(khac),
    }
}

/// Lời báo lỗi có phải do bị từ chối quyền không.
pub fn la_tu_choi(loi: &str) -> bool {
    let t = loi.to_lowercase();
    ["requested permissions", "haven't granted", "permission denied", "permission check failed", "denied by", "not allowed", "permission to use"]
        .iter()
        .any(|k| t.contains(k))
}

/// Tham số của một công cụ đang được mô hình viết dần.
#[derive(Debug, Default)]
struct ThamSoDangViet {
    ten: String,
    /// Phần đầu JSON (tối đa 4 KB: tệp / lệnh luôn nằm ở đầu), để đọc tóm tắt.
    dau: String,
    tom_tat: String,
    byte: usize,
    da_bao: usize,
}

/// Bộ đọc giữ trạng thái giữa các dòng (một bộ cho một tiến trình).
#[derive(Debug)]
pub struct BoDoc {
    noi: NoiChay,
    /// Claude: tin nhắn đã có chữ chạy dần (để không in lại chữ trong bản đầy đủ).
    tin_co_mau: HashSet<String>,
    tin_hien: Option<String>,
    /// Công cụ đã thấy: mã → (tên hiện, tên gốc, tóm tắt).
    cong_cu: HashMap<String, (String, String, String)>,
    /// Công cụ đã báo từ chối (không báo hai lần).
    da_tu_choi: HashSet<String>,
    /// Lượt này đã có chữ nào chưa (agy: không có thì in `response` của kết quả).
    co_chu_luot: bool,
    /// Claude: tham số công cụ đang nhận dần, theo số khối.
    tham_so_dang_viet: HashMap<u64, ThamSoDangViet>,
    /// Tiến độ báo gần nhất (không báo lại cùng một điều).
    tien_do_cuoi: Option<TienDo>,
}

impl BoDoc {
    pub fn moi(noi: NoiChay) -> BoDoc {
        BoDoc {
            noi,
            tin_co_mau: HashSet::new(),
            tin_hien: None,
            cong_cu: HashMap::new(),
            da_tu_choi: HashSet::new(),
            co_chu_luot: false,
            tham_so_dang_viet: HashMap::new(),
            tien_do_cuoi: None,
        }
    }

    /// Hiểu một dòng; dòng không phải JSON hoặc không cần hiện thì trả rỗng.
    pub fn doc(&mut self, dong: &str) -> Vec<SuKien> {
        let Ok(v) = serde_json::from_str::<Value>(dong.trim()) else { return Vec::new() };
        match self.noi {
            NoiChay::Antigravity => self.doc_agy(&v),
            NoiChay::ClaudeCode => self.doc_claude(&v),
        }
    }

    /// Hết lượt: quên trạng thái của lượt (mã công cụ chỉ cần duy nhất trong một lượt).
    fn het_luot(&mut self) {
        self.tham_so_dang_viet.clear();
        self.tien_do_cuoi = None;
        self.co_chu_luot = false;
        self.tin_co_mau.clear();
        self.cong_cu.clear();
        self.da_tu_choi.clear();
    }

    fn ghi_cong_cu(&mut self, id: &str, ten: String, ten_goc: String, tom_tat: String) -> SuKien {
        self.cong_cu.insert(id.to_string(), (ten.clone(), ten_goc.clone(), tom_tat.clone()));
        SuKien::CongCu { id: id.to_string(), ten, ten_goc, tom_tat }
    }

    fn tu_choi(&mut self, id: &str, ly_do: String) -> Option<SuKien> {
        if !self.da_tu_choi.insert(id.to_string()) {
            return None;
        }
        let (ten, ten_goc, tom_tat) = self.cong_cu.get(id).cloned().unwrap_or_default();
        Some(SuKien::TuChoi { id: id.to_string(), ten, ten_goc, tom_tat, ly_do })
    }

    /// Báo tiến độ khi nó khác lần trước.
    fn tien_do(&mut self, td: TienDo) -> Option<SuKien> {
        if self.tien_do_cuoi.as_ref() == Some(&td) {
            return None;
        }
        self.tien_do_cuoi = Some(td.clone());
        Some(SuKien::TienDo(td))
    }

    fn chu_moi(&mut self, s: &str) -> Option<SuKien> {
        if s.is_empty() {
            return None;
        }
        self.co_chu_luot = true;
        Some(SuKien::Chu(s.to_string()))
    }

    fn doc_agy(&mut self, v: &Value) -> Vec<SuKien> {
        let mut ra = Vec::new();
        match v.get("event").and_then(Value::as_str) {
            Some("init") => {
                let i = v.get("init").cloned().unwrap_or(Value::Null);
                ra.push(SuKien::Init {
                    phien: v.get("conversation_id").and_then(Value::as_str).map(str::to_string),
                    mo_hinh: chu(i.get("model").unwrap_or(&Value::Null)),
                    thu_muc: chu(i.get("cwd").unwrap_or(&Value::Null)),
                    che_do_quyen: chu(i.get("permission_mode").unwrap_or(&Value::Null)),
                });
            }
            Some("step_update") => {
                let s = v.get("step_update").cloned().unwrap_or(Value::Null);
                let trang_thai = s.get("state").and_then(Value::as_str).unwrap_or("");
                let id = format!("b{}", s.get("step_index").and_then(Value::as_u64).unwrap_or(0));
                match s.get("step_type").and_then(Value::as_str) {
                    Some("agent_response") => {
                        if let Some(d) = s.get("text_delta").and_then(Value::as_str) {
                            // agy gửi "\n" ở bước DONE của mỗi câu trả lời: chỉ giữ khi đã có chữ.
                            if !(d == "\n" && !self.co_chu_luot) {
                                ra.extend(self.chu_moi(d));
                            }
                        }
                    }
                    Some("tool") => {
                        let tt = s.get("tool_info").cloned().unwrap_or(Value::Null);
                        let ten_goc = s
                            .get("tool_name")
                            .and_then(Value::as_str)
                            .or_else(|| tt.get("name").and_then(Value::as_str))
                            .unwrap_or(::loi::ngon_ngu::tr("tool", "công cụ"))
                            .to_string();
                        let tom_tat = tom_tat_tham_so(tt.get("parameters").unwrap_or(&Value::Null));
                        if !self.cong_cu.contains_key(&id) || trang_thai == "ACTIVE" {
                            ra.push(self.ghi_cong_cu(&id, ten_hien_agy(&ten_goc), ten_goc.clone(), tom_tat));
                        }
                        match trang_thai {
                            "DONE" => {
                                let noi_dung = chu(tt.get("output").unwrap_or(&Value::Null));
                                ra.push(SuKien::KetQuaCongCu { id, noi_dung, loi: false });
                            }
                            "ERROR" | "CANCELED" | "CANCELLED" => {
                                let e = tt.get("error").cloned().unwrap_or(Value::Null);
                                let noi_dung = match e.get("message") {
                                    Some(m) => chu(m),
                                    None => chu(&e),
                                };
                                let tu_choi = la_tu_choi(&noi_dung);
                                ra.push(SuKien::KetQuaCongCu { id: id.clone(), noi_dung: noi_dung.clone(), loi: true });
                                if tu_choi {
                                    ra.extend(self.tu_choi(&id, noi_dung));
                                }
                            }
                            _ => {}
                        }
                    }
                    _ => {}
                }
            }
            Some("result") => {
                let r = v.get("result").cloned().unwrap_or(Value::Null);
                let trang_thai = r.get("status").and_then(Value::as_str).unwrap_or("").to_string();
                let thanh_cong = trang_thai == "SUCCESS";
                if !self.co_chu_luot {
                    let tl = chu(r.get("response").unwrap_or(&Value::Null));
                    ra.extend(self.chu_moi(&tl));
                }
                let mut loi = String::new();
                if !thanh_cong {
                    let tt = if trang_thai.is_empty() { "?" } else { &trang_thai };
                    loi = ::loi::trf!("status {tt}", "trạng thái {tt}");
                    let e = chu(r.get("error").unwrap_or(&Value::Null));
                    if !e.is_empty() {
                        loi.push_str(": ");
                        loi.push_str(&e);
                    }
                }
                let u = r.get("usage").cloned().unwrap_or(Value::Null);
                ra.push(SuKien::XongLuot(KetThuc {
                    thanh_cong,
                    loi,
                    giay: r.get("duration_seconds").and_then(Value::as_f64),
                    token_vao: so(u.get("input_tokens")),
                    token_ra: so(u.get("output_tokens")),
                    chi_phi: None,
                    phien: r.get("conversation_id").and_then(Value::as_str).map(str::to_string),
                    bi_ngat: r.get("finished_reason").and_then(Value::as_str) == Some("interrupted"),
                }));
                self.het_luot();
            }
            _ => {}
        }
        ra
    }

    fn doc_claude(&mut self, v: &Value) -> Vec<SuKien> {
        let mut ra = Vec::new();
        // Câu hỏi xin phép (`--permission-prompt-tool stdio`): kể cả của tác tử con, vì CLI
        // chờ câu trả lời.
        match v.get("type").and_then(Value::as_str) {
            Some("control_request") => {
                let ma = chu(v.get("request_id").unwrap_or(&Value::Null));
                let yc = v.get("request").cloned().unwrap_or(Value::Null);
                let loai = chu(yc.get("subtype").unwrap_or(&Value::Null));
                if loai != "can_use_tool" {
                    ra.push(SuKien::YeuCauLa { ma, loai });
                    return ra;
                }
                let id = chu(yc.get("tool_use_id").unwrap_or(&Value::Null));
                let ten = chu(yc.get("tool_name").unwrap_or(&Value::Null));
                let dau_vao = match yc.get("input") {
                    Some(o @ Value::Object(_)) => o.clone(),
                    _ => Value::Object(Default::default()),
                };
                let tom_tat = tom_tat_tham_so(&dau_vao);
                let mut ly_do = chu(yc.get("description").unwrap_or(&Value::Null));
                if ly_do.is_empty() {
                    ly_do = chu(yc.get("decision_reason").unwrap_or(&Value::Null));
                }
                let chan = chu(yc.get("blocked_path").unwrap_or(&Value::Null));
                if !chan.is_empty() && !ly_do.contains(&chan) {
                    ly_do = if ly_do.is_empty() { ::loi::trf!("Outside the working folder: {chan}", "Ngoài thư mục làm việc: {chan}") } else { format!("{ly_do} ({chan})") };
                }
                let goi_y = yc.get("permission_suggestions").filter(|g| g.as_array().is_some_and(|a| !a.is_empty())).cloned();
                // Người dùng tự quyết ở khối xin phép, nên không hiện thêm khối "bị chặn" nữa.
                if !id.is_empty() {
                    self.da_tu_choi.insert(id.clone());
                }
                ra.push(SuKien::XinPhep { ma, id, ten: ten.clone(), ten_goc: ten, tom_tat, ly_do, dau_vao, goi_y });
                return ra;
            }
            Some("control_cancel_request") => {
                ra.push(SuKien::HuyXinPhep { ma: chu(v.get("request_id").unwrap_or(&Value::Null)) });
                return ra;
            }
            Some("control_response") => return ra,
            _ => {}
        }
        // Tin của tác tử con (Task): chỉ hiện khối công cụ Task của tác tử chính.
        let cua_con = v.get("parent_tool_use_id").is_some_and(|p| !p.is_null());
        match v.get("type").and_then(Value::as_str) {
            Some("system") if v.get("subtype").and_then(Value::as_str) == Some("status") && !cua_con => match v.get("status").and_then(Value::as_str) {
                Some("requesting") => ra.extend(self.tien_do(TienDo::ChoMayChu)),
                Some("compacting") => ra.extend(self.tien_do(TienDo::TomGon)),
                _ => {}
            },
            Some("system") if v.get("subtype").and_then(Value::as_str) == Some("thinking_tokens") && !cua_con => {
                let token = so(v.get("estimated_tokens")).unwrap_or(0);
                ra.extend(self.tien_do(TienDo::SuyNghi { token }));
            }
            Some("system") if v.get("subtype").and_then(Value::as_str) == Some("api_retry") => {
                ra.extend(self.tien_do(TienDo::ThuLai {
                    lan: so(v.get("attempt")).unwrap_or(1),
                    toi_da: so(v.get("max_retries")).unwrap_or(0),
                    cho_ms: v.get("retry_delay_ms").and_then(Value::as_f64).map(|m| m.max(0.0) as u64).unwrap_or(0),
                    ma_loi: so(v.get("error_status")),
                    loi: chu(v.get("error").unwrap_or(&Value::Null)),
                }));
            }
            Some("system") if v.get("subtype").and_then(Value::as_str) == Some("init") => {
                ra.push(SuKien::Init {
                    phien: v.get("session_id").and_then(Value::as_str).map(str::to_string),
                    mo_hinh: chu(v.get("model").unwrap_or(&Value::Null)),
                    thu_muc: chu(v.get("cwd").unwrap_or(&Value::Null)),
                    che_do_quyen: chu(v.get("permissionMode").unwrap_or(&Value::Null)),
                });
            }
            Some("stream_event") if !cua_con => {
                let e = v.get("event").cloned().unwrap_or(Value::Null);
                match e.get("type").and_then(Value::as_str) {
                    Some("message_start") => {
                        self.tin_hien = e.get("message").and_then(|m| m.get("id")).and_then(Value::as_str).map(str::to_string);
                    }
                    Some("content_block_start") => {
                        let k = e.get("content_block").cloned().unwrap_or(Value::Null);
                        let khoi = so(e.get("index")).unwrap_or(0);
                        match k.get("type").and_then(Value::as_str) {
                            Some("thinking" | "redacted_thinking") => ra.extend(self.tien_do(TienDo::SuyNghi { token: 0 })),
                            Some("tool_use") => {
                                let ten = chu(k.get("name").unwrap_or(&Value::Null));
                                self.tham_so_dang_viet.insert(khoi, ThamSoDangViet { ten: ten.clone(), ..ThamSoDangViet::default() });
                                ra.extend(self.tien_do(TienDo::VietThamSo { ten, byte: 0, tom_tat: String::new() }));
                            }
                            _ => {}
                        }
                        if k.get("type").and_then(Value::as_str) == Some("tool_use") {
                            let id = chu(k.get("id").unwrap_or(&Value::Null));
                            let ten = chu(k.get("name").unwrap_or(&Value::Null));
                            if !id.is_empty() && !self.cong_cu.contains_key(&id) {
                                ra.push(self.ghi_cong_cu(&id, ten.clone(), ten, String::new()));
                            }
                        }
                    }
                    Some("content_block_delta") => {
                        let d = e.get("delta").cloned().unwrap_or(Value::Null);
                        if d.get("type").and_then(Value::as_str) == Some("input_json_delta") {
                            let khoi = so(e.get("index")).unwrap_or(0);
                            let them = d.get("partial_json").and_then(Value::as_str).unwrap_or("");
                            let bao = self.tham_so_dang_viet.get_mut(&khoi).and_then(|t| {
                                t.byte += them.len();
                                let mut moi_tom_tat = false;
                                if t.tom_tat.is_empty() && t.dau.len() < 4096 {
                                    t.dau.push_str(them);
                                    t.tom_tat = tom_tat_dang_viet(&t.dau);
                                    moi_tom_tat = !t.tom_tat.is_empty();
                                }
                                // Báo khi vừa đọc được tệp / lệnh, rồi cứ mỗi 2 KB (đỡ vẽ lại liên tục).
                                (moi_tom_tat || t.byte >= t.da_bao + 2048).then(|| {
                                    t.da_bao = t.byte;
                                    (t.ten.clone(), t.byte, t.tom_tat.clone())
                                })
                            });
                            if let Some((ten, byte, tom_tat)) = bao {
                                ra.extend(self.tien_do(TienDo::VietThamSo { ten, byte, tom_tat }));
                            }
                        }
                        if d.get("type").and_then(Value::as_str) == Some("text_delta") && self.tien_do_cuoi != Some(TienDo::VietChu) {
                            ra.extend(self.tien_do(TienDo::VietChu));
                        }
                        if d.get("type").and_then(Value::as_str) == Some("text_delta") {
                            if let Some(t) = d.get("text").and_then(Value::as_str) {
                                if let Some(id) = &self.tin_hien {
                                    self.tin_co_mau.insert(id.clone());
                                }
                                ra.extend(self.chu_moi(t));
                            }
                        }
                    }
                    _ => {}
                }
            }
            Some("assistant") if !cua_con => {
                let m = v.get("message").cloned().unwrap_or(Value::Null);
                let ma_tin = m.get("id").and_then(Value::as_str).unwrap_or("").to_string();
                let co_mau = !ma_tin.is_empty() && self.tin_co_mau.contains(&ma_tin);
                for k in m.get("content").and_then(Value::as_array).into_iter().flatten() {
                    match k.get("type").and_then(Value::as_str) {
                        Some("text") if !co_mau => {
                            let t = chu(k.get("text").unwrap_or(&Value::Null));
                            ra.extend(self.chu_moi(&t));
                        }
                        Some("tool_use") => {
                            let id = chu(k.get("id").unwrap_or(&Value::Null));
                            let ten = chu(k.get("name").unwrap_or(&Value::Null));
                            let tom_tat = tom_tat_tham_so(k.get("input").unwrap_or(&Value::Null));
                            ra.push(self.ghi_cong_cu(&id, ten.clone(), ten, tom_tat));
                        }
                        _ => {}
                    }
                }
            }
            Some("user") if !cua_con => {
                let m = v.get("message").cloned().unwrap_or(Value::Null);
                for k in m.get("content").and_then(Value::as_array).into_iter().flatten() {
                    if k.get("type").and_then(Value::as_str) != Some("tool_result") {
                        continue;
                    }
                    let id = chu(k.get("tool_use_id").unwrap_or(&Value::Null));
                    let loi = k.get("is_error").and_then(Value::as_bool).unwrap_or(false);
                    let noi_dung = chu_ket_qua(k.get("content").unwrap_or(&Value::Null));
                    let tu_choi = loi && la_tu_choi(&noi_dung);
                    ra.push(SuKien::KetQuaCongCu { id: id.clone(), noi_dung: noi_dung.clone(), loi });
                    if tu_choi {
                        ra.extend(self.tu_choi(&id, noi_dung));
                    }
                }
            }
            Some("result") => {
                let loai = v.get("subtype").and_then(Value::as_str).unwrap_or("");
                let la_loi = v.get("is_error").and_then(Value::as_bool).unwrap_or(loai != "success") || (loai != "success" && !loai.is_empty());
                let van_ban = chu(v.get("result").unwrap_or(&Value::Null));
                if !self.co_chu_luot && !la_loi {
                    ra.extend(self.chu_moi(&van_ban));
                }
                for d in v.get("permission_denials").and_then(Value::as_array).into_iter().flatten() {
                    let id = chu(d.get("tool_use_id").unwrap_or(&Value::Null));
                    let ten = chu(d.get("tool_name").unwrap_or(&Value::Null));
                    if !self.cong_cu.contains_key(&id) {
                        let tt = tom_tat_tham_so(d.get("tool_input").unwrap_or(&Value::Null));
                        self.cong_cu.insert(id.clone(), (ten.clone(), ten.clone(), tt));
                    }
                    ra.extend(self.tu_choi(&id, String::new()));
                }
                let mut loi = String::new();
                if la_loi {
                    // `subtype` names the kind of failure ("error_max_turns"); "success" with
                    // `is_error` (a refused model) says nothing, the text alone is shown.
                    // `subtype` cho biết loại lỗi ("error_max_turns"); "success" kèm `is_error`
                    // (mô hình bị từ chối) không nói gì thêm, chỉ hiện lời báo.
                    let loai = if loai == "success" { "" } else { loai };
                    loi = format!("{loai} {van_ban}").trim().to_string();
                    if let Some(e) = v.get("errors") {
                        loi.push(' ');
                        loi.push_str(&chu(e));
                    }
                }
                let u = v.get("usage").cloned().unwrap_or(Value::Null);
                let vao = [so(u.get("input_tokens")), so(u.get("cache_read_input_tokens")), so(u.get("cache_creation_input_tokens"))];
                let token_vao = vao.iter().any(Option::is_some).then(|| vao.iter().flatten().sum());
                ra.push(SuKien::XongLuot(KetThuc {
                    thanh_cong: !la_loi,
                    loi,
                    giay: v.get("duration_ms").and_then(Value::as_f64).map(|ms| ms / 1000.0),
                    token_vao,
                    token_ra: so(u.get("output_tokens")),
                    chi_phi: v.get("total_cost_usd").and_then(Value::as_f64),
                    phien: v.get("session_id").and_then(Value::as_str).map(str::to_string),
                    bi_ngat: false,
                }));
                self.het_luot();
            }
            _ => {}
        }
        ra
    }
}

/// What a file-writing tool is about to change (new content, or old text → new text), so the
/// user sees it before allowing.
/// Phần mà công cụ ghi tệp sắp đổi (nội dung mới, hoặc chữ cũ → chữ mới), để người dùng thấy trước
/// khi cho phép.
pub fn phan_se_doi(dau_vao: &Value) -> String {
    let dong = |dau: &str, s: &str| s.lines().map(|d| format!("{dau} {d}")).collect::<Vec<_>>().join("\n");
    let mot = |v: &Value| -> Option<String> {
        let (cu, moi) = (v.get("old_string")?.as_str()?, v.get("new_string")?.as_str()?);
        Some([dong("−", cu), dong("+", moi)].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n"))
    };
    if let Some(s) = mot(dau_vao) {
        return s;
    }
    if let Some(ds) = dau_vao.get("edits").and_then(Value::as_array) {
        return ds.iter().filter_map(mot).collect::<Vec<_>>().join("\n…\n");
    }
    let la_ghi = dau_vao.get("file_path").is_some();
    dau_vao.get("content").and_then(Value::as_str).filter(|_| la_ghi).map(|s| dong("+", s)).unwrap_or_default()
}

/// Dòng trả lời một câu hỏi xin phép của Claude Code (chưa có ký tự xuống dòng ở cuối).
/// `ca_phien`: kèm các luật CLI gợi ý nhưng chỉ giữ trong phiên này (không ghi vào tệp cài
/// đặt của người dùng).
pub fn dong_tra_loi_quyen(ma: &str, cho_phep: bool, ca_phien: bool, dau_vao: &Value, goi_y: Option<&Value>) -> String {
    let tra_loi = if cho_phep {
        let mut r = serde_json::json!({"behavior": "allow", "updatedInput": dau_vao});
        if ca_phien {
            if let Some(Value::Array(ds)) = goi_y {
                let ds: Vec<Value> = ds
                    .iter()
                    .cloned()
                    .map(|mut g| {
                        if let Some(o) = g.as_object_mut() {
                            o.insert("destination".into(), Value::from("session"));
                        }
                        g
                    })
                    .collect();
                r["updatedPermissions"] = Value::Array(ds);
            }
        }
        r
    } else {
        serde_json::json!({"behavior": "deny", "message": "Người dùng đã bấm Từ chối trong khung Agent."})
    };
    serde_json::json!({"type": "control_response", "response": {"subtype": "success", "request_id": ma, "response": tra_loi}}).to_string()
}

/// Dòng báo CLI rằng ứng dụng không hỗ trợ một yêu cầu điều khiển.
pub fn dong_bao_loi_yeu_cau(ma: &str, loai: &str) -> String {
    serde_json::json!({"type": "control_response", "response": {"subtype": "error", "request_id": ma, "error": format!("Khung Agent chưa hỗ trợ yêu cầu {loai}")}}).to_string()
}

/// Dòng gửi một lời nhắn (chưa có ký tự xuống dòng ở cuối).
pub fn dong_gui(noi: NoiChay, noi_dung: &str) -> String {
    let v = match noi {
        NoiChay::ClaudeCode => serde_json::json!({"type": "user", "message": {"role": "user", "content": noi_dung}}),
        NoiChay::Antigravity => serde_json::json!({"event": "user", "message": {"content": noi_dung}}),
    };
    // serde_json không để ký tự xuống dòng thô trong chuỗi: một lời nhắn là đúng một dòng.
    v.to_string()
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    fn doc_het(noi: NoiChay, dong: &[&str]) -> Vec<SuKien> {
        let mut b = BoDoc::moi(noi);
        dong.iter().flat_map(|d| b.doc(d)).collect()
    }

    /// Dòng thật của agy 1.5.23 (đã thay đường dẫn máy bằng T:\\tam).
    #[test]
    fn agy_that() {
        let ds = [
            r#"{"event":"init","conversation_id":"4bf9","init":{"model":"claude-sonnet-5-5-low","cwd":"T:\\tam","tools":["read_file"],"permission_mode":"request-review"}}"#,
            r#"{"event":"step_update","step_update":{"conversation_id":"4bf9","step_index":0,"state":"DONE","step_type":"user_input"}}"#,
            r#"{"event":"step_update","step_update":{"conversation_id":"4bf9","step_index":1,"state":"DONE","step_type":"agent_response","duration_seconds":3.7,"usage":{"input_tokens":69849,"output_tokens":148}}}"#,
            r#"{"event":"step_update","step_update":{"conversation_id":"4bf9","step_index":2,"state":"ACTIVE","step_type":"tool","tool_name":"run_command","tool_info":{"name":"run_command","parameters":{"CommandLine":"Get-ChildItem -Recurse -File"}}}}"#,
            r#"{"event":"step_update","step_update":{"conversation_id":"4bf9","step_index":2,"state":"ERROR","step_type":"tool","tool_name":"run_command","duration_seconds":0.88,"tool_info":{"name":"run_command","parameters":{"CommandLine":"Get-ChildItem -Recurse -File"},"error":{"type":"TOOL_ERROR","message":"permission check failed for command \"Get-ChildItem -Recurse -File\": Permission denied for command(Get-ChildItem -Recurse -File). Matches user-configured deny rule."}}}}"#,
            r#"{"event":"step_update","step_update":{"conversation_id":"4bf9","step_index":3,"state":"ACTIVE","step_type":"agent_response","text_delta":"Tôi không liệt kê được tệp."}}"#,
            r#"{"event":"step_update","step_update":{"conversation_id":"4bf9","step_index":3,"state":"DONE","step_type":"agent_response","text_delta":"\n","duration_seconds":8.5}}"#,
            r#"{"event":"result","result":{"conversation_id":"4bf9","status":"SUCCESS","response":"Tôi không liệt kê được tệp.\n","duration_seconds":24.08,"num_turns":1,"usage":{"input_tokens":70440,"output_tokens":521,"thinking_tokens":0,"cache_read_tokens":69524,"total_tokens":70961}}}"#,
        ];
        let sk = doc_het(NoiChay::Antigravity, &ds);
        assert!(matches!(&sk[0], SuKien::Init { phien: Some(p), che_do_quyen, .. } if p == "4bf9" && che_do_quyen == "request-review"));
        assert!(matches!(&sk[1], SuKien::CongCu { ten, tom_tat, .. } if ten == "Shell" && tom_tat == "Get-ChildItem -Recurse -File"));
        assert!(matches!(&sk[2], SuKien::KetQuaCongCu { loi: true, .. }));
        assert!(matches!(&sk[3], SuKien::TuChoi { ten_goc, .. } if ten_goc == "run_command"));
        assert_eq!(sk[4], SuKien::Chu("Tôi không liệt kê được tệp.".into()));
        assert_eq!(sk[5], SuKien::Chu("\n".into()));
        let SuKien::XongLuot(k) = &sk[6] else { panic!("{sk:?}") };
        assert!(k.thanh_cong && k.token_ra == Some(521) && k.phien.as_deref() == Some("4bf9"));
        assert_eq!(sk.len(), 7, "{sk:?}");
    }

    #[test]
    fn agy_khong_co_mau_thi_lay_response() {
        let sk = doc_het(
            NoiChay::Antigravity,
            &[
                r#"{"event":"step_update","step_update":{"step_index":1,"state":"DONE","step_type":"agent_response","text_delta":"\n"}}"#,
                r#"{"event":"result","result":{"status":"SUCCESS","response":"chào\n"}}"#,
            ],
        );
        assert_eq!(sk[0], SuKien::Chu("chào\n".into()));
        let sk = doc_het(NoiChay::Antigravity, &[r#"{"event":"result","result":{"status":"ERROR","error":"quota exceeded","finished_reason":"interrupted"}}"#]);
        let SuKien::XongLuot(k) = &sk[0] else { panic!() };
        assert!(!k.thanh_cong && k.loi.contains("quota") && k.bi_ngat);
    }

    #[test]
    fn claude_tien_do() {
        let ds = [
            r#"{"type":"system","subtype":"status","status":"requesting","session_id":"s"}"#,
            r#"{"type":"stream_event","event":{"type":"content_block_start","index":0,"content_block":{"type":"thinking","thinking":""}},"parent_tool_use_id":null}"#,
            r#"{"type":"system","subtype":"thinking_tokens","estimated_tokens":192,"estimated_tokens_delta":142}"#,
            r#"{"type":"system","subtype":"thinking_tokens","estimated_tokens":192,"estimated_tokens_delta":0}"#,
            r#"{"type":"system","subtype":"thinking_tokens","estimated_tokens":15768,"estimated_tokens_delta":800}"#,
            r#"{"type":"stream_event","event":{"type":"content_block_start","index":1,"content_block":{"type":"tool_use","id":"toolu_9","name":"Write","input":{}}},"parent_tool_use_id":null}"#,
            r#"{"type":"stream_event","event":{"type":"content_block_delta","index":1,"delta":{"type":"input_json_delta","partial_json":"{\"file_path\": \"D:\\\\Do"}},"parent_tool_use_id":null}"#,
            r#"{"type":"stream_event","event":{"type":"content_block_delta","index":1,"delta":{"type":"input_json_delta","partial_json":"wnload\\\\khung.py\", \"content\": \"x"}},"parent_tool_use_id":null}"#,
            r#"{"type":"system","subtype":"api_retry","attempt":2,"max_retries":10,"retry_delay_ms":4000.5,"error_status":529,"error":"overloaded"}"#,
            r#"{"type":"system","subtype":"status","status":"compacting"}"#,
        ];
        let td: Vec<TienDo> = doc_het(NoiChay::ClaudeCode, &ds).into_iter().filter_map(|s| if let SuKien::TienDo(t) = s { Some(t) } else { None }).collect();
        assert_eq!(
            td,
            vec![
                TienDo::ChoMayChu,
                TienDo::SuyNghi { token: 0 },
                TienDo::SuyNghi { token: 192 },
                TienDo::SuyNghi { token: 15768 },
                TienDo::VietThamSo { ten: "Write".into(), byte: 0, tom_tat: String::new() },
                TienDo::VietThamSo { ten: "Write".into(), byte: 53, tom_tat: "D:\\Download\\khung.py".into() },
                TienDo::ThuLai { lan: 2, toi_da: 10, cho_ms: 4000, ma_loi: Some(529), loi: "overloaded".into() },
                TienDo::TomGon,
            ]
        );
    }

    #[test]
    fn claude_mau_va_cong_cu() {
        let ds = [
            r#"{"type":"system","subtype":"init","cwd":"T:\\tam","session_id":"s-1","tools":["Read"],"model":"claude-sonnet","permissionMode":"dontAsk"}"#,
            r#"{"type":"stream_event","event":{"type":"message_start","message":{"id":"msg_1"}},"session_id":"s-1","parent_tool_use_id":null}"#,
            r#"{"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Để "}},"parent_tool_use_id":null}"#,
            r#"{"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"xem."}},"parent_tool_use_id":null}"#,
            r#"{"type":"assistant","message":{"id":"msg_1","content":[{"type":"text","text":"Để xem."}]},"parent_tool_use_id":null}"#,
            r#"{"type":"stream_event","event":{"type":"content_block_start","index":1,"content_block":{"type":"tool_use","id":"toolu_1","name":"Bash","input":{}}},"parent_tool_use_id":null}"#,
            r#"{"type":"assistant","message":{"id":"msg_1","content":[{"type":"tool_use","id":"toolu_1","name":"Bash","input":{"command":"rm -rf x","description":"xoá"}}]},"parent_tool_use_id":null}"#,
            r#"{"type":"user","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"toolu_1","content":"Claude requested permissions to use Bash, but you haven't granted it yet.","is_error":true}]},"parent_tool_use_id":null}"#,
            r#"{"type":"assistant","message":{"id":"msg_9","content":[{"type":"text","text":"(tác tử con)"}]},"parent_tool_use_id":"toolu_7"}"#,
            r#"{"type":"result","subtype":"success","is_error":false,"duration_ms":2500,"result":"Để xem.","session_id":"s-1","total_cost_usd":0.0123,"usage":{"input_tokens":10,"cache_read_input_tokens":100,"output_tokens":20},"permission_denials":[{"tool_name":"Bash","tool_use_id":"toolu_1","tool_input":{"command":"rm -rf x"}},{"tool_name":"Write","tool_use_id":"toolu_2","tool_input":{"file_path":"a.txt"}}]}"#,
        ];
        let tat_ca = doc_het(NoiChay::ClaudeCode, &ds);
        // Tiến độ được báo (viết chữ, viết tham số công cụ), các phần dưới kiểm riêng phần còn lại.
        assert!(tat_ca.contains(&SuKien::TienDo(TienDo::VietChu)), "{tat_ca:?}");
        let sk: Vec<SuKien> = tat_ca.into_iter().filter(|s| !matches!(s, SuKien::TienDo(_))).collect();
        assert!(matches!(&sk[0], SuKien::Init { phien: Some(p), .. } if p == "s-1"));
        assert_eq!(sk[1], SuKien::Chu("Để ".into()));
        assert_eq!(sk[2], SuKien::Chu("xem.".into()));
        // Bản đầy đủ của msg_1 không in lại chữ; công cụ: báo sớm (chưa có lệnh) rồi đủ.
        assert!(matches!(&sk[3], SuKien::CongCu { tom_tat, .. } if tom_tat.is_empty()));
        assert!(matches!(&sk[4], SuKien::CongCu { ten, tom_tat, .. } if ten == "Bash" && tom_tat == "rm -rf x"));
        assert!(matches!(&sk[5], SuKien::KetQuaCongCu { loi: true, .. }));
        assert!(matches!(&sk[6], SuKien::TuChoi { id, .. } if id == "toolu_1"));
        // Từ chối trong permission_denials: toolu_1 đã báo, toolu_2 mới.
        assert!(matches!(&sk[7], SuKien::TuChoi { id, ten, tom_tat, .. } if id == "toolu_2" && ten == "Write" && tom_tat == "a.txt"));
        let SuKien::XongLuot(k) = &sk[8] else { panic!("{sk:?}") };
        assert_eq!((k.token_vao, k.token_ra, k.chi_phi, k.giay), (Some(110), Some(20), Some(0.0123), Some(2.5)));
        assert_eq!(sk.len(), 9);
    }

    #[test]
    fn claude_loi_va_khong_mau() {
        // Không có --include-partial-messages: lấy chữ từ bản đầy đủ.
        let sk = doc_het(
            NoiChay::ClaudeCode,
            &[
                r#"{"type":"assistant","message":{"id":"m","content":[{"type":"text","text":"Chào"}]}}"#,
                r#"{"type":"result","subtype":"error_during_execution","is_error":true,"result":"Invalid API key · Please run /login"}"#,
                "không phải json",
                "",
            ],
        );
        assert_eq!(sk[0], SuKien::Chu("Chào".into()));
        let SuKien::XongLuot(k) = &sk[1] else { panic!() };
        assert!(!k.thanh_cong && k.loi.contains("/login"));
        assert_eq!(sk.len(), 2);
    }

    #[test]
    fn gui_hai_kieu() {
        let d = dong_gui(NoiChay::Antigravity, "a\nb \"c\"");
        assert!(!d.contains('\n'));
        let v: Value = serde_json::from_str(&d).unwrap();
        assert_eq!(v["event"], "user");
        assert_eq!(v["message"]["content"], "a\nb \"c\"");
        let v: Value = serde_json::from_str(&dong_gui(NoiChay::ClaudeCode, "x")).unwrap();
        assert_eq!(v["type"], "user");
        assert_eq!(v["message"]["role"], "user");
        assert_eq!(ten_hien_agy("write_to_file"), "Write");
        assert_eq!((ten_hien_agy("write_file"), ten_hien_agy("edit_file")), ("Write".into(), "Edit".into()));
        assert_eq!(mot_dong("a\n  b", 10), "a b");
    }

    #[test]
    fn ket_qua_toolsearch_hien_ten_cong_cu() {
        ::loi::ngon_ngu::dat(::loi::ngon_ngu::NgonNgu::Vi);
        let v: Value = serde_json::from_str(r#"[{"type":"tool_reference","tool_name":"mcp__x__list"},{"type":"text","text":"ok"}]"#).unwrap();
        assert_eq!(chu_ket_qua(&v), "↳ nạp công cụ mcp__x__list\nok");
    }

    #[test]
    fn xin_phep_va_tra_loi() {
        let mut b = BoDoc::moi(NoiChay::ClaudeCode);
        let sk = b.doc(r#"{"type":"control_request","request_id":"r1","request":{"subtype":"can_use_tool","tool_name":"Bash","input":{"command":"ls -la D:/"},"tool_use_id":"toolu_9","blocked_path":"D:\\","permission_suggestions":[{"type":"addRules","rules":[{"toolName":"Bash","ruleContent":"ls:*"}],"behavior":"allow","destination":"localSettings"}]}}"#);
        let SuKien::XinPhep { ma, id, ten, tom_tat, ly_do, dau_vao, goi_y, .. } = &sk[0] else { panic!("{sk:?}") };
        assert_eq!((ma.as_str(), id.as_str(), ten.as_str()), ("r1", "toolu_9", "Bash"));
        assert!(tom_tat.contains("ls -la D:/") && ly_do.contains("D:\\"));
        assert_eq!(phan_se_doi(&serde_json::json!({"file_path": "a", "content": "x\ny"})), "+ x\n+ y");
        assert_eq!(phan_se_doi(&serde_json::json!({"old_string": "a", "new_string": "b"})), "− a\n+ b");
        assert_eq!(phan_se_doi(dau_vao), "");
        // Đã hỏi thì kết quả bị từ chối của chính công cụ đó không thành khối "bị chặn" nữa.
        let sau = b.doc(r#"{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"toolu_9","content":"Permission denied by user","is_error":true}]}}"#);
        assert!(!sau.iter().any(|s| matches!(s, SuKien::TuChoi { .. })));

        let v: Value = serde_json::from_str(&dong_tra_loi_quyen(ma, true, true, dau_vao, goi_y.as_ref())).unwrap();
        assert_eq!(v["type"], "control_response");
        assert_eq!(v["response"]["subtype"], "success");
        assert_eq!(v["response"]["request_id"], "r1");
        assert_eq!(v["response"]["response"]["behavior"], "allow");
        assert_eq!(v["response"]["response"]["updatedInput"]["command"], "ls -la D:/");
        // "Cả phiên": giữ trong phiên, không ghi tệp cài đặt của người dùng.
        assert_eq!(v["response"]["response"]["updatedPermissions"][0]["destination"], "session");
        let v: Value = serde_json::from_str(&dong_tra_loi_quyen("r2", true, false, dau_vao, goi_y.as_ref())).unwrap();
        assert!(v["response"]["response"].get("updatedPermissions").is_none());
        let v: Value = serde_json::from_str(&dong_tra_loi_quyen("r3", false, false, dau_vao, None)).unwrap();
        assert_eq!(v["response"]["response"]["behavior"], "deny");
        assert!(v["response"]["response"]["message"].as_str().is_some_and(|m| !m.is_empty()));

        assert_eq!(b.doc(r#"{"type":"control_cancel_request","request_id":"r1"}"#), vec![SuKien::HuyXinPhep { ma: "r1".into() }]);
        assert_eq!(b.doc(r#"{"type":"control_request","request_id":"r4","request":{"subtype":"hook_callback"}}"#), vec![SuKien::YeuCauLa { ma: "r4".into(), loai: "hook_callback".into() }]);
        let v: Value = serde_json::from_str(&dong_bao_loi_yeu_cau("r4", "hook_callback")).unwrap();
        assert_eq!((v["response"]["subtype"].as_str(), v["response"]["request_id"].as_str()), (Some("error"), Some("r4")));
    }
}
