# Đăng ký tác vụ "QuanLyTep ChiMuc" cho tiến trình chỉ mục nền (bản thử, vòng 3).
#
# NGƯỜI DÙNG TỰ CHẠY tệp này trong cửa sổ PowerShell QUẢN TRỊ
# (bấm phải nút Start -> "Terminal (Admin)"). Tệp này KHÔNG tự xin quyền.
#
# Tác vụ làm gì:
#   - Chép tệp đã dựng ung_dung\target\release\quanlytep_chimuc.exe vào
#     %ProgramFiles%\QuanLyTep\ChiMuc\ rồi chạy bản chép đó mỗi khi
#     CHÍNH tài khoản đang chạy lệnh này đăng nhập (không chạy cho ai khác).
#   - Quyền cao nhất (RunLevel Highest): Task Scheduler chạy thẳng bằng quyền
#     quản trị nên lúc đăng nhập KHÔNG hiện hộp UAC.
#   - Tiến trình chỉ ĐỌC ổ C: (MFT và nhật ký USN), giữ chỉ mục, nhật ký chạy
#     và mốc trong %ProgramData%\QuanLyTep\ChiMuc\ (chỉ quản trị ghi được, bạn
#     chỉ đọc; KHÔNG dùng %LOCALAPPDATA%\QuanLyTep), trả lời ứng dụng qua ống
#     có tên chỉ đọc.
#
# Tác vụ tối giản: một bộ kích hoạt lúc đăng nhập, một lệnh chạy. Không có
# kích hoạt theo mạng, theo lịch, theo sự kiện; không đánh thức máy; không
# cần mạng. Chỉ đặt thêm ba thiết lập bắt buộc để tiến trình chạy suốt phiên:
#   ExecutionTimeLimit PT0S  (mặc định Windows tự tắt tác vụ sau 72 giờ)
#   không dừng khi chạy pin  (mặc định dừng khi rút sạc)
#   Priority 6               (mức thường; mặc định 7 là mức thấp, đọc đĩa chậm lúc đăng nhập)
#
# Sau khi đăng ký, tệp này chạy tác vụ một lần ngay (để có chỉ mục và mốc
# trước khi tắt máy) rồi in các dòng nhật ký đầu tiên.
# Gỡ: chạy go_chi_muc.ps1 (cũng trong cửa sổ quản trị).
#
# Xem trước nội dung tác vụ mà không đăng ký gì (cửa sổ thường cũng được):
#   .\dang_ky_chi_muc.ps1 -ChiXem

param([switch]$ChiXem)
$ErrorActionPreference = 'Stop'
$TenTacVu = 'QuanLyTep ChiMuc'

# 1. Phải là cửa sổ quản trị (chỉ kiểm, không tự nâng quyền).
$danhTinh = [Security.Principal.WindowsIdentity]::GetCurrent()
$laQuanTri = ([Security.Principal.WindowsPrincipal]$danhTinh).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
if (-not $laQuanTri -and -not $ChiXem) {
    Write-Host 'Chua phai cua so quan tri. Bam phai nut Start -> "Terminal (Admin)", roi chay lai tep nay.' -ForegroundColor Yellow
    exit 1
}

