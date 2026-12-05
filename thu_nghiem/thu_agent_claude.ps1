# Thử agent lớn Claude Code trong ứng dụng (chạy bằng PowerShell 7, quyền thường).
#
# Chạy trong một cửa sổ PowerShell riêng, KHÔNG chạy bên trong một phiên Claude Code:
#   pwsh -NoProfile -File .\thu_agent_claude.ps1
#
# Tệp lệnh này:
#   1. Dựng một thư mục mẫu tự đặt tên (thu_nghiem\agent_claude_thu). Không dùng tên tệp thật.
#   2. Chạy quanlytep.exe ở chế độ tự chạy, cửa sổ ẩn ngoài màn hình, không giành tiêu điểm,
#      dữ liệu riêng ở thu_nghiem\du_lieu_agent_claude (không đụng %LOCALAPPDATA%\QuanLyTep).
#   3. Mở phiên Claude Code, gửi 3 câu lệnh, chỉ xin kế hoạch (KHÔNG làm, không ghi đĩa).
#   4. In thời gian mở phiên, thời gian từng lượt, RAM và kế hoạch Claude đề xuất.
#   5. Dọn thư mục mẫu và thư mục dữ liệu.
#
# Cần trước: đã cài và đăng nhập Claude Code (lệnh `claude` chạy được trong cửa sổ này),
# đã dựng bản release: cargo build --release -p giao_dien
#
# Tham số (để thử chính tệp lệnh này với chương trình khác):
#   -Noi claude|antigravity    agent lớn dùng (mặc định claude)
#   -ChuongTrinh <tệp .exe>    chỉ định chương trình agent (mặc định tự tìm)
#   -Muc nhanh|ky              mức (mặc định nhanh)
#   -GiuLai                    không dọn thư mục mẫu và dữ liệu (để xem lại)
param(
    [ValidateSet('claude', 'antigravity')][string]$Noi = 'claude',
    [string]$ChuongTrinh = '',
    [ValidateSet('nhanh', 'ky')][string]$Muc = 'nhanh',
    [switch]$GiuLai
)

$ErrorActionPreference = 'Stop'
$utf8 = [Text.UTF8Encoding]::new($false)
[Console]::OutputEncoding = $utf8

$goc = $PSScriptRoot
$exe = Join-Path $goc '..\target\release\quanlytep.exe'
if (-not (Test-Path -LiteralPath $exe)) {
    Write-Output "Chưa có bản release. Chạy trước: cargo build --release -p giao_dien"
    exit 1
}
if ($Noi -eq 'claude' -and -not $ChuongTrinh -and $env:CLAUDECODE) {
    Write-Output "Đang ở trong một phiên Claude Code. Hãy mở một cửa sổ PowerShell riêng rồi chạy lại."
    exit 1
}

$mau = Join-Path $goc 'agent_claude_thu'
$duLieu = Join-Path $goc 'du_lieu_agent_claude'
& (Join-Path $goc 'tao_du_lieu_agent.ps1') -Dich $mau | Out-Null
if (Test-Path -LiteralPath $duLieu) { Remove-Item -LiteralPath $duLieu -Recurse -Force -Confirm:$false }
New-Item -ItemType Directory -Path $duLieu | Out-Null

function Get-AnhChup([string]$thuMuc) {
    Get-ChildItem -LiteralPath $thuMuc -Recurse -Force |
        ForEach-Object { '{0}|{1}|{2}' -f $_.FullName.Substring($thuMuc.Length), $(if ($_.PSIsContainer) { 'd' } else { $_.Length }), $_.LastWriteTimeUtc.Ticks } |
        Sort-Object
}
$truoc = Get-AnhChup $mau

$cau = @(
    'gom các báo cáo tiến độ vào thư mục 04_Báo cáo',
    'đổi tên các bản vẽ theo mẫu YYYY-MM tên',
    'xoá các bản trùng'
)
# Mỗi lượt chờ tối đa 130 giây (ứng dụng tự cắt ở 120 giây). Không có bước "lam": chỉ xem kế hoạch.
$buoc = @('cho:1500', 'agent-mo', 'cho-agent:180000')
foreach ($c in $cau) { $buoc += "agent-hoi:$c"; $buoc += 'cho-agent:130000' }

$thamSo = @($mau, '--du-lieu', $duLieu, '--ten-phien', 'thu_agent_claude', '--agent', $Noi, '--agent-muc', $Muc,
    '--hien-agent', '--kich-thuoc', '1280x800', '--kich-ban', ($buoc -join ';'))
if ($ChuongTrinh) { $thamSo += @('--agent-chuong-trinh', $ChuongTrinh) }

Write-Output "Agent: $Noi, mức $Muc. Gửi $($cau.Count) câu lệnh trên thư mục mẫu $(Split-Path $mau -Leaf) ($((Get-ChildItem -LiteralPath $mau).Count) mục)."
Write-Output 'Đang chạy (có thể tới vài phút)…'

