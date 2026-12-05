# Bộ mẫu tự dựng để thử agent lớn (chạy bằng PowerShell 7, quyền thường).
# Tên tệp đều tự đặt, không lấy từ máy. Tệp có kích thước là tệp thưa.
# Mặc định dựng ở thu_nghiem\agent_thu\; chạy lại thì dựng lại từ đầu.
#   .\tao_du_lieu_agent.ps1                 dựng ở agent_thu
#   .\tao_du_lieu_agent.ps1 -Dich <thư mục>  dựng ở chỗ khác (thư mục phải chưa có hoặc rỗng)
param([string]$Dich = (Join-Path $PSScriptRoot 'agent_thu'))

$ErrorActionPreference = 'Stop'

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

if (Test-Path -LiteralPath $Dich) { Remove-Item -LiteralPath $Dich -Recurse -Force -Confirm:$false }
New-Item -ItemType Directory -Path $Dich | Out-Null
$KB = 1024; $MB = 1024 * 1024
$d = $Dich

# Báo cáo tiến độ (ba cách viết tên) và một báo cáo khác loại (không được gom).
New-TepGia (Join-Path $d 'Báo cáo tiến độ tháng 9.docx') ([long](1.8 * $MB)) '30/09/2026 17:48'
New-TepGia (Join-Path $d 'bao cao tien do T10.docx') ([long](2.1 * $MB)) '31/10/2026 18:02'
New-TepGia (Join-Path $d 'BC tiến độ tháng 11.docx') ([long](2.4 * $MB)) '30/11/2026 17:30'
New-TepGia (Join-Path $d 'Báo cáo tài chính quý 3.xlsx') (380 * $KB) '05/10/2026 09:15'
# Bản vẽ: đổi tên theo mẫu "YYYY-MM tên" dựa vào ngày sửa.
New-TepGia (Join-Path $d 'Mặt bằng tầng 1.dwg') ([long](5.6 * $MB)) '25/11/2026 10:03'
New-TepGia (Join-Path $d 'Mặt cắt A-A.dwg') ([long](4.2 * $MB)) '14/10/2026 15:20'
New-TepGia (Join-Path $d 'Chi tiết cầu thang.dwg') ([long](3.1 * $MB)) '03/09/2026 08:45'
# Bản trùng: cùng cỡ, tên có "(1)" hay "- Copy". Hai ảnh khác cỡ thì không trùng.
New-TepGia (Join-Path $d 'Hợp đồng thi công.pdf') (920 * $KB) '18/08/2026 09:12'
New-TepGia (Join-Path $d 'Hợp đồng thi công (1).pdf') (920 * $KB) '18/08/2026 09:14'
New-TepGia (Join-Path $d 'Biên bản nghiệm thu.pdf') (640 * $KB) '12/11/2026 15:10'
New-TepGia (Join-Path $d 'Biên bản nghiệm thu - Copy.pdf') (640 * $KB) '12/11/2026 15:11'
New-TepGia (Join-Path $d 'Ảnh hiện trường 01.jpg') ([long](3.2 * $MB)) '18/11/2026 08:30'
New-TepGia (Join-Path $d 'Ảnh hiện trường 02.jpg') ([long](3.4 * $MB)) '18/11/2026 08:31'
New-TepGia (Join-Path $d 'Khối lượng tổng hợp.xlsx') (412 * $KB) '29/11/2026 11:26'
New-TepGia (Join-Path $d 'ghi chu.txt') (2 * $KB) '01/12/2026 07:55'
# Thư mục tạo sau cùng để ngày sửa không đổi.
New-ThuMucGia (Join-Path $d '02_Bản vẽ') '28/11/2026 16:40'
New-ThuMucGia (Join-Path $d '04_Báo cáo') '01/12/2026 17:22'

Write-Output "Đã dựng $((Get-ChildItem -LiteralPath $d).Count) mục ở $(Split-Path $d -Leaf)."
