# Data and system changes

[← README](../../README.md#english) · [Docs index](../README.md#english)

## Data the app writes

**The app (normal rights)** writes only to your own account folder `%LOCALAPPDATA%\QuanLyTep\`: thumbnail cache (`xem_truoc.sqlite`), whole-PC search index (`chi_muc`), undo journal (`nhat_ky`), saved tabs (`phien`), settings (`cai_dat.txt`), per-folder views (`xem_thu_muc.txt`) and typed addresses (`dia_chi_da_go.txt`). To keep the data elsewhere: `quanlytep.exe --du-lieu "D:\QuanLyTepData"`. The app writes to the registry (HKCU only) only when you turn on *Open folders with AI File Manager*.

**Fast index (installer only)**:

- `quanlytep_chimuc.exe` runs in the background through the scheduled task "QuanLyTep ChiMuc" whenever the installing account signs in, with highest privileges, so there is no UAC prompt. No window, no network.
- It **only reads file names** on drive C: (the MFT and the USN journal), never file contents, and answers the search box through a named pipe that only your account can open and that only accepts queries (nothing can be written through it).
- Its data lives in `C:\ProgramData\QuanLyTep\ChiMuc\` (writable only by administrators and SYSTEM, read-only for you): `chi_muc_C.bin` (file names of C:), `moc_C.txt`, `nhat_ky.txt` (counters and timings only, no file names).
- When the fast index answers, the C: part of a search is almost instant and shows only items you are allowed to see. If it is missing, still building or stopped, search silently falls back to the normal index. Its status is shown in the status bar and in the drive picker (gear icon in the "This PC" search box).
- Check it from a normal command prompt: `"C:\Program Files\QuanLyTep\quanlytep_chimuc_kiem.exe" trang-thai`

## Open folders with AI File Manager instead of File Explorer

Off by default. Turn it on in the installer, or in the app: Settings › General › Open folders with AI File Manager. No administrator rights needed, applies immediately, only for your account, installed copies only.

When it is on:

- Double-clicking a folder or drive (on the desktop, in File Explorer) and other apps' "open folder" requests open in AI File Manager. If it is already running, it goes to the tab that already shows the folder, or adds a new tab.
- Win+E is set too, but Windows 11 build 26200 and later ignores this setting for Win+E, so Win+E may still open File Explorer.
- Apps that call `explorer.exe` directly ("Show in folder", "Open with File Explorer"): while AI File Manager is running, it notices the File Explorer window just opened, opens that folder here with the file selected, and closes the other window (File Explorer may flash for a moment). It only listens to Windows' window events; nothing is injected into other programs. Has its own switch in Settings › General.
- Not changed: File Explorer windows you open yourself (Win+E, the taskbar); virtual folders (Recycle Bin, Control Panel); apps that call `explorer.exe` directly while AI File Manager is not running.
- You can still open File Explorer: in File Explorer right-click a folder › *Open in new window*, or click the File Explorer icon on the taskbar.

Only `HKCU\Software\Classes` (Directory, Drive and the Win+E key) is written. Previous values are backed up first (`HKCU\Software\QuanLyTep`, value `MoThuMucSaoLuu`) and restored exactly when you turn the option off or uninstall. If the app cannot start when you double-click a folder, it opens that folder in File Explorer instead.

Remaining risk: if the install folder is deleted by hand (not uninstalled), double-clicking folders reports "program not found". Fix, in order: (1) reinstall, then turn the option off or uninstall properly; (2) or restore by hand — Win+R, `cmd`, Enter, then run:

```
reg delete "HKCU\Software\Classes\Directory\shell\open" /f
reg delete "HKCU\Software\Classes\Directory\shell" /ve /f
reg delete "HKCU\Software\Classes\Drive\shell\open" /f
reg delete "HKCU\Software\Classes\Drive\shell" /ve /f
reg delete "HKCU\Software\Classes\CLSID\{52205fd8-5dfb-447d-801a-d0b52f2e83e1}" /f
```

Ignore lines that say "unable to find". No administrator rights or restart needed. (If another program such as Files or Total Commander had set these keys before, reinstall that program.)
