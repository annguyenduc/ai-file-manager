# Install, run and uninstall

[← README](../../README.md#english) · [Docs index](../README.md#english)

> In Windows (Start menu, Installed apps) the app is listed under its Vietnamese name **Quản lý tệp**; the program file is `quanlytep.exe`.

## Download and install

Get the files from the [Releases page](https://github.com/gabeohp91/ai-file-manager/releases/latest). Choose one. (In Windows — Start menu, Installed apps, file properties — the app is listed under its Vietnamese name **Quản lý tệp**; the program files keep the short name `quanlytep`.)

### a) Installer `AIFileManager-1.6.0-setup.exe` (recommended)

Double-click it. Windows asks for administrator permission (UAC) once. The wizard pages:

1. Welcome (close AI File Manager if it is open).
2. License — tick to accept.
3. Install location — default `C:\Program Files\QuanLyTep`. Another folder must be new or empty; the installer locks it so only administrators can write to it.
4. Components and options:
   - Fast index (on by default, see [Data the app writes](data.md#data-the-app-writes));
   - Start menu shortcut (on, for all accounts);
   - Desktop shortcut (off);
   - Open folders with AI File Manager instead of File Explorer (off, see [Data and system changes](data.md#open-folders-with-ai-file-manager-instead-of-file-explorer));
   - Launch the app after installing.
5. Ready — a summary of your choices. Click Install.
6. Installing — progress bar. Cancel rolls back everything done so far.
7. Finished — "Open AI File Manager" and "View guide".

Enter is the main button (Next / Install), Esc cancels.

The installer puts in place `quanlytep.exe` (the app), `quanlytep_chimuc.exe` (fast index), `quanlytep_chimuc_kiem.exe` (index check tool), `go_cai_dat.exe` (uninstaller / maintenance), the guide and licenses, and adds an entry under Windows Settings › Apps › Installed apps. An older per-user copy in `%LOCALAPPDATA%\Programs\QuanLyTep` is removed automatically; personal settings are kept.

**Maintenance**: run the setup file again, or Windows Settings › Apps › Quản lý tệp › Modify. Three choices: *Modify* (add / remove components, no files copied), *Repair / Update* (copy the program files again from the running setup file, keeping settings, index and data), *Uninstall*. If AI File Manager is running, the installer asks you to close it first.

**Silent install** (from an administrator command prompt):

```
AIFileManager-1.6.0-setup.exe /S
```

Extra flags (flag names are Vietnamese):

| Flag | Meaning |
|---|---|
| `--thu-muc="E:\Apps\QuanLyTep"` | another install folder |
| `--khong-chi-muc` / `--chi-muc` | without / with the fast index |
| `--khong-loi-tat-start` / `--loi-tat-start` | Start menu shortcut off / on |
| `--loi-tat-desktop` / `--khong-loi-tat-desktop` | desktop shortcut on / off |
| `--mo-thu-muc-mac-dinh` / `--tat-mo-thu-muc` | open folders with AI File Manager on / off |
| `--khong-mo` | do not launch after installing |
| `--sua` | modify the installed copy (with `/S`: no questions) |
| `--go` | uninstall (with `/S`: no questions) |
| `--cho <seconds>` | wait for a running app to close (default 30) |
| `--thu-khong-ghi` | dry run: print the steps, write nothing |
| `--help` | all flags |

Component flags left out mean: defaults for a new install, unchanged for repair / modify. Exit codes: 0 done, 1 error, 2 bad arguments, 3 corrupt setup file, 5 AI File Manager is running.

> **SmartScreen warning**: the files are not code-signed, so Windows may show "Windows protected your PC". Click *More info* → *Run anyway*. Browsers may also say the file "is not commonly downloaded". Only run files downloaded from this repository's Releases page.

### b) Portable zip `AIFileManager-1.6.0-win64.zip`

Extract it into its own folder (for example `D:\QuanLyTep`) and double-click `quanlytep.exe`. Nothing is written to the registry. The zip copy has no fast index and cannot take over opening folders.

## Running

- Windows 10 or 11, 64-bit. No Visual C++ Redistributable needed (the C runtime is linked statically).
- Open a folder: `quanlytep.exe --thu-muc "D:\Projects"`
- Split view: `quanlytep.exe --thu-muc "D:\A" --chia-doi --thu-muc-phai "D:\B"`
- All options: `quanlytep.exe --help`
- Running `quanlytep.exe "D:\Projects"` while a window is open goes to the tab that already shows that folder, or opens it as a new tab (like a browser). To get a separate window every time: Settings › General › Open new folders in › New window.

## Uninstall

**Installed copy**: Windows Settings › Apps › Installed apps › Quản lý tệp › Uninstall, or *Uninstall* on the maintenance page. Windows asks UAC once. The page has two options:

- *Keep personal settings* (ticked by default) — untick to also delete `%LOCALAPPDATA%\QuanLyTep\` (settings, tabs, undo journal, thumbnails).
- *Keep the built index* (not ticked) — tick to keep `C:\ProgramData\QuanLyTep\` so a reinstall does not rebuild the index from scratch.

The uninstaller stops the fast index, removes the "QuanLyTep ChiMuc" task, the install folder, shortcuts and uninstall entry, and restores how folders open (if you had turned that on).

Silent uninstall (administrator command prompt): `"C:\Program Files\QuanLyTep\go_cai_dat.exe" --go /S` — add `--xoa-du-lieu` to delete personal settings, `--giu-chi-muc` to keep the index.

**Zip copy**: close the app, delete the folder containing `quanlytep.exe`, delete `%LOCALAPPDATA%\QuanLyTep\` (paste it into the address bar to open it).
