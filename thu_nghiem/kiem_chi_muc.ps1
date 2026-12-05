# Kiểm tiến trình chỉ mục nền sau khi đăng nhập. Chạy bằng QUYỀN THƯỜNG
# (cửa sổ PowerShell bình thường), NGAY sau khi đăng nhập. Không tự xin quyền,
# không đổi gì trên máy. Kết quả chỉ có số đếm, giờ, thời gian: không có tên tệp.
#
# Thứ tự (lần tìm đầu tiên phải chạy TRƯỚC mọi thứ chạm vào chỉ mục):
#   1. tim-thu: tìm thử 2 lần qua ống (lần 1 "nguội" ngay sau khởi động, lần 2 "nóng").
#   2. Giờ: giờ khởi động Windows, kiểu khởi động lần gần nhất (lạnh / Fast
#      Startup / thức từ ngủ đông), HiberbootEnabled (Fast Startup, chỉ đọc),
#      dòng DUNG của lần chạy trước và số giờ máy tắt.
#   3. Nhật ký chạy của lần khởi động gần nhất: luôn in các dòng khởi động
#      (BAT_DAU, ONG, TRANG_THAI_LUU, CACH, SAN_SANG, KHOI_DONG, NAP_TRUOC...),
#      cùng các dòng TIM, LUU và các dòng cuối.
#   4. Trạng thái tiến trình (hỏi qua ống).   5. ACL của ống.
#   6. Đối chiếu với ENUM mới và tập liên kết cứng đọc từ MFT (lệnh so-khop do
#      chính tiến trình chỉ mục quyền cao làm, nên KHÔNG cần cửa sổ quản trị).
#
# Mọi dòng in ra được lưu vào thu_nghiem\ket_qua_kiem_chi_muc_<giờ>.txt
# (chỉ số đếm; không có tên tệp, tên người dùng hay tên máy).
#
#   .\kiem_chi_muc.ps1              mặc định: 80 dòng nhật ký cuối
#   .\kiem_chi_muc.ps1 -SoDong 300
# (-Ong và -DuLieu chỉ dùng khi người phát triển chạy thử trên ổ khác.)

param([int]$SoDong = 80, [string]$Ong = '', [string]$DuLieu = '')
$ErrorActionPreference = 'Continue'
$batDauKiem = Get-Date

$thuNghiem = $PSScriptRoot
$ungDung = Split-Path -Parent $thuNghiem
$kiem = Join-Path $ungDung 'target\release\quanlytep_chimuc_kiem.exe'
if (-not $DuLieu) { $DuLieu = Join-Path $env:ProgramData 'QuanLyTep\ChiMuc' }
$nhatKy = Join-Path $DuLieu 'nhat_ky.txt'
$thamOng = if ($Ong) { @('--ong', $Ong) } else { @() }
$tepKetQua = Join-Path $thuNghiem ('ket_qua_kiem_chi_muc_{0:yyyyMMdd_HHmmss}.txt' -f $batDauKiem)
$ra = New-Object System.Collections.Generic.List[string]
$vn = [Globalization.CultureInfo]::InvariantCulture

function Viet([string]$s = '', [string]$mau = '') {
    if ($mau) { Write-Host $s -ForegroundColor $mau } else { Write-Host $s }
    $ra.Add($s)
}
function Chay([string[]]$thamSo) {
    & $kiem @thamSo @thamOng 2>&1 | ForEach-Object { Viet ([string]$_) }
    return $LASTEXITCODE
}
function Luu-KetQua {
    try {
        [IO.File]::WriteAllLines($tepKetQua, $ra, (New-Object Text.UTF8Encoding($true)))
        Write-Host ''
        Write-Host "Da luu ket qua vao: $tepKetQua"
    } catch { Write-Host "Khong luu duoc ket qua: $($_.Exception.Message)" -ForegroundColor Yellow }
}
function Gio-Dong([string]$d) {
    try { return [datetime]::ParseExact($d.Substring(0, 23), 'yyyy-MM-dd HH:mm:ss.fff', $vn) } catch { return $null }
}