# 2. Đường dẫn.
#    AN TOÀN: tác vụ quyền cao KHÔNG được trỏ vào tệp hay thư mục mà quyền thường ghi được.
#    Nếu trỏ vào đó, một chương trình lạ chạy quyền thường có thể tráo tệp chạy để được
#    chạy bằng quyền quản trị, hoặc cài lối tắt (junction) để tiến trình quyền cao ghi đè
#    tệp hệ thống. Vì vậy, trong chính cửa sổ quản trị này:
#      - chép tệp chạy vào  %ProgramFiles%\QuanLyTep\ChiMuc\   (quyền thường chỉ đọc);
#      - dữ liệu để ở       %ProgramData%\QuanLyTep\ChiMuc\    (chủ sở hữu là Administrators;
#        chỉ Administrators/SYSTEM được ghi, tài khoản của bạn chỉ được đọc).
$thuNghiem = $PSScriptRoot
$ungDung = Split-Path -Parent $thuNghiem
$exeDung = Join-Path $ungDung 'target\release\quanlytep_chimuc.exe'
$thuMucChay = Join-Path $env:ProgramFiles 'QuanLyTep\ChiMuc'
$exe = Join-Path $thuMucChay 'quanlytep_chimuc.exe'
$goc = Join-Path $env:ProgramData 'QuanLyTep'
$duLieu = Join-Path $goc 'ChiMuc'
if (-not (Test-Path -LiteralPath $exeDung) -and -not $ChiXem) {
    Write-Host "Chua co tep chay: $exeDung" -ForegroundColor Yellow
    Write-Host 'Dung truoc (cua so thuong): cd ung_dung; cargo build --release -p chi_muc_nen'
    exit 1
}
$sidNguoiDung = $danhTinh.User.Value
if (-not $ChiXem) {
    # 2a. Thư mục dữ liệu ở ProgramData. Nếu đã có sẵn (có thể do quyền thường tạo trước):
    #     từ chối khi bên trong có lối tắt (reparse point); không thì giành lại quyền sở hữu.
    foreach ($d in @($goc, $duLieu)) {
        if (Test-Path -LiteralPath $d) {
            $cacMuc = @(Get-Item -LiteralPath $d -Force) + @(Get-ChildItem -LiteralPath $d -Recurse -Force -ErrorAction SilentlyContinue)
            if ($cacMuc | Where-Object { $_.Attributes -band [IO.FileAttributes]::ReparsePoint }) {
                Write-Host "DUNG LAI: $d co loi tat (reparse point) - khong an toan. Kiem tra/xoa thu muc nay roi chay lai." -ForegroundColor Red
                exit 1
            }
        } else {
            New-Item -ItemType Directory -Path $d | Out-Null
        }
    }
    # Dừng tiến trình chỉ mục cũ (nếu đang chạy) TRƯỚC khi đổi quyền hay chép đè tệp.
    Get-Process -Name 'quanlytep_chimuc' -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $exe } | ForEach-Object {
        taskkill /PID $_.Id | Out-Null
        if (-not $_.WaitForExit(10000)) { Stop-Process -Id $_.Id -Force }
    }
    # Chủ sở hữu = Administrators (takeown /A dùng đặc quyền giành sở hữu của quản trị, chạy được
    # cả khi quyền trên tệp bị hỏng); bỏ kế thừa ở thư mục; Administrators + SYSTEM toàn quyền;
    # bạn chỉ đọc. Các tệp/thư mục con được đặt lại để chỉ kế thừa từ thư mục cha.
    foreach ($d in @($goc, $duLieu)) {
        takeown /F $d /R /A /D Y 2>&1 | Out-Null
        icacls $d /inheritance:r /grant:r '*S-1-5-32-544:(OI)(CI)F' '*S-1-5-18:(OI)(CI)F' "*${sidNguoiDung}:(OI)(CI)RX" /C /Q | Out-Null
    }
    if (Get-ChildItem -LiteralPath $duLieu -Force -ErrorAction SilentlyContinue) {
        icacls (Join-Path $duLieu '*') /reset /T /C /Q | Out-Null
    }
    # 2b. Chép tệp chạy vào Program Files (thư mục này mặc định chỉ cho quyền thường đọc/chạy).
    New-Item -ItemType Directory -Force -Path $thuMucChay | Out-Null
    Copy-Item -LiteralPath $exeDung -Destination $exe -Force
    # Chỉ xét quyền GHI thật: WriteData 0x2, AppendData 0x4, WriteEA 0x10, WriteAttributes 0x100,
    # Delete 0x10000, ChangePermissions 0x40000, TakeOwnership 0x80000, GENERIC_ALL/GENERIC_WRITE.
    $matGhi = 0x2 -bor 0x4 -bor 0x10 -bor 0x100 -bor 0x10000 -bor 0x40000 -bor 0x80000 -bor 0x10000000 -bor 0x40000000
    $acl = (Get-Acl -LiteralPath $exe).Access | Where-Object {
        $_.AccessControlType -eq 'Allow' -and
        $_.IdentityReference.Value -notmatch '\\(Administrators|SYSTEM|TrustedInstaller)$' -and
        (([int64]$_.FileSystemRights -band $matGhi) -ne 0)
    }
    if ($acl) {
        Write-Host "DUNG LAI: $exe con quyen ghi cho tai khoan thuong - khong an toan." -ForegroundColor Red
        exit 1
    }
    Write-Host "Da chep tep chay vao $exe ; du lieu o $duLieu (chi Administrators/SYSTEM ghi, ban chi doc)."
}

