# Gỡ tác vụ "QuanLyTep ChiMuc" và dừng tiến trình chỉ mục nền (bản thử).
#
# NGƯỜI DÙNG TỰ CHẠY trong cửa sổ PowerShell QUẢN TRỊ (tiến trình chạy quyền
# cao nên chỉ cửa sổ quản trị mới dừng được nó). Tệp này KHÔNG tự xin quyền.
#
# Các bước:
#   1. Xoá tác vụ khỏi Task Scheduler (lần đăng nhập sau không chạy nữa).
#   2. Dừng tiến trình: trước hết gửi lệnh đóng thường (taskkill không /F) để
#      nó kịp lưu và ghi dòng DUNG vào nhật ký; sau 10 giây còn chạy thì buộc dừng.
#   3. Giữ nguyên thư mục chi_muc_du_lieu (nhật ký chạy cần cho báo cáo). Muốn
#      xoá luôn (tệp chỉ mục có tên tệp thật của ổ C:) thì thêm -XoaDuLieu.
#
#   .\go_chi_muc.ps1              gỡ tác vụ, dừng tiến trình, giữ dữ liệu
#   .\go_chi_muc.ps1 -XoaDuLieu   như trên và xoá thư mục chi_muc_du_lieu

param([switch]$XoaDuLieu)
$ErrorActionPreference = 'Stop'
$TenTacVu = 'QuanLyTep ChiMuc'

$danhTinh = [Security.Principal.WindowsIdentity]::GetCurrent()
$laQuanTri = ([Security.Principal.WindowsPrincipal]$danhTinh).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
if (-not $laQuanTri) {
    Write-Host 'Chua phai cua so quan tri. Bam phai nut Start -> "Terminal (Admin)", roi chay lai tep nay.' -ForegroundColor Yellow
    exit 1
}

$thuNghiem = $PSScriptRoot
$ungDung = Split-Path -Parent $thuNghiem
$thuMucChay = Join-Path $env:ProgramFiles 'QuanLyTep\ChiMuc'
$exe = Join-Path $thuMucChay 'quanlytep_chimuc.exe'
$goc = Join-Path $env:ProgramData 'QuanLyTep'
$duLieu = Join-Path $goc 'ChiMuc'

# 1. Xoá tác vụ (nếu có).
$t = Get-ScheduledTask -TaskName $TenTacVu -ErrorAction SilentlyContinue
if ($t) {
    Unregister-ScheduledTask -TaskName $TenTacVu -Confirm:$false
    Write-Host "Da xoa tac vu '$TenTacVu'."
} else {
    Write-Host "Khong co tac vu '$TenTacVu'."
}

# 2. Dừng đúng tiến trình chạy từ tệp đã dựng (không đụng quanlytep.exe của ứng dụng).
$cacTienTrinh = @(Get-Process -Name 'quanlytep_chimuc' -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $exe })
foreach ($p in $cacTienTrinh) {
    taskkill /PID $p.Id | Out-Null
    if (-not $p.WaitForExit(10000)) {
        Stop-Process -Id $p.Id -Force
        Write-Host "Da buoc dung tien trinh $($p.Id) (khong kip dong thuong)."
    } else {
        Write-Host "Da dung tien trinh $($p.Id) (dong thuong, da luu)."
    }
}
if ($cacTienTrinh.Count -eq 0) { Write-Host 'Khong co tien trinh quanlytep_chimuc.exe nao dang chay.' }

# 3. Xoá tệp chạy đã chép vào Program Files (và thư mục QuanLyTep nếu trống).
if (Test-Path -LiteralPath $thuMucChay) {
    Remove-Item -LiteralPath $thuMucChay -Recurse -Force -Confirm:$false
    Write-Host "Da xoa $thuMucChay"
}
$gocChay = Split-Path -Parent $thuMucChay
if ((Test-Path -LiteralPath $gocChay) -and -not (Get-ChildItem -LiteralPath $gocChay -Force)) { Remove-Item -LiteralPath $gocChay -Force -Confirm:$false }

# 4. Dữ liệu ở ProgramData.
if ($XoaDuLieu) {
    if (Test-Path -LiteralPath $duLieu) {
        Remove-Item -LiteralPath $duLieu -Recurse -Force -Confirm:$false
        Write-Host "Da xoa $duLieu"
    }
    if ((Test-Path -LiteralPath $goc) -and -not (Get-ChildItem -LiteralPath $goc -Force)) { Remove-Item -LiteralPath $goc -Force -Confirm:$false }
} else {
    Write-Host "Giu nguyen $duLieu (nhat_ky.txt dung cho bao cao; chay lai voi -XoaDuLieu de xoa ca tep chi muc)."
}