Viet ("bat_dau_kiem={0:yyyy-MM-dd HH:mm:ss.fff}" -f $batDauKiem)
if (-not (Test-Path -LiteralPath $kiem)) {
    Viet "Chua co $kiem ; dung truoc: cd ung_dung; cargo build --release -p chi_muc_nen"
    Luu-KetQua
    exit 1
}

Viet ''
Viet '===== 1. TIM THU (lan tim dau tien sau khoi dong, chay truoc moi thu) ====='
$tienTrinhChay = $true
$choTu = Get-Date
while ($true) {
    $dongTim = @(& $kiem tim-thu @thamOng 2>&1 | ForEach-Object { [string]$_ })
    $maTim = $LASTEXITCODE
    $chuaSanSang = ($dongTim -join ' ') -match 'CHUA_SAN_SANG'
    if (-not $chuaSanSang -or ((Get-Date) - $choTu).TotalSeconds -ge 120) { break }
    Start-Sleep -Milliseconds 500
}
$dongTim | ForEach-Object { Viet $_ }
Viet ("cho_san_sang_s={0:N1} (thoi gian cho chi muc san sang truoc lan tim nay)" -f ((Get-Date) - $choTu).TotalSeconds)
if ($maTim -eq 2) { $tienTrinhChay = $false }

Viet ''
Viet '===== 2. GIO ====='
$gioBoot = $null
try {
    $gioBoot = (Get-CimInstance Win32_OperatingSystem).LastBootUpTime
    Viet ("khoi_dong_windows={0:yyyy-MM-dd HH:mm:ss}" -f $gioBoot)
} catch { Viet 'khoi_dong_windows=khong_doc_duoc' }
Viet ("bay_gio={0:yyyy-MM-dd HH:mm:ss}" -f (Get-Date))
try {
    $ev = Get-WinEvent -FilterHashtable @{ LogName = 'System'; ProviderName = 'Microsoft-Windows-Kernel-Boot'; Id = 27 } -MaxEvents 1 -ErrorAction Stop
    $kieu = [int]$ev.Properties[0].Value
    $ten = switch ($kieu) { 0 { 'khoi_dong_lanh' } 1 { 'fast_startup' } 2 { 'thuc_tu_ngu_dong' } default { 'khac' } }
    Viet ("kieu_khoi_dong_gan_nhat={0} ({1}) luc={2:yyyy-MM-dd HH:mm:ss}" -f $kieu, $ten, $ev.TimeCreated)
} catch { Viet 'kieu_khoi_dong_gan_nhat=khong_doc_duoc' }
try {
    $hb = Get-ItemPropertyValue -LiteralPath 'HKLM:\SYSTEM\CurrentControlSet\Control\Session Manager\Power' -Name HiberbootEnabled -ErrorAction Stop
    Viet ("HiberbootEnabled={0} ({1})" -f $hb, $(if ($hb -eq 1) { 'Fast Startup BAT: Shut down = ngu dong nhan he dieu hanh' } else { 'Fast Startup TAT: Shut down = tat that' }))
} catch { Viet 'HiberbootEnabled=khong_co (Fast Startup coi nhu tat)' }

