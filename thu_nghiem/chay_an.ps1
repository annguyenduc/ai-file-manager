# Runs a program on a hidden desktop (CreateDesktop) and waits for it to exit: UI tests
# with --tu-chup / --kich-ban never touch the user's screen, mouse or keyboard.
# Chạy một chương trình trên desktop ẩn (CreateDesktop) và chờ nó thoát: thử giao diện
# bằng --tu-chup / --kich-ban không đụng màn hình, chuột, bàn phím của người dùng.
#
#   pwsh -File chay_an.ps1 <exe> <tham số...>
param(
    [Parameter(Mandatory = $true, Position = 0)] [string] $Exe,
    [Parameter(ValueFromRemainingArguments = $true)] [string[]] $ThamSo,
    [int] $ChoGiay = 60
)

Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class DesktopAn {
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    struct STARTUPINFO { public int cb; public string lpReserved; public string lpDesktop; public string lpTitle;
        public int dwX, dwY, dwXSize, dwYSize, dwXCountChars, dwYCountChars, dwFillAttribute, dwFlags;
        public short wShowWindow, cbReserved2; public IntPtr lpReserved2, hStdInput, hStdOutput, hStdError; }
    [StructLayout(LayoutKind.Sequential)]
    struct PROCESS_INFORMATION { public IntPtr hProcess, hThread; public int dwProcessId, dwThreadId; }
    [DllImport("user32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    static extern IntPtr CreateDesktopW(string name, IntPtr dev, IntPtr mode, int flags, uint access, IntPtr sa);
    [DllImport("user32.dll")] static extern bool CloseDesktop(IntPtr h);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    static extern bool CreateProcessW(string app, string cmd, IntPtr pa, IntPtr ta, bool inherit, uint flags,
        IntPtr env, string dir, ref STARTUPINFO si, out PROCESS_INFORMATION pi);
    [DllImport("kernel32.dll")] static extern uint WaitForSingleObject(IntPtr h, uint ms);
    [DllImport("kernel32.dll")] static extern bool GetExitCodeProcess(IntPtr h, out uint code);
    [DllImport("kernel32.dll")] static extern bool TerminateProcess(IntPtr h, uint code);
    [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr h);
    public static int Run(string cmd, string dir, int seconds) {
        string name = "QuanLyTepThu_" + Guid.NewGuid().ToString("N").Substring(0, 8);
        IntPtr desk = CreateDesktopW(name, IntPtr.Zero, IntPtr.Zero, 0, 0x10000000u, IntPtr.Zero);
        if (desk == IntPtr.Zero) return -2;
        try {
            var si = new STARTUPINFO(); si.cb = Marshal.SizeOf(si); si.lpDesktop = name;
            PROCESS_INFORMATION pi;
            if (!CreateProcessW(null, cmd, IntPtr.Zero, IntPtr.Zero, false, 0, IntPtr.Zero, dir, ref si, out pi)) return -3;
            uint w = WaitForSingleObject(pi.hProcess, (uint)(seconds * 1000));
            uint code = 0;
            if (w != 0) { TerminateProcess(pi.hProcess, 99); code = 0xFFFF; } else GetExitCodeProcess(pi.hProcess, out code);
            CloseHandle(pi.hThread); CloseHandle(pi.hProcess);
            return (int)code;
        } finally { CloseDesktop(desk); }
    }
}
'@

function Format-ThamSo([string] $s) {
    if ($s -match '[\s"]') { return '"' + ($s -replace '"', '\"') + '"' }
    return $s
}
$dong = (Format-ThamSo $Exe) + ' ' + (($ThamSo | ForEach-Object { Format-ThamSo $_ }) -join ' ')
$ma = [DesktopAn]::Run($dong, (Get-Location).Path, $ChoGiay)
Write-Output "ma_thoat=$ma"
exit 0
