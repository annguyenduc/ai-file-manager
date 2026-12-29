# Đóng gói hai bản phát cho nội bộ:
# 1) QuanLyTep-1.6.0-setup.exe: bộ cài tự chứa (bo_cai.exe + năm tệp nén deflate
#    nối sau, xem bo_cai/src/goi.rs): quanlytep.exe, quanlytep_chimuc.exe,
#    quanlytep_chimuc_kiem.exe, DOC_TRUOC.txt, GIAY_PHEP_BEN_THU_BA.txt.
#    Cài cho cả máy vào Program Files (Windows hỏi UAC một lần), kèm chỉ mục nhanh.
# 2) QuanLyTep-1.6.0-win64.zip: bản chạy ngay, giải nén là dùng (không có chỉ
#    mục nhanh vì nó cần bộ cài đăng ký tác vụ quyền cao):
#    quanlytep.exe, DOC_TRUOC.txt, GIAY_PHEP_BEN_THU_BA.txt.
# Không gói gì khác (không dữ liệu thử, không tệp .tim, không tệp chỉ mục).
# Sau khi gói: kiểm danh sách tệp trong gói, phiên bản 1.6.0, biểu tượng,
# thư viện C liên kết tĩnh, manifest quyền quản trị của bộ cài.
# Chạy từ bất kỳ đâu: powershell -File ung_dung\dong_goi\dong_goi.ps1
# (Dựng bản release trước bằng dung_phat_hanh.ps1; script đó gọi luôn script này)
$ErrorActionPreference = "Stop"
$goc = Split-Path -Parent $PSScriptRoot
$phat = Join-Path $goc "target\release"
$zip = Join-Path $PSScriptRoot "QuanLyTep-1.6.0-win64.zip"
$cai = Join-Path $PSScriptRoot "QuanLyTep-1.6.0-setup.exe"
$tam = Join-Path $PSScriptRoot "tam_dong_goi"
$tepGoi = "quanlytep.exe", "quanlytep_chimuc.exe", "quanlytep_chimuc_kiem.exe", "DOC_TRUOC.txt", "GIAY_PHEP_BEN_THU_BA.txt"
$tepZip = "quanlytep.exe", "DOC_TRUOC.txt", "GIAY_PHEP_BEN_THU_BA.txt"
$tepChay = "quanlytep.exe", "quanlytep_chimuc.exe", "quanlytep_chimuc_kiem.exe"

foreach ($tep in $tepChay + "bo_cai.exe", "ghep_goi.exe") {
    if (-not (Test-Path (Join-Path $phat $tep))) { throw "Thiếu target\release\${tep}: chạy dung_phat_hanh.ps1" }
}

# Kiểm một tệp chạy: phiên bản 1.6.0, có biểu tượng, không cần thư viện C ngoài (CRT tĩnh).
function Test-TepChay([string]$duong) {
    $ten = Split-Path -Leaf $duong
    $tt = [Diagnostics.FileVersionInfo]::GetVersionInfo($duong)
    if ($tt.FileVersion -ne "1.6.0" -or $tt.ProductVersion -ne "1.6.0") { throw "${ten}: phiên bản '$($tt.FileVersion)' khác 1.6.0" }
    if ($tt.ProductName -ne "Quản lý tệp") { throw "${ten}: thiếu tài nguyên phiên bản" }
    $bt = [Drawing.Icon]::ExtractAssociatedIcon($duong)
    if (-not $bt) { throw "${ten}: không có biểu tượng" }
    $byte = [IO.File]::ReadAllBytes($duong)
    $chu = [Text.Encoding]::ASCII.GetString($byte)
    foreach ($dll in "VCRUNTIME140", "MSVCP140", "api-ms-win-crt-") {
        if ($chu.IndexOf($dll, [StringComparison]::OrdinalIgnoreCase) -ge 0) { throw "${ten}: còn phụ thuộc $dll (CRT không tĩnh)" }
    }
    # Tệp công khai không được mang đường dẫn hay tên người dùng của máy dựng (dung_phat_hanh.ps1).
    foreach ($lo in "$env:USERPROFILE\", "$goc\") {
        if ($chu.IndexOf($lo, [StringComparison]::OrdinalIgnoreCase) -ge 0) { throw "${ten}: còn đường dẫn của máy dựng, hãy dựng bằng dung_phat_hanh.ps1" }
    }
    "{0,-28} phiên bản {1}, có biểu tượng, CRT tĩnh" -f $ten, $tt.FileVersion
}
Add-Type -AssemblyName System.Drawing

