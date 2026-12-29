# Builds the release binaries without this PC's folders inside them: panic messages carry source
# paths, which would show the Windows user name in the published files. Then packs them.
# Dựng bản phát hành không chứa thư mục của máy này: thông báo panic mang đường dẫn mã nguồn, làm lộ
# tên người dùng Windows trong tệp công khai. Sau đó đóng gói.
# pwsh -File dong_goi\dung_phat_hanh.ps1
$ErrorActionPreference = "Stop"
$goc = Split-Path -Parent $PSScriptRoot
$nha = $env:USERPROFILE
$cargo = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $nha ".cargo" }
# Later entries win, so the longer folders come last.
# Mục sau thắng mục trước, nên thư mục dài hơn đứng sau.
$doi = @("$nha=home", "$cargo=cargo", "$cargo\registry\src=crates", "${goc}=src")
$co = ($doi | ForEach-Object { "'--remap-path-prefix=$_'" }) -join ", "
New-Item -ItemType Directory -Force (Join-Path $goc "target") | Out-Null
$tep = Join-Path $goc "target\phat_hanh.toml"
[IO.File]::WriteAllText($tep, "[target.x86_64-pc-windows-msvc]`nrustflags = [$co]`n")
Push-Location $goc
try {
    cargo build --release --workspace --config $tep
    if ($LASTEXITCODE -ne 0) { throw "cargo build lỗi" }
} finally { Pop-Location }
& (Join-Path $PSScriptRoot "dong_goi.ps1")
