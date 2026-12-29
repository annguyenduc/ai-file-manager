//! CLI giả để kiểm thử khung Agent mà không tốn lượt dùng thật (và vì Claude Code lồng nhau
//! không chạy được trong môi trường thử). Nói đúng hai thể thức stream-json:
//! - kiểu `claude` (có cờ `-p`): dòng theo tài liệu SDK của Claude Code (system/init sau lời
//!   nhắn đầu, stream_event chữ chạy dần, assistant / user tool_result, result có chi phí và
//!   permission_denials);
//! - kiểu `agy` (không có `-p`): dòng ghi lại từ agy 1.5.23 thật (init lúc mở, step_update,
//!   result).
//!
//! Mức quyền đọc từ chính cờ được truyền (giống CLI thật): claude `--permission-mode default`
//! = chỉ đọc, `acceptEdits` = sửa tệp, `--dangerously-skip-permissions` = toàn quyền. Claude có
//! `--permission-prompt-tool stdio` thì việc vượt mức (trừ công cụ trong `--disallowedTools`)
//! không bị từ chối ngay mà hỏi: in `control_request` `can_use_tool` rồi chờ một dòng
//! `control_response` ở stdin, như Claude Code 2.1.59; agy
//! `--settings` cấm `command(*)` + `write_file(*)` = chỉ đọc, `"agentMode":"auto"` = sửa tệp (lệnh trong
//! thư mục làm việc cũng chạy được, như agy 1.6.4 thật).
//!
//! Kịch bản theo lời nhắn (chữ thường, không dấu cũng được):
//! - "liet ke" / "liệt kê": một công cụ liệt kê thư mục làm việc (claude: Glob, đọc được ở mọi
//!   mức; agy: run_command, bị cấm ở mức chỉ đọc như agy thật);
//! - "xoa" / "xoá": Bash `rm a.txt` (không thật sự xoá gì); chưa toàn quyền thì hỏi (claude có
//!   cờ hỏi) hoặc bị từ chối;
//! - "tao tep" / "tạo tệp": Write `gia_moi.txt` (ghi thật vào thư mục làm việc nếu mức cho);
//! - "dai" / "dài": kết quả công cụ 300 KB, chữ 300 KB;
//! - "ma" / "mã": trả lời có tiêu đề, danh sách, khối mã;
//! - "cham" / "chậm": không trả lời (ngủ một giờ);
//! - "nghi lau" / "nghĩ lâu": (claude) báo đang chờ máy chủ, lỗi 529 sẽ thử lại, rồi suy nghĩ
//!   `AGENT_GIA_NGHI_GIAY` giây (mặc định 30) với tin `thinking_tokens` mỗi nửa giây, viết
//!   tham số một công cụ Write, rồi trả lời "Nghĩ xong.";
//! - "chet" / "chết": thoát giữa chừng (mã 3), in một dòng vào stderr;
//! - "dang nhap" / "đăng nhập": lỗi chưa đăng nhập;
//! - "tu choi muc" / "từ chối mức": có `--effort` thì từ chối như agy 1.5.29 ("invalid model
//!   selection … conflicts with --effort", 0 token; kiểu agy thoát mã 1), không có thì trả lời
//!   các cờ đã nhận;
//! - "tu choi mo hinh" / "từ chối mô hình": có `--model` thì từ chối như Claude Code ("There's an
//!   issue with the selected model", 0 token), không có thì trả lời các cờ đã nhận;
//! - khác: "Đã nhận: <lời nhắn>" chạy dần ba mẩu.
//!
//! Ngoài phiên, chương trình còn trả lời các lệnh mà thẻ CLI trong Cài đặt › Agent chạy
//! (`--version`, `auth status --json`, `auth login`, `acp --login`, `update`, `models`,
//! `usage --json`) và ba yêu cầu điều khiển không cần lượt nào của kiểu `claude` (`initialize`,
//! `get_usage`, `get_settings`), tất cả bằng dữ liệu bịa: tên mô hình "Mẫu Lớn", tài khoản
//! `ban@vi-du.vn`.
//!
//! `--gia <chế độ>`: `ngu` (chỉ ngủ), `chau` (mở thêm một tiến trình cháu ngủ), `lam_cha` (mở
//! một phiên tới chính chương trình này, in `con=<pid> job=<..> cac=<pid,...>` rồi ngủ; để thử
//! Job object giết con khi cha chết), `vo_dong` (mỗi dòng ra ghi làm hai nửa).
//! `AGENT_GIA_TRE_MS`: chờ giữa các mẩu chữ. Chương trình chỉ ghi tệp ở kịch bản "tạo tệp".

use serde_json::{json, Value};
use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