# 3. SID của tài khoản đang chạy: tác vụ chỉ kích hoạt và chỉ chạy dưới tài khoản này.
$sid = $danhTinh.User.Value
$esc = { param($s) [Security.SecurityElement]::Escape($s) }

# 4. Nội dung tác vụ (tối giản).
$xml = @"
<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo>
    <Description>Quan ly tep (ban thu): chi muc ten tep quyen cao, chi doc o C:, tra loi ung dung qua ong co ten chi doc.</Description>
  </RegistrationInfo>
  <Triggers>
    <LogonTrigger>
      <Enabled>true</Enabled>
      <UserId>$(& $esc $sid)</UserId>
    </LogonTrigger>
  </Triggers>
  <Principals>
    <Principal id="NguoiDung">
      <UserId>$(& $esc $sid)</UserId>
      <LogonType>InteractiveToken</LogonType>
      <RunLevel>HighestAvailable</RunLevel>
    </Principal>
  </Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <Priority>6</Priority>
  </Settings>
  <Actions Context="NguoiDung">
    <Exec>
      <Command>$(& $esc $exe)</Command>
      <Arguments>--o C: --du-lieu "$(& $esc $duLieu)"</Arguments>
    </Exec>
  </Actions>
</Task>
"@

if ($ChiXem) {
    Write-Host $xml
    Write-Host '(-ChiXem: chi in noi dung tac vu, khong dang ky, khong chay gi.)'
    exit 0
}

# 5. Đăng ký (ghi đè nếu đã có tác vụ cùng tên).
Register-ScheduledTask -TaskName $TenTacVu -Xml $xml -Force | Out-Null
$t = Get-ScheduledTask -TaskName $TenTacVu
Write-Host "Da dang ky tac vu '$TenTacVu': kich hoat=$($t.Triggers.Count) (luc dang nhap), quyen=$($t.Principal.RunLevel), chay=$exe"

# 6. Chạy ngay một lần để có chỉ mục và mốc trước khi tắt máy.
$nhatKy = Join-Path $duLieu 'nhat_ky.txt'
$soDongTruoc = 0
try { if (Test-Path -LiteralPath $nhatKy) { $soDongTruoc = @(Get-Content -LiteralPath $nhatKy -ErrorAction Stop).Count } }
catch { Write-Host "Chua doc duoc $nhatKy ($($_.Exception.Message)); van chay tiep." -ForegroundColor Yellow }
Start-ScheduledTask -TaskName $TenTacVu
Write-Host 'Da chay tac vu. Cho chi muc san sang (toi da 90 giay)...'
$batDau = Get-Date
$xong = $false
while (((Get-Date) - $batDau).TotalSeconds -lt 90) {
    Start-Sleep -Seconds 2
    if (Test-Path -LiteralPath $nhatKy) {
        $moi = @(Get-Content -LiteralPath $nhatKy -ErrorAction SilentlyContinue | Select-Object -Skip $soDongTruoc)
        if ($moi -match 'SAN_SANG|LOI |DA_CO_BAN') { $xong = $true; break }
    }
}
if (Test-Path -LiteralPath $nhatKy) {
    Get-Content -LiteralPath $nhatKy -ErrorAction SilentlyContinue | Select-Object -Skip $soDongTruoc
}
if (-not $xong) { Write-Host 'Chua thay dong SAN_SANG sau 90 giay; xem lai nhat_ky.txt sau it phut.' -ForegroundColor Yellow }
Write-Host ''
Write-Host ("GHI LAI GIO NAY: {0}" -f (Get-Date -Format 'yyyy-MM-dd HH:mm:ss')) -ForegroundColor Cyan
Write-Host 'Buoc tiep: dung may binh thuong, toi nay Shut down (tat may), sang mai dang nhap, cho 1 phut, roi chay kiem_chi_muc.ps1 (cua so thuong).'