Viet ''
Viet '===== 3. NHAT KY CHAY ====='
if (Test-Path -LiteralPath $nhatKy) {
    Start-Sleep -Seconds 1   # cho tien trinh ghi xong cac dong TIM vua tao
    $dong = @(Get-Content -LiteralPath $nhatKy -Encoding UTF8)
    $cuoi = -1
    for ($i = $dong.Count - 1; $i -ge 0; $i--) { if ($dong[$i] -match '  BAT_DAU ') { $cuoi = $i; break } }
    if ($cuoi -ge 0) {
        $truoc = -1
        for ($i = $cuoi - 1; $i -ge 0; $i--) { if ($dong[$i] -match '  DUNG |  BAO_KET_THUC_PHIEN|  LUU ') { $truoc = $i; break } }
        $gioBatDau = Gio-Dong $dong[$cuoi]
        if ($truoc -ge 0) {
            Viet "(dong cuoi cua lan chay truoc) $($dong[$truoc])"
            $gioDung = Gio-Dong $dong[$truoc]
            if ($dong[$truoc] -match 'gio_dung=(\S+)') {
                try { $gioDung = [datetime]::ParseExact($Matches[1], 'yyyy-MM-dd_HH:mm:ss.fff', $vn) } catch { }
            }
            if ($gioDung) {
                if ($gioBoot -and $gioBoot -gt $gioDung) { Viet ("gio_tat_may_tu_dung_toi_khoi_dong_windows={0:N2}" -f ($gioBoot - $gioDung).TotalHours) }
                elseif ($gioBoot) { Viet 'gio_tat_may=khong_tinh_duoc (lan dung truoc xay ra SAU gio khoi dong Windows: may khong tat giua hai lan chay, hoac Fast Startup giu gio khoi dong cu)' }
                if ($gioBatDau) { Viet ("gio_tu_dung_toi_bat_dau_lan_nay={0:N2}" -f ($gioBatDau - $gioDung).TotalHours) }
                if ($dong[$truoc] -notmatch '  DUNG ') { Viet 'luu_y: lan truoc khong co dong DUNG (may tat dot ngot hoac bi dung cung); gio tren tinh tu dong cuoi.' 'Yellow' }
            }
        } else { Viet '(khong thay dong nao cua lan chay truoc)' }
        $khoiDong = '  (BAT_DAU|ONG|TRANG_THAI_LUU|CACH|DOC_MFT|BAT_KIP|SAN_SANG|KHOI_DONG|NAP_TRUOC|LOI)'
        $lanNay = @($dong[$cuoi..($dong.Count - 1)])
        $tuDong = [Math]::Max(0, $lanNay.Count - $SoDong)
        for ($i = 0; $i -lt $lanNay.Count; $i++) {
            if ($i -ge $tuDong -or $lanNay[$i] -match $khoiDong) { Viet $lanNay[$i] }
        }
        if ($tuDong -gt 0) { Viet "(da bo $tuDong dong giua khong phai dong khoi dong; them -SoDong de xem het)" }
    } else {
        $dong | Select-Object -Last $SoDong | ForEach-Object { Viet $_ }
    }
} else {
    Viet "Chua co $nhatKy : tac vu chua chay lan nao (da chay dang_ky_chi_muc.ps1 chua?)."
}

Viet ''
Viet '===== 4. TRANG THAI (qua ong, quyen thuong) ====='
$maTrangThai = Chay @('trang-thai')
if ($maTrangThai -eq 2 -or -not $tienTrinhChay) {
    Viet ''
    Viet 'Tien trinh chi muc KHONG chay. Buoc can quyen quan tri (cua so "Terminal (Admin)"):' 'Yellow'
    Viet '  Start-ScheduledTask -TaskName "QuanLyTep ChiMuc"      (chay lai tac vu), hoac'
    Viet '  .\dang_ky_chi_muc.ps1                                  (dang ky lai neu tac vu da mat)'
    Viet 'Doi chieu tai cho khong qua tien trinh cung can quan tri:'
    Viet "  & '$kiem' so-khop-tai-cho C:"
    Luu-KetQua
    exit 2
}

Viet ''
Viet '===== 5. ACL CUA ONG ====='
$null = Chay @('kiem-ong')

Viet ''
Viet '===== 6. DOI CHIEU VOI ENUM MOI VA LIEN KET CUNG TU MFT (co the mat 10-60 giay) ====='
$batDau = Get-Date
while (((Get-Date) - $batDau).TotalSeconds -lt 120) {
    if ((& $kiem trang-thai @thamOng) -match 'san_sang=CO') { break }
    Start-Sleep -Seconds 2
}
$maSoKhop = Chay @('so-khop')
if ($maSoKhop -ne 0) {
    Viet 'Doi chieu chua chay duoc (xem dong ket_qua o tren). Neu bao CHUA_SAN_SANG: cho them it giay roi chay lai.' 'Yellow'
}

Viet ''
Viet 'Nho ghi kem khi dan ket qua: luc dang nhap co thay hop UAC nao khong (CO/KHONG).'
Luu-KetQua