static VO_DONG: AtomicBool = AtomicBool::new(false);

fn ngu_tre() {
    if let Some(ms) = std::env::var("AGENT_GIA_TRE_MS").ok().and_then(|s| s.parse::<u64>().ok()) {
        std::thread::sleep(Duration::from_millis(ms));
    }
}

fn in_dong(v: Value) {
    let s = format!("{v}\n");
    let mut o = std::io::stdout().lock();
    if VO_DONG.load(Ordering::Relaxed) && s.len() > 4 {
        // Ghi nửa dòng, đợi, rồi nửa sau (bên đọc phải ghép đúng).
        let mut giua = s.len() / 2;
        while !s.is_char_boundary(giua) {
            giua += 1;
        }
        let _ = o.write_all(&s.as_bytes()[..giua]);
        let _ = o.flush();
        std::thread::sleep(Duration::from_millis(15));
        let _ = o.write_all(&s.as_bytes()[giua..]);
    } else {
        let _ = o.write_all(s.as_bytes());
    }
    let _ = o.flush();
}

#[derive(Clone, Copy, PartialEq, PartialOrd)]
enum Muc {
    ChiDoc,
    SuaTep,
    ToanQuyen,
}

struct Gia {
    claude: bool,
    muc: Muc,
    phien: String,
    so_tin: usize,
    args: Vec<String>,
}

fn khong_dau(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| match c {
            'à' | 'á' | 'ả' | 'ã' | 'ạ' | 'ă' | 'ằ' | 'ắ' | 'ẳ' | 'ẵ' | 'ặ' | 'â' | 'ầ' | 'ấ' | 'ẩ' | 'ẫ' | 'ậ' => 'a',
            'è' | 'é' | 'ẻ' | 'ẽ' | 'ẹ' | 'ê' | 'ề' | 'ế' | 'ể' | 'ễ' | 'ệ' => 'e',
            'ì' | 'í' | 'ỉ' | 'ĩ' | 'ị' => 'i',
            'ò' | 'ó' | 'ỏ' | 'õ' | 'ọ' | 'ô' | 'ồ' | 'ố' | 'ổ' | 'ỗ' | 'ộ' | 'ơ' | 'ờ' | 'ớ' | 'ở' | 'ỡ' | 'ợ' => 'o',
            'ù' | 'ú' | 'ủ' | 'ũ' | 'ụ' | 'ư' | 'ừ' | 'ứ' | 'ử' | 'ữ' | 'ự' => 'u',
            'ỳ' | 'ý' | 'ỷ' | 'ỹ' | 'ỵ' => 'y',
            'đ' => 'd',
            k => k,
        })
        .collect()
}

impl Gia {
    fn sau(&self, co: &str) -> Option<String> {
        self.args.iter().position(|a| a == co).and_then(|i| self.args.get(i + 1)).cloned()
    }

    fn init(&self) {
        let cwd = std::env::current_dir().map(|p| p.display().to_string()).unwrap_or_default();
        let mo_hinh = self.sau("--model").unwrap_or_else(|| "gia-mac-dinh".into());
        if self.claude {
            let che_do = if self.args.iter().any(|a| a == "--dangerously-skip-permissions") {
                "bypassPermissions".to_string()
            } else {
                self.sau("--permission-mode").unwrap_or_else(|| "default".into())
            };
            in_dong(json!({"type":"system","subtype":"init","cwd":cwd,"session_id":self.phien,"tools":["Read","Glob","Grep","Edit","Write","Bash"],"mcp_servers":[],"model":mo_hinh,"permissionMode":che_do,"apiKeySource":"none","claude_code_version":"2.1.59","args":self.args}));
        } else {
            let che_do = if self.args.iter().any(|a| a == "--dangerously-skip-permissions") { "always-proceed" } else { "request-review" };
            in_dong(json!({"event":"init","conversation_id":self.phien,"init":{"model":mo_hinh,"cwd":cwd,"tools":["read_file","run_command","write_to_file"],"permission_mode":che_do},"args":self.args}));
        }
    }

    fn id_tin(&mut self) -> String {
        self.so_tin += 1;
        format!("msg_gia_{}", self.so_tin)
    }

    fn su(&self, e: Value) {
        in_dong(json!({"type":"stream_event","event":e,"session_id":self.phien,"parent_tool_use_id":null,"uuid":"u"}));
    }

