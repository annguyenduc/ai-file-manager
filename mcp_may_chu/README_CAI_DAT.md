# Hướng dẫn tích hợp `mcp_may_chu` vào `ai-file-manager`

Gói này bổ sung một **Remote Streamable HTTP MCP Server** viết bằng Rust (`rmcp` + `axum`) dùng trực tiếp hai crate lõi `loi` và `tim` của `ai-file-manager`.

## Yêu cầu
- Rust toolchain `>= 1.88` (`rustup update stable`) để biên dịch `rmcp 3.x`.
- `cloudflared` (Cloudflare Tunnel) để mở HTTPS ra Internet an toàn mà không cần mở port router.

## Bước 1: Gắn crate vào workspace `ai-file-manager`
1. Giải nén thư mục `mcp_may_chu/` vào ngay thư mục gốc của kho `ai-file-manager`.
2. Mở tệp `Cargo.toml` ở gốc workspace và thêm `"mcp_may_chu"` vào mảng `members`:
   ```toml
   [workspace]
   resolver = "2"
   members = ["loi", "giao_dien", "tim", "quy_tac", "xem_truoc", "agent_lon", "tich_hop", "bo_cai", "chi_muc_nen", "mcp_may_chu"]
   ```
3. Thêm `mcp_config.toml` và `mcp_audit.log` vào `.gitignore` để tránh lỡ tay đẩy khóa bí mật lên GitHub.

## Bước 2: Tạo cấu hình bảo mật
1. Sao chép `mcp_may_chu/mcp_config.example.toml` thành `mcp_may_chu/mcp_config.toml`.
2. Sinh một `secure_key` ngẫu nhiên trên PowerShell:
   ```powershell
   -join ((48..57)+(65..90)+(97..122) | Get-Random -Count 40 | % {[char]$_})
   ```
3. Điền `secure_key` và các thư mục dự án của bạn vào `allow_dirs`. Mặc định `chay_lenh` đang tắt để an toàn tối đa.

## Bước 3: Biên dịch và chạy cục bộ
```powershell
cargo run --release -p mcp_may_chu -- mcp_may_chu/mcp_config.toml
```
Kiểm tra nhanh máy chủ đã lên chưa:
```powershell
curl http://127.0.0.1:8787/health
```

## Bước 4: Nối ra HTTPS bằng Cloudflare Tunnel
- **Test nhanh (link miễn phí tạm thời):**
  ```powershell
  cloudflared tunnel --url http://127.0.0.1:8787
  ```
- **Dùng lâu dài với custom domain (khuyên dùng):** Tạo Named Tunnel trên Cloudflare Zero Trust Dashboard, trỏ subdomain (ví dụ `mcp.tenmiencuaban.com`) về `http://127.0.0.1:8787`.

> **Lưu ý về Host header (DNS Rebinding protection của `rmcp`):** Nếu client báo lỗi `403 Forbidden` khi gọi qua custom domain, kiểm tra cấu hình `allowed_hosts` trong `StreamableHttpServerConfig` của phiên bản `rmcp` bạn cài để thêm tên miền của bạn (hoặc truyền `--http-host-header 127.0.0.1:8787` trên `cloudflared` khi chạy sau Cloudflare Access/Tunnel).

## Bước 5: Kết nối vào Gemini Web / ChatGPT / MCP Inspector
- **Endpoint URL:** `https://<ten-mien-cua-ban>/mcp`
- **Header xác thực:** `Authorization: Bearer <secure_key>` (hoặc `X-MCP-Key: <secure_key>`).
- **Test trước khi cắm lên web:** Chạy `npx @modelcontextprotocol/inspector` để kiểm tra danh sách 5 tool chỉ đọc (`trang_thai_chi_muc`, `liet_ke_thu_muc`, `tim_tep`, `doc_tep`, `tim_noi_dung`) phản hồi đúng trước khi dán vào **Gemini Web → Settings & help → Connected Apps → Add a custom app**.