if (Test-Path $tam) { Remove-Item -Recurse -Force $tam }
New-Item -ItemType Directory $tam | Out-Null
try {
    foreach ($tep in $tepChay) { Copy-Item (Join-Path $phat $tep) $tam }
    # Văn bản đọc trước: xuống dòng kiểu Windows, UTF-8 có BOM cho Notepad cũ.
    $doc = [IO.File]::ReadAllText((Join-Path $PSScriptRoot "DOC_TRUOC.txt")) -replace "`r?`n", "`r`n"
    [IO.File]::WriteAllText((Join-Path $tam "DOC_TRUOC.txt"), $doc, (New-Object Text.UTF8Encoding $true))
    Push-Location $goc
    try { python (Join-Path $PSScriptRoot "giay_phep.py") (Join-Path $tam "GIAY_PHEP_BEN_THU_BA.txt") | Out-Null }
    finally { Pop-Location }
    if ($LASTEXITCODE -ne 0) { throw "Không sinh được GIAY_PHEP_BEN_THU_BA.txt" }

    # Chỉ đúng các tệp đã định; không bao giờ có .tim, chỉ mục hay dữ liệu thử.
    foreach ($tep in Get-ChildItem $tam) {
        if ($tepGoi -notcontains $tep.Name) { throw "Tệp lạ trong thư mục gói: $($tep.Name)" }
    }
    foreach ($tep in $tepChay) { Test-TepChay (Join-Path $tam $tep) }

    if (Test-Path $zip) { Remove-Item -Force $zip }
    Compress-Archive -Path ($tepZip | ForEach-Object { Join-Path $tam $_ }) -DestinationPath $zip -CompressionLevel Optimal

    if (Test-Path $cai) { Remove-Item -Force $cai }
    $ra = & (Join-Path $phat "ghep_goi.exe") (Join-Path $phat "bo_cai.exe") $cai @($tepGoi | ForEach-Object { Join-Path $tam $_ })
    if ($LASTEXITCODE -ne 0) { throw "Không dựng được bộ cài" }
    $ra | Where-Object { $_ -notmatch '^tep=' }
    # Danh sách tệp trong gói (ghep_goi đọc lại gói vừa dựng và in ra).
    $trongGoi = @($ra | Where-Object { $_ -match '^tep=' } | ForEach-Object { ($_ -replace '^tep=', '') -replace ' byte=.*$', '' })
    if (Compare-Object $trongGoi $tepGoi) { throw "Danh sách tệp trong gói sai: $($trongGoi -join ', ')" }
    "Trong gói: " + ($ra | Where-Object { $_ -match '^tep=' } | ForEach-Object { $_ -replace '^tep=', '' }) -join '; '

    # Bộ cài: phiên bản, biểu tượng, manifest hỏi quyền quản trị.
    $tt = [Diagnostics.FileVersionInfo]::GetVersionInfo($cai)
    if ($tt.FileVersion -ne "1.6.0") { throw "Bộ cài: phiên bản '$($tt.FileVersion)' khác 1.6.0" }
    if (-not [Drawing.Icon]::ExtractAssociatedIcon($cai)) { throw "Bộ cài: không có biểu tượng" }
    $chu = [Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes($cai))
    if ($chu.IndexOf('level="requireAdministrator"') -lt 0) { throw "Bộ cài: thiếu manifest requireAdministrator" }
    "Bộ cài: phiên bản $($tt.FileVersion), có biểu tượng, manifest requireAdministrator"

    # Bản zip: đúng ba tệp.
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $z = [IO.Compression.ZipFile]::OpenRead($zip)
    try { $trongZip = @($z.Entries | ForEach-Object { $_.FullName }) } finally { $z.Dispose() }
    if (Compare-Object $trongZip $tepZip) { throw "Danh sách tệp trong zip sai: $($trongZip -join ', ')" }
    "Trong zip: " + ($trongZip -join ', ')
}
finally {
    Remove-Item -Recurse -Force $tam
}
Get-Item $cai, $zip | Select-Object Name, Length