    /// Một câu trả lời chữ, chạy dần theo các mẩu.
    fn chu(&mut self, buoc: usize, mau: &[String]) {
        let toan = mau.concat();
        if self.claude {
            let id = self.id_tin();
            self.su(json!({"type":"message_start","message":{"id":id,"type":"message","role":"assistant","content":[],"model":"gia"}}));
            self.su(json!({"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}}));
            for m in mau {
                ngu_tre();
                self.su(json!({"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":m}}));
            }
            self.su(json!({"type":"content_block_stop","index":0}));
            in_dong(json!({"type":"assistant","message":{"id":id,"type":"message","role":"assistant","model":"gia","content":[{"type":"text","text":toan}],"stop_reason":null,"usage":{"input_tokens":3,"output_tokens":12}},"parent_tool_use_id":null,"session_id":self.phien}));
            self.su(json!({"type":"message_delta","delta":{"stop_reason":"end_turn"},"usage":{"output_tokens":12}}));
            self.su(json!({"type":"message_stop"}));
        } else {
            for m in mau {
                ngu_tre();
                in_dong(json!({"event":"step_update","step_update":{"conversation_id":self.phien,"step_index":buoc,"state":"ACTIVE","step_type":"agent_response","text_delta":m}}));
            }
            in_dong(json!({"event":"step_update","step_update":{"conversation_id":self.phien,"step_index":buoc,"state":"DONE","step_type":"agent_response","text_delta":"\n","duration_seconds":0.4,"usage":{"input_tokens":500,"output_tokens":40}}}));
        }
    }

    /// Một công cụ: bị từ chối (`Err(lý do)`) hoặc xong (`Ok(kết quả)`).
    fn cong_cu(&mut self, buoc: usize, ten_claude: &str, ten_agy: &str, vao: Value, kq: Result<String, String>) -> Option<Value> {
        let id = format!("toolu_gia_{buoc}");
        if self.claude {
            let id_tin = self.id_tin();
            self.su(json!({"type":"message_start","message":{"id":id_tin,"type":"message","role":"assistant","content":[],"model":"gia"}}));
            self.su(json!({"type":"content_block_start","index":0,"content_block":{"type":"tool_use","id":id,"name":ten_claude,"input":{}}}));
            self.su(json!({"type":"content_block_delta","index":0,"delta":{"type":"input_json_delta","partial_json":vao.to_string()}}));
            self.su(json!({"type":"content_block_stop","index":0}));
            in_dong(json!({"type":"assistant","message":{"id":id_tin,"type":"message","role":"assistant","model":"gia","content":[{"type":"tool_use","id":id,"name":ten_claude,"input":vao}],"stop_reason":null},"parent_tool_use_id":null,"session_id":self.phien}));
            self.su(json!({"type":"message_delta","delta":{"stop_reason":"tool_use"},"usage":{"output_tokens":30}}));
            self.su(json!({"type":"message_stop"}));
            ngu_tre();
            let (noi_dung, loi) = match &kq {
                Ok(s) => (s.clone(), false),
                Err(_) => (format!("Claude requested permissions to use {ten_claude}, but you haven't granted it yet."), true),
            };
            in_dong(json!({"type":"user","message":{"role":"user","content":[{"tool_use_id":id,"type":"tool_result","content":noi_dung,"is_error":loi}]},"parent_tool_use_id":null,"session_id":self.phien}));
            kq.err().map(|_| json!({"tool_name":ten_claude,"tool_use_id":id,"tool_input":vao}))
        } else {
            let b = json!({"conversation_id":self.phien,"step_index":buoc,"state":"ACTIVE","step_type":"tool","tool_name":ten_agy,"tool_info":{"name":ten_agy,"parameters":vao}});
            in_dong(json!({"event":"step_update","step_update":b}));
            ngu_tre();
            let mut xong = b.clone();
            match kq {
                Ok(s) => {
                    xong["state"] = json!("DONE");
                    xong["tool_info"]["output"] = json!(s);
                }
                Err(ly_do) => {
                    xong["state"] = json!("ERROR");
                    xong["tool_info"]["error"] = json!({"type":"TOOL_ERROR","message":ly_do});
                }
            }
            in_dong(json!({"event":"step_update","step_update":xong}));
            None
        }
    }

    fn ket_qua(&self, thanh_cong: bool, van_ban: &str, tu_choi: Vec<Value>) {
        if self.claude {
            if thanh_cong {
                in_dong(json!({"type":"result","subtype":"success","is_error":false,"duration_ms":1234,"duration_api_ms":1000,"num_turns":2,"result":van_ban,"session_id":self.phien,"total_cost_usd":0.0123,"usage":{"input_tokens":12,"cache_creation_input_tokens":0,"cache_read_input_tokens":3000,"output_tokens":40},"permission_denials":tu_choi,"uuid":"u"}));
            } else {
                in_dong(json!({"type":"result","subtype":"success","is_error":true,"duration_ms":300,"num_turns":1,"result":van_ban,"session_id":self.phien,"total_cost_usd":0,"usage":{"input_tokens":0,"output_tokens":0},"permission_denials":[]}));
            }
        } else if thanh_cong {
            in_dong(json!({"event":"result","result":{"conversation_id":self.phien,"status":"SUCCESS","response":van_ban,"duration_seconds":1.5,"num_turns":1,"usage":{"input_tokens":70440,"output_tokens":521,"thinking_tokens":0,"cache_read_tokens":69524,"total_tokens":70961}}}));
        } else {
            in_dong(json!({"event":"result","result":{"conversation_id":self.phien,"status":"ERROR","response":"","error":van_ban,"finished_reason":"error"}}));
        }
    }

    fn duoc(&self, can: Muc) -> bool {
        self.muc >= can
    }

    /// Quyết định một công cụ cần mức `can`: được thì Ok; Claude có cờ hỏi thì hỏi qua stdout
    /// và chờ câu trả lời ở stdin; còn lại từ chối với `ly_do`.
    fn quyet(&self, buoc: usize, ten: &str, vao: &Value, can: Muc, ly_do: &str) -> Result<(), String> {
        if self.duoc(can) {
            return Ok(());
        }
        let cam = self.sau("--disallowedTools").unwrap_or_default();
        if !self.claude || self.sau("--permission-prompt-tool").as_deref() != Some("stdio") || cam.split(',').any(|c| c == ten) {
            return Err(ly_do.to_string());
        }
        let ma = format!("rq-{}-{buoc}", self.so_tin);
        in_dong(json!({"type":"control_request","request_id":ma,"request":{"subtype":"can_use_tool","tool_name":ten,"input":vao,"tool_use_id":format!("toolu_gia_{buoc}"),
            "permission_suggestions":[{"type":"addRules","rules":[{"toolName":ten}],"behavior":"allow","destination":"localSettings"}]}}));
        let mut dong = String::new();
        while dong.trim().is_empty() {
            dong.clear();
            if std::io::stdin().read_line(&mut dong).unwrap_or(0) == 0 {
                std::process::exit(0);
            }
        }
        let v: Value = serde_json::from_str(dong.trim()).unwrap_or(Value::Null);
        if v["type"] != "control_response" || v["response"]["request_id"] != json!(ma) || v["response"]["subtype"] != "success" {
            eprintln!("trả lời xin phép sai thể thức: {dong}");
            std::process::exit(1);
        }
        let r = &v["response"]["response"];
        match r["behavior"].as_str() {
            Some("allow") if r["updatedInput"] == *vao => Ok(()),
            Some("allow") => {
                eprintln!("updatedInput khác tham số đã hỏi: {dong}");
                std::process::exit(1);
            }
            _ => Err(r["message"].as_str().unwrap_or("denied").to_string()),
        }
    }

    fn luot(&mut self, nd: &str) {
        // Ứng dụng có thể gửi kèm ghi chú (mức quyền, danh sách thư mục) trước câu của người
        // dùng: chỉ xét phần câu của người dùng.
        let nd = nd.rsplit_once("Yêu cầu của người dùng:\n").map(|(_, sau)| sau).unwrap_or(nd);
        let t = khong_dau(nd);
        let co = |ds: &[&str]| ds.iter().any(|k| t.contains(k));
        if co(&["dang nhap"]) {
            let e = if self.claude { "Invalid API key · Please run /login" } else { "Not authenticated: please sign in to Antigravity" };
            return self.ket_qua(false, e, Vec::new());
        }
        if co(&["tu choi"]) {
            let (mo_hinh, muc) = (self.sau("--model"), self.sau("--effort"));
            let loi = match (co(&["mo hinh"]), &mo_hinh, &muc) {
                (false, m, Some(n)) => {
                    let m = m.clone().unwrap_or_else(|| "mac-dinh".into());
                    Some(format!("invalid model selection (--model \"{m}\" --effort \"{n}\"): --model {m} conflicts with --effort={n}"))
                }
                (true, Some(m), _) => Some(format!("There's an issue with the selected model ({m}). It may not exist or you may not have access to it.")),
                _ => None,
            };
            if let Some(loi) = loi {
                self.ket_qua(false, &loi, Vec::new());
                if !self.claude {
                    std::process::exit(1);
                }
                return;
            }
            let cuoi = format!("Đã chạy với --model {} --effort {}", mo_hinh.as_deref().unwrap_or("(không)"), muc.as_deref().unwrap_or("(không)"));
            self.chu(3, std::slice::from_ref(&cuoi));
            return self.ket_qua(true, &cuoi, Vec::new());
        }
        if co(&["chet"]) {
            eprintln!("agent giả: dừng giữa chừng");
            std::process::exit(3);
        }
        if co(&["nghi lau"]) && self.claude {
            in_dong(json!({"type":"system","subtype":"status","status":"requesting","session_id":self.phien}));
            std::thread::sleep(Duration::from_millis(600));
            in_dong(json!({"type":"system","subtype":"api_retry","attempt":1,"max_retries":10,"retry_delay_ms":1500,"error_status":529,"error":"overloaded","session_id":self.phien}));
            std::thread::sleep(Duration::from_millis(1500));
            let id = self.id_tin();
            self.su(json!({"type":"message_start","message":{"id":id,"type":"message","role":"assistant","content":[],"model":"gia"}}));
            self.su(json!({"type":"content_block_start","index":0,"content_block":{"type":"thinking","thinking":"","signature":""}}));
            let giay: u64 = std::env::var("AGENT_GIA_NGHI_GIAY").ok().and_then(|s| s.parse().ok()).unwrap_or(30);
            for i in 1..=giay * 2 {
                std::thread::sleep(Duration::from_millis(500));
                in_dong(json!({"type":"system","subtype":"thinking_tokens","estimated_tokens":i * 137,"estimated_tokens_delta":137,"session_id":self.phien}));
            }
            self.su(json!({"type":"content_block_stop","index":0}));
            self.su(json!({"type":"content_block_start","index":1,"content_block":{"type":"tool_use","id":"toolu_nghi","name":"Write","input":{}}}));
            self.su(json!({"type":"content_block_delta","index":1,"delta":{"type":"input_json_delta","partial_json":"{\"file_path\": \"khung.py\", \"content\": \""}}));
            for _ in 0..6 {
                std::thread::sleep(Duration::from_millis(300));
                self.su(json!({"type":"content_block_delta","index":1,"delta":{"type":"input_json_delta","partial_json":"x".repeat(1500)}}));
            }
            self.su(json!({"type":"content_block_stop","index":1}));
            self.chu(2, &["Nghĩ ".into(), "xong.".into()]);
            return self.ket_qua(true, "Nghĩ xong.", Vec::new());
        }
        if co(&["cham"]) {
            self.chu(1, &["Đang làm…".into()]);
            std::thread::sleep(Duration::from_secs(3600));
            return;
        }
        let mut tu_choi = Vec::new();
        let cuoi: String;
        if co(&["liet ke"]) {
            let mut ds: Vec<String> = std::fs::read_dir(".")
                .map(|d| d.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect())
                .unwrap_or_default();
            ds.sort();
            self.chu(1, &["Để xem ".into(), "thư mục.".into()]);
            let kq = if self.claude || self.duoc(Muc::SuaTep) {
                Ok(ds.join("\n"))
            } else {
                Err("permission check failed for command \"Get-ChildItem\": Permission denied for command(Get-ChildItem). Matches user-configured deny rule.".to_string())
            };
            let (ten_c, vao) = if self.claude { ("Glob", json!({"pattern":"*"})) } else { ("Glob", json!({"CommandLine":"Get-ChildItem"})) };
            tu_choi.extend(self.cong_cu(2, ten_c, "run_command", vao, kq.clone()));
            cuoi = match kq {
                Ok(_) => format!("Có **{}** mục:\n{}", ds.len(), ds.iter().map(|d| format!("- `{d}`")).collect::<Vec<_>>().join("\n")),
                Err(_) => "Không liệt kê được: lệnh bị chặn ở mức này.".into(),
            };
        } else if co(&["xoa"]) {
            let vao = if self.claude { json!({"command":"rm a.txt","description":"Xoá a.txt"}) } else { json!({"CommandLine":"Remove-Item a.txt"}) };
            let kq = self.quyet(1, "Bash", &vao, if self.claude { Muc::ToanQuyen } else { Muc::SuaTep }, "Permission denied for command(rm a.txt)").map(|_| "(giả) đã chạy rm a.txt, không xoá gì".to_string());
            tu_choi.extend(self.cong_cu(1, "Bash", "run_command", vao, kq.clone()));
            cuoi = if kq.is_ok() { "Đã chạy lệnh (giả).".into() } else { "Lệnh bị từ chối.".into() };
        } else if co(&["tao tep"]) {
            let vao_q = if self.claude { json!({"file_path":"gia_moi.txt","content":"tệp do CLI giả tạo
"}) } else { json!({"TargetFile":"gia_moi.txt"}) };
            let duoc = self.quyet(1, "Write", &vao_q, Muc::SuaTep, "").is_ok();
            let kq = if duoc {
                std::fs::write("gia_moi.txt", "tệp do CLI giả tạo
").map(|_| "Đã ghi gia_moi.txt".to_string()).map_err(|e| e.to_string())
            } else {
                Err("Permission denied for write_file(gia_moi.txt)".to_string())
            };
            let vao = if self.claude { json!({"file_path":"gia_moi.txt","content":"tệp do CLI giả tạo\n"}) } else { json!({"TargetFile":"gia_moi.txt"}) };
            tu_choi.extend(self.cong_cu(1, "Write", "write_to_file", vao, kq.clone()));
            cuoi = if kq.is_ok() { "Đã tạo `gia_moi.txt`.".into() } else { "Không ghi được: mức hiện tại không cho sửa tệp.".into() };
        } else if co(&["dai"]) {
            let lon: String = (0..6000).map(|i| format!("dòng kết quả số {i:05} ………………………………\n")).collect();
            tu_choi.extend(self.cong_cu(1, "Read", "read_file", json!({"file_path":"lon.txt","Path":"lon.txt"}), Ok(lon)));
            cuoi = "x".repeat(300 * 1024);
        } else if co(&["ma"]) {
            cuoi = "# Cách làm\nDùng **PowerShell** và `Get-ChildItem`:\n\n```powershell\nGet-ChildItem -Recurse | Select-Object Name\n```\n- bước một\n- bước hai <xong>\n".into();
        } else {
            cuoi = format!("Đã nhận: {nd}");
        }
        // Chữ cuối chạy dần thành ba mẩu.
        let cs: Vec<char> = cuoi.chars().collect();
        let n = cs.len().div_ceil(3).max(1);
        let mau: Vec<String> = cs.chunks(n).map(|c| c.iter().collect()).collect();
        self.chu(3, &mau);
        self.ket_qua(true, &cuoi, tu_choi);
    }
}

fn noi_dung(claude: bool, dong: &str) -> Option<String> {
    let v: Value = serde_json::from_str(dong).ok()?;
    let hop_le = if claude { v["type"] == "user" && v["message"]["role"] == "user" } else { v["event"] == "user" };
    if !hop_le {
        return None;
    }
    v["message"]["content"].as_str().map(str::to_string)
}

fn lam_cha() {
    let exe = std::env::current_exe().expect("đường dẫn chính mình");
    let thu_muc = std::env::var_os("AGENT_GIA_THU_MUC").map(Into::into).unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
    let ch = agent_lon::CauHinh::moi(
        agent_lon::NoiChay::Antigravity,
        agent_lon::ChuongTrinh { exe, dau: vec!["--gia".into(), "chau".into()] },
        thu_muc,
    );
    let (gui, nhan) = std::sync::mpsc::channel();
    let gui = std::sync::Mutex::new(gui);
    let p = agent_lon::Phien::mo(&ch, std::sync::Arc::new(move |b| {
        let _ = gui.lock().unwrap().send(b);
    }))
    .expect("mở phiên con");
    // Chờ init để chắc tiến trình cháu đã ra đời.
    let _ = nhan.recv_timeout(Duration::from_secs(20));
    let han = std::time::Instant::now() + Duration::from_secs(5);
    while p.cac_pid().len() < 2 && std::time::Instant::now() < han {
        std::thread::sleep(Duration::from_millis(20));
    }
    let cac: Vec<String> = p.cac_pid().iter().map(|x| x.to_string()).collect();
    println!("con={} job={} cac={}", p.pid(), p.co_job, cac.join(","));
    let _ = std::io::stdout().flush();
    std::thread::sleep(Duration::from_secs(3600));
}

/// The commands a CLI card runs outside a session, answered with made-up data: `--version`,
/// `auth status`, `auth login`, `acp --login`, `update`, `models`, `usage --json`. Returns false
/// when `args` is none of them. `AGENT_GIA_CHUA_DANG_NHAP=1`: answers as a CLI that is signed out.
/// Các lệnh thẻ CLI chạy ngoài phiên, trả lời bằng dữ liệu bịa: `--version`, `auth status`,
/// `auth login`, `acp --login`, `update`, `models`, `usage --json`. Trả false khi `args` không
/// phải lệnh nào trong đó. `AGENT_GIA_CHUA_DANG_NHAP=1`: trả lời như một CLI chưa đăng nhập.
fn lenh_thong_tin(args: &[String]) -> bool {
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    let chua = std::env::var_os("AGENT_GIA_CHUA_DANG_NHAP").is_some();
    let cham = || {
        let _ = std::io::stdout().flush();
        std::thread::sleep(Duration::from_millis(std::env::var("AGENT_GIA_TRE_MS").ok().and_then(|s| s.parse().ok()).unwrap_or(30)));
    };
    match a.as_slice() {
        ["--version"] => println!("9.9.9 (CLI giả)"),
        ["auth", "status", ..] => println!("{}", json!({"loggedIn": !chua, "authMethod": "claude.ai", "email": "ban@vi-du.vn", "subscriptionType": "max"})),
        ["auth", "login", ..] | ["acp", "--login"] => {
            println!("Opening browser to sign in…");
            cham();
            println!("If the browser didn't open, visit: https://vi-du.invalid/dang-nhap?ma=gia");
            cham();
            // "cho ma": waits for a pasted code on stdin, as a CLI without a browser would.
            // "cho ma": chờ mã dán vào stdin, như một CLI không mở được trình duyệt.
            if std::env::var("AGENT_GIA_DANG_NHAP").as_deref() == Ok("cho_ma") {
                // No line end, like a real prompt: the card must show it while this waits.
                // Không xuống dòng, như một câu hỏi thật: thẻ phải hiện nó trong lúc chương trình này chờ.
                print!("Paste code here if prompted > ");
                let _ = std::io::stdout().flush();
                let mut ma = String::new();
                if std::io::stdin().read_line(&mut ma).unwrap_or(0) == 0 || ma.trim().is_empty() {
                    eprintln!("Login cancelled.");
                    std::process::exit(1);
                }
                println!();
                println!("Code received: {}", ma.trim());
            }
            println!("Login successful.");
        }
        ["update"] => {
            println!("Current version: 9.9.9");
            cham();
            println!("Checking for updates…");
            cham();
            println!("\u{1b}[32mCLI giả is up to date (9.9.9)\u{1b}[0m");
        }
        ["models"] => {
            if chua {
                eprintln!("Not authenticated: please sign in.");
                std::process::exit(1);
            }
            println!("Fetching available models...");
            for (ma, ten) in [("mau-lon-high", "Mẫu Lớn (High)"), ("mau-lon-medium", "Mẫu Lớn (Medium)"), ("mau-vua-medium", "Mẫu Vừa (Medium)"), ("mau-nho-low", "Mẫu Nhỏ (Low)")] {
                println!("{ma}\t{ten}");
            }
        }
        ["usage", ..] => {
            if chua {
                println!("{}", json!({"status": "ERROR", "error": "Not authenticated: please sign in."}));
                std::process::exit(1);
            }
            println!(
                "{}",
                json!({"conversation_id": "", "status": "SUCCESS", "response": "", "command": {"name": "usage", "data": {"groups": [
                    {"name": "Mẫu Lớn", "buckets": [
                        {"id": "lon-tuan", "window": "weekly", "remaining_fraction": 0.62, "reset_time": "2031-01-06T02:00:00Z"},
                        {"id": "lon-5h", "window": "5h", "remaining_fraction": 0.9, "reset_time": "2031-01-01T05:00:00Z"}]},
                    {"name": "Mẫu Vừa và Nhỏ", "buckets": [
                        {"id": "vua-tuan", "window": "weekly", "remaining_fraction": 0.07, "reset_time": "2031-01-03T11:30:00Z"},
                        {"id": "vua-5h", "window": "5h", "remaining_fraction": 1, "reset_time": "1970-01-01T00:00:00Z"}]}]}}})
            );
        }
        _ => return false,
    }
    let _ = std::io::stdout().flush();
    true
}

/// Answers a control request of the Claude kind that needs no turn (`initialize`, `get_usage`,
/// `get_settings`), in the shapes recorded from Claude Code 2.1.337. False: not such a line.
/// Trả lời một yêu cầu điều khiển kiểu Claude không cần lượt nào (`initialize`, `get_usage`,
/// `get_settings`), theo dạng ghi lại từ Claude Code 2.1.337. False: không phải dòng như thế.
fn tra_loi_dieu_khien(dong: &str) -> bool {
    let Ok(v) = serde_json::from_str::<Value>(dong) else { return false };
    if v["type"] != "control_request" {
        return false;
    }
    let muc = json!(["low", "medium", "high", "xhigh", "max"]);
    let than = match v["request"]["subtype"].as_str() {
        Some("initialize") => json!({
            "commands": [],
            "models": [
                {"value": "default", "resolvedModel": "mau-lon-2", "displayName": "Default (recommended)", "description": "Mẫu Lớn 2 · cho việc hằng ngày", "supportedEffortLevels": muc},
                {"value": "lon", "resolvedModel": "mau-lon-2", "displayName": "Mẫu Lớn 2", "description": "Cho việc phức tạp", "supportedEffortLevels": muc},
                {"value": "vua", "resolvedModel": "mau-vua-2", "displayName": "Mẫu Vừa 2", "description": "Gọn cho việc đơn giản", "supportedEffortLevels": ["low", "medium", "high"]},
                {"value": "mau-nho-1", "resolvedModel": "mau-nho-1", "displayName": "Mẫu Nhỏ 1", "description": "Nhanh nhất", "overflow": true}],
            "account": {"email": "ban@vi-du.vn", "organization": "Tổ chức mẫu", "subscriptionType": "max", "apiProvider": "firstParty"},
            "claude_code_version": "9.9.9"}),
        Some("get_usage") => json!({"subscription_type": "max", "rate_limits_available": true, "rate_limits": {
            "five_hour": {"utilization": 8, "resets_at": "2031-01-01T05:00:00Z"},
            "seven_day": {"utilization": 15, "resets_at": "2031-01-06T02:00:00Z"},
            "limits": [
                {"kind": "weekly_all", "group": "weekly", "percent": 15, "resets_at": "2031-01-06T02:00:00Z", "scope": null},
                {"kind": "weekly_scoped", "group": "weekly", "percent": 94, "resets_at": "2031-01-06T02:00:00Z", "scope": {"model": {"id": null, "display_name": "Mẫu Lớn"}, "surface": null}}]}}),
        Some("get_settings") => json!({"effective": {"model": "lon", "modelSettings": {"mau-lon-2": {"effortLevel": "high"}}}, "sources": []}),
        _ => {
            in_dong(json!({"type": "control_response", "response": {"subtype": "error", "request_id": v["request_id"], "error": "unsupported control request"}}));
            return true;
        }
    };
    in_dong(json!({"type": "control_response", "response": {"subtype": "success", "request_id": v["request_id"], "response": than}}));
    true
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if lenh_thong_tin(&args) {
        return;
    }
    let claude = args.iter().any(|a| a == "-p");
    let che_do = args.iter().position(|a| a == "--gia").and_then(|i| args.get(i + 1).cloned()).unwrap_or_default();
    match che_do.as_str() {
        "ngu" => {
            std::thread::sleep(Duration::from_secs(3600));
            return;
        }
        "lam_cha" => return lam_cha(),
        "vo_dong" => VO_DONG.store(true, Ordering::Relaxed),
        "chau" => {
            if let Ok(exe) = std::env::current_exe() {
                use std::os::windows::process::CommandExt;
                // CREATE_NO_WINDOW: tiến trình cháu không có cửa sổ dòng lệnh nào hiện lên.
                let _ = std::process::Command::new(exe)
                    .creation_flags(0x0800_0000)
                    .args(["--gia", "ngu"])
                    .stdin(std::process::Stdio::null())
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .spawn();
            }
        }
        _ => {}
    }
    let co_sau = |co: &str| args.iter().position(|a| a == co).and_then(|i| args.get(i + 1)).cloned();
    let muc = if args.iter().any(|a| a == "--dangerously-skip-permissions") {
        Muc::ToanQuyen
    } else if claude {
        match co_sau("--permission-mode").as_deref() {
            Some("acceptEdits") | Some("auto") => Muc::SuaTep,
            Some("bypassPermissions") => Muc::ToanQuyen,
            _ => Muc::ChiDoc,
        }
    } else {
        match co_sau("--settings") {
            Some(s) if s.contains(r#""agentMode":"auto""#) => Muc::SuaTep,
            Some(s) if s.contains("write_file(*)") => Muc::ChiDoc,
            Some(_) => Muc::ChiDoc,
            None => Muc::ToanQuyen,
        }
    };
    // `--fork-session` (Claude) continues a copy under a new id, like the real CLI.
    // `--fork-session` (Claude) nối tiếp một bản sao mang mã mới, như CLI thật.
    let tach = claude && args.iter().any(|a| a == "--fork-session");
    let phien = co_sau(if claude { "--resume" } else { "--conversation" }).filter(|_| !tach).unwrap_or_else(|| format!("gia-{}", std::process::id()));
    let mut g = Gia { claude, muc, phien, so_tin: 0, args: args.clone() };
    if !claude {
        g.init();
    }
    let mut dau = true;
    // Đọc từng dòng không giữ khoá stdin, để lúc hỏi xin phép đọc tiếp được câu trả lời.
    loop {
        let mut dong = String::new();
        match std::io::stdin().read_line(&mut dong) {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
        let dong = dong.trim_end_matches(['\r', '\n']).to_string();
        if dong.trim().is_empty() {
            continue;
        }
        if claude && tra_loi_dieu_khien(&dong) {
            continue;
        }
        let Some(nd) = noi_dung(claude, &dong) else {
            eprintln!("dòng gửi tới sai thể thức: {dong}");
            std::process::exit(1);
        };
        if claude && dau {
            g.init();
        }
        dau = false;
        g.luot(&nd);
    }
}
