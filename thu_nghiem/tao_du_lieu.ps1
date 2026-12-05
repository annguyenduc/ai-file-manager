# Tạo dữ liệu giả để chụp hình và đo (chạy bằng PowerShell 7, quyền thường).
# Mọi thứ nằm trong thư mục chứa tệp lệnh này; chạy lại thì dựng lại từ đầu.
#   du_an_2026\  12 mục, tên giống bản thiết kế cửa sổ chính
#   tai_ve\      9 mục, tên giống bản thiết kế chia đôi
#   nam_nghin\   5000 tệp rỗng
# Tệp có kích thước là tệp thưa (sparse): hiện đúng số byte nhưng không chiếm đĩa.

$ErrorActionPreference = 'Stop'
$goc = $PSScriptRoot

function New-TepGia([string]$duong, [long]$byte, [string]$ngay) {
    [IO.File]::WriteAllBytes($duong, [byte[]]@())
    if ($byte -gt 0) {
        fsutil sparse setflag $duong | Out-Null
        $tep = [IO.File]::Open($duong, 'Open', 'Write')
        try { $tep.SetLength($byte) } finally { $tep.Dispose() }
    }
    (Get-Item -LiteralPath $duong).LastWriteTime = [datetime]::ParseExact($ngay, 'dd/MM/yyyy HH:mm', $null)
}

function New-ThuMucGia([string]$duong, [string]$ngay) {
    New-Item -ItemType Directory -Path $duong | Out-Null
    (Get-Item -LiteralPath $duong).LastWriteTime = [datetime]::ParseExact($ngay, 'dd/MM/yyyy HH:mm', $null)
}

foreach ($ten in 'du_an_2026', 'tai_ve', 'nam_nghin') {
    $duong = Join-Path $goc $ten
    if (Test-Path -LiteralPath $duong) { Remove-Item -LiteralPath $duong -Recurse -Force -Confirm:$false }
    New-Item -ItemType Directory -Path $duong | Out-Null
}

$KB = 1024; $MB = 1024 * 1024

# --- du_an_2026: như Main.dc.html ---
$da = Join-Path $goc 'du_an_2026'
New-TepGia (Join-Path $da 'BAO CAO TIEN DO t9-final.docx') ([long](1.8 * $MB)) '30/09/2026 17:48'
New-TepGia (Join-Path $da 'bao_cao_tien_do_T10 (1).docx') ([long](2.1 * $MB)) '31/10/2026 18:02'
New-TepGia (Join-Path $da 'Bao cao tien do T11.docx') ([long](2.4 * $MB)) '30/11/2026 17:30'
New-TepGia (Join-Path $da 'Biên bản nghiệm thu 12-11.pdf') (640 * $KB) '12/11/2026 15:10'
New-TepGia (Join-Path $da 'Khối lượng tổng hợp.xlsx') (412 * $KB) '29/11/2026 11:26'
New-TepGia (Join-Path $da 'Mặt bằng tầng 1.dwg') ([long](5.6 * $MB)) '25/11/2026 10:03'
New-TepGia (Join-Path $da 'Mặt bằng tầng 2.dwg') ([long](5.9 * $MB)) '26/11/2026 14:51'
New-TepGia (Join-Path $da 'IMG_20261118_083012.jpg') ([long](3.2 * $MB)) '18/11/2026 08:30'
# Thư mục tạo sau cùng để ngày sửa không bị việc tạo tệp bên trong làm đổi.
New-ThuMucGia (Join-Path $da '01_Hợp đồng') '18/11/2026 09:12'
New-ThuMucGia (Join-Path $da '02_Bản vẽ') '28/11/2026 16:40'
New-ThuMucGia (Join-Path $da '03_Ảnh hiện trường') '30/11/2026 08:05'
New-ThuMucGia (Join-Path $da '04_Báo cáo') '01/12/2026 17:22'

# --- tai_ve: như Split.dc.html ---
$tv = Join-Path $goc 'tai_ve'
New-TepGia (Join-Path $tv 'Bao cao tien do T11.docx') ([long](2.4 * $MB)) '30/11/2026 17:30'
New-TepGia (Join-Path $tv 'Biên bản nghiệm thu 12-11.pdf') (640 * $KB) '12/11/2026 15:10'
New-TepGia (Join-Path $tv 'Mặt bằng tầng 2.dwg') ([long](5.9 * $MB)) '26/11/2026 14:51'
New-TepGia (Join-Path $tv 'Catalogue vật liệu.pdf') ([long](18.3 * $MB)) '20/11/2026 09:00'
New-TepGia (Join-Path $tv 'Hoá đơn tháng 11.pdf') (212 * $KB) '28/11/2026 10:15'
New-TepGia (Join-Path $tv 'IMG_20261118_083012.jpg') ([long](3.2 * $MB)) '18/11/2026 08:30'
New-TepGia (Join-Path $tv 'IMG_20261118_083145.jpg') ([long](3.4 * $MB)) '18/11/2026 08:31'
New-TepGia (Join-Path $tv 'Setup_phan_mem.exe') ([long](96.5 * $MB)) '15/11/2026 14:00'
New-TepGia (Join-Path $tv 'Thư mời họp.docx') (48 * $KB) '27/11/2026 16:45'

# --- nam_nghin: 5000 tệp rỗng, tên có dấu, đủ các nhóm loại ---
$nn = Join-Path $goc 'nam_nghin'
$duoi = 'docx', 'xlsx', 'pdf', 'jpg', 'dwg', 'txt'
$rong = [byte[]]@()
for ($i = 1; $i -le 5000; $i++) {
    $ten = 'Hồ sơ {0:D4}.{1}' -f $i, $duoi[$i % $duoi.Count]
    [IO.File]::WriteAllBytes((Join-Path $nn $ten), $rong)
}

'du_an_2026: {0} mục; tai_ve: {1} mục; nam_nghin: {2} mục' -f `
    (Get-ChildItem -LiteralPath $da).Count, (Get-ChildItem -LiteralPath $tv).Count, (Get-ChildItem -LiteralPath $nn).Count