$psi = [Diagnostics.ProcessStartInfo]::new((Resolve-Path -LiteralPath $exe).Path)
foreach ($a in $thamSo) { $psi.ArgumentList.Add($a) }
$psi.UseShellExecute = $false; $psi.CreateNoWindow = $true
$psi.RedirectStandardOutput = $true; $psi.RedirectStandardError = $true
$psi.StandardOutputEncoding = $utf8; $psi.StandardErrorEncoding = $utf8
$dongHo = [Diagnostics.Stopwatch]::StartNew()
$p = [Diagnostics.Process]::Start($psi)
$loiRa = $p.StandardError.ReadToEndAsync()
$ra = $p.StandardOutput.ReadToEnd()
$p.WaitForExit()
$dongHo.Stop()
$ma = $p.ExitCode
$p.Dispose()

# Mỗi bước "cho-agent" in một khối: dòng "[agent] ..." rồi các dòng kế hoạch.
$khoi = @()
$hien = $null
foreach ($dong in ($ra -split "`r?`n")) {
    if ($dong.StartsWith('[agent]')) { if ($hien) { $khoi += , $hien }; $hien = [Collections.Generic.List[string]]::new(); $hien.Add($dong) }
    elseif ($dong.StartsWith('[') -or $dong.StartsWith('mau_nhan=') -or $dong.StartsWith('nen:') -or $dong.StartsWith('tu_kiem:') -or $dong.StartsWith('da_chup=')) { if ($hien) { $khoi += , $hien; $hien = $null } }
    elseif ($hien -and $dong.Trim()) { $hien.Add($dong) }
}
if ($hien) { $khoi += , $hien }

function Get-Truong([string]$dong, [string]$ten) {
    if ($dong -match "(?:^| )$ten=«([^»]*)»") { return $Matches[1] }
    if ($dong -match "(?:^| )$ten=(\[[^\]]*\]|\S+)") { return $Matches[1] }
    return ''
}

Write-Output ''
if ($khoi.Count -eq 0) {
    Write-Output "Không đọc được kết quả. Mã thoát $ma."
    Write-Output $loiRa.Result
} else {
    $dau = $khoi[0][0]
    $loiMo = Get-Truong $dau 'loi'
    Write-Output ("Mở phiên tới lúc sẵn sàng: {0} giây (gồm lượt gửi đặc tả). Pha: {1}." -f (Get-Truong $dau 'giay_mo').Trim('[', ']'), (Get-Truong $dau 'pha'))
    if ($loiMo) { Write-Output "Lỗi khi mở: $loiMo" }
    for ($i = 1; $i -lt $khoi.Count; $i++) {
        $d = $khoi[$i][0]
        Write-Output ''
        Write-Output ("Câu {0}: {1}" -f $i, $cau[$i - 1])
        $loi = Get-Truong $d 'loi'
        if ($loi -and (Get-Truong $d 'pha') -eq 'Loi') { Write-Output "  Lỗi: $loi"; continue }
        $luot = (Get-Truong $d 'giay_luot').Trim('[', ']') -split ','
        Write-Output ("  Thời gian lượt: {0} giây" -f $luot[-1])
        Write-Output ("  Trả lời: {0}" -f (Get-Truong $d 'tra_loi'))
        $bl = Get-Truong $d 'bi_loai'
        if ($bl) { Write-Output "  Bị loại: $bl" }
        if ($khoi[$i].Count -gt 1) { $khoi[$i] | Select-Object -Skip 1 | ForEach-Object { Write-Output "  $_" } }
    }
    $cuoi = $khoi[-1][0]
    Write-Output ''
    Write-Output ("Trung vị thời gian lượt: {0} giây. RAM cây tiến trình agent (working set / riêng / đỉnh): {1} / {2} / {3} MB. Số lần tự mở lại: {4}. Thư mục chạy của agent vẫn rỗng: {5}." -f `
        (Get-Truong $cuoi 'trung_vi'), (Get-Truong $cuoi 'ram_ws_mb'), (Get-Truong $cuoi 'ram_rieng_mb'), (Get-Truong $cuoi 'ram_dinh_mb'), (Get-Truong $cuoi 'so_mo_lai'), ((Get-Truong $cuoi 'thu_muc_chay_rong') -replace 'Some\(true\)', 'có' -replace 'Some\(false\)', 'KHÔNG' -replace 'None', 'chưa kiểm'))
}
Write-Output ("Cả lần chạy: {0:0.0} giây, mã thoát {1}." -f $dongHo.Elapsed.TotalSeconds, $ma)

$sau = Get-AnhChup $mau
$giongNhau = -not (Compare-Object $truoc $sau)
Write-Output ("Thư mục mẫu không bị đổi (đúng như mong đợi vì chỉ xem kế hoạch): {0}" -f $giongNhau)

if (-not $GiuLai) {
    Remove-Item -LiteralPath $mau -Recurse -Force -Confirm:$false
    Remove-Item -LiteralPath $duLieu -Recurse -Force -Confirm:$false
    Write-Output 'Đã dọn thư mục mẫu và dữ liệu thử.'
}
