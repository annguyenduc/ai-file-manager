# AI File Manager

*Fast Windows file manager with a built-in AI agent panel · Trình quản lý tệp Windows có khung AI Agent (tên tiếng Việt: **Quản lý tệp**)*

**English** · [Tiếng Việt](#tiếng-việt)

A fast, tabbed file manager for Windows 10/11, written in Rust with a [Slint](https://slint.dev) user interface. It keeps the familiar File Explorer layout and adds tabs, a split view, instant whole-PC search (MFT index), persistent undo/redo and an Agent panel that runs Claude Code or Antigravity CLI right inside the folder you are looking at.

> Version **1.0.0** · Windows 10/11 64-bit · MIT License · UI built with Slint (Royalty-free license)

[![Made with Slint](https://raw.githubusercontent.com/slint-ui/slint/master/logo/MadeWithSlint-logo-whitebg.png)](https://slint.dev)

## Contents

1. [Features](#features)
2. [Download and install](#download-and-install)
3. [Running](#running)
4. [Data the app writes](#data-the-app-writes)
5. [Open folders with AI File Manager instead of File Explorer](#open-folders-with-ai-file-manager-instead-of-file-explorer)
6. [Uninstall](#uninstall)
7. [Everyday use](#everyday-use)
8. [Keyboard shortcuts](#keyboard-shortcuts)
9. [Agent panel (Claude Code / Antigravity CLI)](#agent-panel-claude-code--antigravity-cli)
10. [Not in this version](#not-in-this-version)
11. [Build from source](#build-from-source)
12. [Source layout](#source-layout)
13. [License](#license)

## Features

- **File Explorer layout**: Home (Quick access + Recent), This PC, navigation pane, breadcrumb address bar, command bar, details pane.
- **Tabs and split view**: Ctrl+T / Ctrl+W, middle-click to open in a background tab, drag tabs to reorder, two panes side by side; tabs come back when you reopen the app.
- **7 view modes**: Details, Compact details, Large / Medium / Small icons, List, Tiles; grouping, column choice and order, layout remembered per folder.
- **Instant search**: in the current folder and all subfolders, or across the whole PC. On installed copies a background service reads the NTFS MFT and USN journal of drive C:, so whole-PC results appear almost instantly.
- **Search syntax**: `ext:`, `kind:`, `size:`, `date:`, `name:"…"`; typing without Vietnamese accents still matches accented names.
- **One right-click menu**: the commands of the app, of Windows and of other apps (Send to, WinRAR, 7-Zip, Notepad++…) in a single menu in the app's theme, without duplicates.
- **Preview pane**: pages of Word, Excel, PowerPoint and PDF files, text and code, contents of zip files and folders.
- **OLE drag and drop** to and from other apps, right-drag menu, hover over a tab to switch to it.
- **Fast copy of many small files**: on SSD drives, folders with many files are copied and deleted several files at a time; spinning and unknown drives stay one at a time.
- **Undo / redo with a journal on disk**: delete, move, copy, rename, new folder, ZIP compress / extract — still undoable after restarting the app.
- **Name-conflict dialog** like File Explorer (replace / skip / choose per file).
- **Agent panel**: a terminal-like panel connected to the real `claude` or `agy` CLI, with three permission levels.
- **Bilingual UI**: English and Vietnamese. Follows the Windows display language by default; change it in Settings.
- **Installer wizard** with maintenance (modify / repair / uninstall) and a silent mode.

## Download and install

Get the files from the [Releases page](../../releases/latest). Choose one. (In Windows — Start menu, Installed apps, file properties — the app is listed under its Vietnamese name **Quản lý tệp**; the program files keep the short name `quanlytep`.)

### a) Installer `AIFileManager-1.0.0-setup.exe` (recommended)

Double-click it. Windows asks for administrator permission (UAC) once. The wizard pages:

1. Welcome (close AI File Manager if it is open).
2. License — tick to accept.
3. Install location — default `C:\Program Files\QuanLyTep`. Another folder must be new or empty; the installer locks it so only administrators can write to it.
4. Components and options:
   - Fast index (on by default, see [Data the app writes](#data-the-app-writes));
   - Start menu shortcut (on, for all accounts);
   - Desktop shortcut (off);
   - Open folders with AI File Manager instead of File Explorer (off, see below);
   - Launch the app after installing.
5. Ready — a summary of your choices. Click Install.
6. Installing — progress bar. Cancel rolls back everything done so far.
7. Finished — "Open AI File Manager" and "View guide".

Enter is the main button (Next / Install), Esc cancels.

The installer puts in place `quanlytep.exe` (the app), `quanlytep_chimuc.exe` (fast index), `quanlytep_chimuc_kiem.exe` (index check tool), `go_cai_dat.exe` (uninstaller / maintenance), the guide and licenses, and adds an entry under Windows Settings › Apps › Installed apps. An older per-user copy in `%LOCALAPPDATA%\Programs\QuanLyTep` is removed automatically; personal settings are kept.

**Maintenance**: run the setup file again, or Windows Settings › Apps › Quản lý tệp › Modify. Three choices: *Modify* (add / remove components, no files copied), *Repair / Update* (copy the program files again from the running setup file, keeping settings, index and data), *Uninstall*. If AI File Manager is running, the installer asks you to close it first.

**Silent install** (from an administrator command prompt):

```
AIFileManager-1.0.0-setup.exe /S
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

### b) Portable zip `AIFileManager-1.0.0-win64.zip`

Extract it into its own folder (for example `D:\QuanLyTep`) and double-click `quanlytep.exe`. Nothing is written to the registry. The zip copy has no fast index and cannot take over opening folders.

## Running

- Windows 10 or 11, 64-bit. No Visual C++ Redistributable needed (the C runtime is linked statically).
- Open a folder: `quanlytep.exe --thu-muc "D:\Projects"`
- Split view: `quanlytep.exe --thu-muc "D:\A" --chia-doi --thu-muc-phai "D:\B"`
- All options: `quanlytep.exe --help`
- Running `quanlytep.exe "D:\Projects"` while a window is open opens that folder as a new tab in the open window (like a browser). To get a separate window every time: Settings › Window › Open new folders in › New window.

## Data the app writes

**The app (normal rights)** writes only to your own account folder `%LOCALAPPDATA%\QuanLyTep\`: thumbnail cache (`xem_truoc.sqlite`), whole-PC search index (`chi_muc`), undo journal (`nhat_ky`), saved tabs (`phien`), settings (`cai_dat.txt`), per-folder views (`xem_thu_muc.txt`) and typed addresses (`dia_chi_da_go.txt`). To keep the data elsewhere: `quanlytep.exe --du-lieu "D:\QuanLyTepData"`. The app writes to the registry (HKCU only) only when you turn on *Open folders with AI File Manager*.

**Fast index (installer only)**:

- `quanlytep_chimuc.exe` runs in the background through the scheduled task "QuanLyTep ChiMuc" whenever the installing account signs in, with highest privileges, so there is no UAC prompt. No window, no network.
- It **only reads file names** on drive C: (the MFT and the USN journal), never file contents, and answers the search box through a named pipe that only your account can open and that only accepts queries (nothing can be written through it).
- Its data lives in `C:\ProgramData\QuanLyTep\ChiMuc\` (writable only by administrators and SYSTEM, read-only for you): `chi_muc_C.bin` (file names of C:), `moc_C.txt`, `nhat_ky.txt` (counters and timings only, no file names).
- When the fast index answers, the C: part of a search is almost instant and shows only items you are allowed to see. If it is missing, still building or stopped, search silently falls back to the normal index. Its status is shown in the status bar and in the drive picker (gear icon in the "This PC" search box).
- Check it from a normal command prompt: `"C:\Program Files\QuanLyTep\quanlytep_chimuc_kiem.exe" trang-thai`

## Open folders with AI File Manager instead of File Explorer

Off by default. Turn it on in the installer, or in the app: Settings › Window › Open folders with AI File Manager. No administrator rights needed, applies immediately, only for your account, installed copies only.

When it is on:

- Double-clicking a folder or drive (on the desktop, in File Explorer) and other apps' "open folder" requests open in AI File Manager, as a new tab if it is already running.
- Win+E is set too, but Windows 11 build 26200 and later ignores this setting for Win+E, so Win+E may still open File Explorer.
- Not changed: a browser's "Show in folder" and apps that call `explorer.exe` directly; virtual folders (Recycle Bin, Control Panel) still open in File Explorer.
- You can still open File Explorer: in File Explorer right-click a folder › *Open in new window*, or Win+R, type `explorer C:\`, Enter.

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

## Uninstall

**Installed copy**: Windows Settings › Apps › Installed apps › Quản lý tệp › Uninstall, or *Uninstall* on the maintenance page. Windows asks UAC once. The page has two options:

- *Keep personal settings* (ticked by default) — untick to also delete `%LOCALAPPDATA%\QuanLyTep\` (settings, tabs, undo journal, thumbnails).
- *Keep the built index* (not ticked) — tick to keep `C:\ProgramData\QuanLyTep\` so a reinstall does not rebuild the index from scratch.

The uninstaller stops the fast index, removes the "QuanLyTep ChiMuc" task, the install folder, shortcuts and uninstall entry, and restores how folders open (if you had turned that on).

Silent uninstall (administrator command prompt): `"C:\Program Files\QuanLyTep\go_cai_dat.exe" --go /S` — add `--xoa-du-lieu` to delete personal settings, `--giu-chi-muc` to keep the index.

**Zip copy**: close the app, delete the folder containing `quanlytep.exe`, delete `%LOCALAPPDATA%\QuanLyTep\` (paste it into the address bar to open it).

## Everyday use

**Navigation pane** — drag an item of the Quick access group to reorder it; right-click to go back to the default order.

**Home and This PC** — Home shows Windows Quick access (pinned and frequent folders, synced with File Explorer; pin / unpin with right-click) and Recent files. This PC shows *Devices and drives* (each drive with its Windows icon, a usage bar and "x GB free of y GB") and, when there are any, *Network locations*; the known folders are on Home and in the navigation pane, as in Windows 11. Both pages and the navigation pane use the same icons File Explorer shows. Choose the start page in Settings › Window › Open the app at.

**Search** — Ctrl+F, Ctrl+E or F3. The pill on the left of the box switches between *Folder* (the current folder and all its subfolders) and *This PC* (by name on the selected drives — gear icon in the box). Esc clears the box and returns to the folder. The funnel button has three columns — Type, Date modified, Size; clicking one writes the condition into the box. You can also type conditions yourself, separated by spaces:

| Syntax | Meaning |
|---|---|
| `ext:pdf` or `*.pdf` | by extension |
| `kind:anh` | by kind: `thu_muc` folder, `tai_lieu` document, `anh` image, `nhac` music, `video`, `nen` archive, `chuong_trinh` program |
| `size:>10MB` or `size:lon` | by size: `rong` empty, `rat_nho` tiny, `nho` small, `vua` medium, `lon` large, `rat_lon` huge, `khong_lo` gigantic |
| `date:hom_nay` or `date:>2026-01-01` | by date: `hom_nay` today, `hom_qua` yesterday, `tuan_nay` this week, `thang_nay` this month, `nam_nay` this year… |
| `name:"site plan"` or `"site plan"` | exact phrase, in order |

Lower-case text ignores Vietnamese accents: `ban ve` finds `Bản vẽ`.

**Right-click** — one menu for everything. The top row has Cut, Copy, Rename, Copy path, Share and Delete; below it, in groups: open (Open with, Edit, Print, new tab, new window, Terminal), compress (ZIP, WinRAR, 7-Zip), other apps (Notepad++, PDF24…), Windows (Send to, Create shortcut, Give access to, Restore previous versions…) and Properties. Cut, copy, paste, rename and delete go through the app, so they can be undone. Hold Shift for the extra Windows commands. The first menu after a while may gain a few rows a moment later: some apps answer Windows late. The Menu key or Shift+F10 opens it for the selection; Alt+Enter opens Properties. Right-click a tab for New tab, Duplicate tab, Close tab, Close tabs to the right, Close other tabs.

**Preview pane** — Word, Excel, PowerPoint and PDF show their pages; turn them with ‹ › or the mouse wheel. Text and code files show their beginning, zip files and folders list what is inside. Word page breaks can differ slightly from Word; charts and EMF / WMF pictures are not drawn.

**Drag and drop** — into folders, onto the other pane, onto shortcuts and drives in the navigation pane, or into other apps (and back). Same drive moves, different drive copies; hold Ctrl to copy, Shift to move, Alt to create a shortcut. Right-drag asks Copy / Move / Create shortcut / Cancel. Hold a dragged item over a tab for about half a second to switch to that tab.

**Undo / redo** — Ctrl+Z undoes the last action (press again to go further back); Ctrl+Y (or Ctrl+Shift+Z) redoes. Also in the "…" menu of the command bar. A new action clears redo. The journal is saved, so undo still works after restarting the app.

**Name conflicts when pasting, dropping or moving to the other pane** — like File Explorer: "Replace the files in the destination", "Skip these files" or "Let me decide for each file" (two-column list; tick both and the incoming copy gets " (2)"). Folders with the same name are merged. Replaced files go to the Recycle Bin first, so this can be undone; on drives without a Recycle Bin (USB, network) only Skip or Keep both are offered. New items with a taken name get " (2)".

**ZIP** — select items, "…" › Compress to ZIP file (creates the .zip next to them and starts renaming). Select a .zip, "…" › Extract all (each archive into a new folder of the same name next to it). Both can be undone.

**Folder options** — the switches of File Explorer's Folder Options live in Settings, in the group they belong to; the search box of Settings finds them by name. *General*: single-click to open an item (Ctrl / Shift still select), show the status bar. *Appearance*: full path in the tab title. *Files and folders*: hide protected operating system files, colour the names of compressed or encrypted NTFS files, file-type icon on thumbnails, pop-up description for items (type, size, dates; for folders also their size), preview documents in the preview pane, typing in the list selects the item or goes to the search box. *Navigation pane*: hide empty drives, show drive letters, show This PC, show Network. *Search*: don't use the index for file names, include system folders, always search file names and contents. Settings › Advanced › *Restore default folder options* puts them all back to the Windows defaults. Not carried over because they do not apply here: always show menus, separate process, sharing wizard, sync provider notifications.

**Views** — the View button: Details, Compact details, Large / Medium / Small icons, List, Tiles; Ctrl+Shift+1…8 like File Explorer; Ctrl+mouse wheel changes size. View › Show: item check boxes, file name extensions, hidden items, details pane. Sort › Group by: none, name, date modified, type, size; click a group header to collapse it. In Details, right-click the header to choose and reorder columns, drag header edges to resize, Ctrl+numpad plus fits all columns. Layout, sorting and grouping are remembered per folder.

**Tabs and sessions** — Ctrl+T new tab, Ctrl+W close, Ctrl+Tab / Ctrl+Shift+Tab cycle, Ctrl+1…8 go to tab N, Ctrl+9 last tab; drag tabs to reorder. Middle-click a folder (in any view, the navigation pane or the address bar) to open it in a background tab; middle-click a tab to close it. Tabs, the active tab and split view are restored on restart; change in Settings › Window › On reopen (previous tabs / Home).

**Address bar** — the arrow after each segment lists its subfolders; the first arrow opens Home, known folders, This PC and drives; the "…" segment shows hidden segments. Click empty space, Alt+D, Ctrl+L or F4 to type; suggestions appear (↑ ↓ choose, Tab accepts and keeps typing, Enter goes, Esc cancels). Accepts normal and relative paths, `\\server\share`, `%VARIABLES%` (e.g. `%TEMP%`), `shell:` names (e.g. `shell:Downloads`), file paths (opens the containing folder and selects the file) and the commands `cmd`, `powershell`, `wt` (opened in the current folder).

## Keyboard shortcuts

Press F1 (or "?" at the top of Settings) for the full list. Most used:

| Keys | Action |
|---|---|
| Ctrl+Shift+N | New folder |
| F2 | Rename (Enter accepts, Esc cancels) |
| Ctrl+X / C / V | Cut / Copy / Paste (clipboard shared with File Explorer) |
| Delete | Move to Recycle Bin |
| Shift+Delete | Delete permanently (asks again; **cannot be undone**) |
| Ctrl+Z / Ctrl+Y | Undo / Redo |
| Ctrl+A | Select all; Ctrl+click / Shift+click add / select a range |
| Ctrl+Shift+C | Copy path |
| Alt+Enter | Properties |
| Alt+Left / Right / Up, Backspace | Back / Forward / Up to parent; Backspace = Back |
| Double-click empty space in the list | Back |
| Tab | Switch pane in split view |
| F5 / F11 | Refresh / Full screen |
| Ctrl+N | New window |

## Agent panel (Claude Code / Antigravity CLI)

The *Agent* section of the right-hand pane is a terminal window connected straight to the real CLI: Claude Code (command `claude`) or Antigravity CLI (command `agy`). Usage counts against your own account.

**First-time setup** — on a PC with neither CLI the panel shows *Set up the Agent* with two buttons, and Settings › Agent has one card per CLI:

1. **Install** opens a PowerShell window that runs the official command, shown on the card first: `irm https://claude.ai/install.ps1 | iex` for Claude Code, `irm https://antigravity.google/cli/install.ps1 | iex` for Antigravity CLI. No administrator rights are needed, and the app notices by itself when the program is there.
2. **Sign in** opens `claude auth login` (finish in the browser; a Claude Pro, Max, Team or Enterprise plan or a Console account is required) or starts `agy`, which signs in with your Google account on its first run.
3. Type your request in the panel.

The card also shows the version, the path, whether Claude Code is signed in, and has *Update*, *Settings file* (the CLI's own `settings.json`, in Notepad) and *Check again*. Nothing is downloaded or run before you press a button.

- The CLI runs in the folder you are viewing, or at the project root when that folder belongs to a project with a brain (below). Moving elsewhere does not move the session; click "Switch (/cd)" to do that. The current conversation is put aside and comes back when you switch back.
- *Conversations (n)* lists what Claude Code and Antigravity CLI did in that folder; pick one to review and continue it. *+ New* starts another. Antigravity IDE conversations are not listed.
- Drop files or folders (from the app or File Explorer) on the panel to attach them, then say what to do. The agent works on the original files; nothing is copied.
- Enter sends, Shift+Enter adds a new line, ↑ / ↓ recall earlier prompts. Esc, Ctrl+C (with no text selected) or the Stop button stops the running turn.
- Settings › Agent: the CLI, the model (Default / Fast / Thorough, or an exact name sent as `--model`), the reasoning effort (`--effort`: low, medium, high, xhigh, max), the permission level at open, and whether a session starts with the app. Everything else stays in the CLI's own settings file, which the app never edits; free-form extra arguments are left out on purpose, because they could bypass the permission levels.

Choosing a CLI runs exactly that CLI, as if typed in a terminal: your settings, MCP servers and skills stay as they are. When Claude Code needs permission (run a command, look outside the working folder…), the panel shows "Allow …?" with three buttons: *Allow*, *Allow for this session* (no more asks for the same kind of action until the session closes; not written to Claude Code's settings) and *Deny*. Claude Code sessions in the panel have the PowerShell tool turned on (`CLAUDE_CODE_USE_POWERSHELL_TOOL=1`) so Windows commands run directly; if you have set that variable yourself, your value is kept.

**Project brain.** The nearest folder holding `.agents`, `.agent`, `_agents` or `_agent` is the project root, and that folder is its brain: rules and knowledge the agent follows first. The panel asks "Trust this folder?" the first time. The brain is read-only by default:

- Claude Code asks before every write to it and shows what will be written.
- Antigravity is blocked from writing; click the *Brain* line › *Allow writing for one turn* to lift that. At Full access its shell commands can still reach the brain and the app cannot block them; the confirmation says so.

Three permission levels (colored pill at the top of the panel, or `/quyen`) map to the CLI's permission modes:

- **Read only** (default): no file edits. Claude Code asks for anything else; Antigravity blocks it.
- **Edit files**: Claude Code runs in auto mode — safe actions (read, list, edit files, read-only commands) run on their own and only risky ones ask or are blocked. Needs Claude Code 2.1.336 or later; older versions edit files on their own but still ask before commands (the panel reminds you to update). Antigravity edits files on its own, outside the working folder too; commands are blocked.
- **Full access**: every tool including commands. The app runs the CLI with `--dangerously-skip-permissions`: it does everything without asking, even outside the current folder, and there is **no undo**. You must confirm each time you turn it on; it is never remembered (restarting the app returns to the default level).

Steps blocked for lack of permission (Antigravity, or editing at Read only) are shown on a yellow background with a link to change the level.

Local commands handled by the app:

| Command | Action |
|---|---|
| `/claude`, `/anti` (`/agy`) | switch CLI |
| `/moi` | new session |
| `/dung` | stop the running turn |
| `/quyen chi-doc \| sua-tep \| toan-quyen` | permission level (read only / edit files / full access) |
| `/model <name>` | change model (`/model mac-dinh` lets the CLI choose) |
| `/cd` | move the session to the folder you are viewing |
| `/xoa` | clear the screen |
| `/giup` | help |

Anything else starting with "/" is sent to the CLI as is.

> The CLI can read files in its working folder (according to the permission level) and sends what it reads to its own servers (Anthropic or Google) under your account. Do not open a session in a folder whose data must not leave your PC.

## Not in this version

- On network / USB drives without a Recycle Bin, Delete is blocked; use Shift+Delete.
- File commands directly on "This PC" search results (open the containing folder first).

## Build from source

Requirements: Windows 10/11 x64, [Rust](https://rustup.rs) (stable, MSVC toolchain) and Visual Studio Build Tools (C++ workload). Python 3 is optional (used to list third-party licenses when packaging).

```powershell
git clone https://github.com/gabeohp91/ai-file-manager.git
cd ai-file-manager
cargo build --release --workspace       # build every crate
cargo test  --workspace --release       # run the test suite
.\target\release\quanlytep.exe          # run the app
.\dong_goi\dong_goi.ps1                 # make setup.exe and win64.zip (after cargo build --release)
```

The first release build takes a while (`lto = "fat"`, one codegen unit).

## Source layout

Crate, module, function and variable names are Vietnamese; code comments are being translated to bilingual form (English first, Vietnamese below). User-facing strings are written in English in the `.slint` files (`@tr(...)`) with the Vietnamese translation bundled at build time.

| Crate | Role |
|---|---|
| `loi` | core: folder listing, file operations, undo journal, settings |
| `giao_dien` | Slint UI and the `quanlytep` executable (`THIET_KE.md` holds the design rules) |
| `tim` | search: query parser, whole-PC index, fast-index client |
| `quy_tac` | rules: name normalization, name sync, clean-up, undoable plans |
| `xem_truoc` | thumbnail cache (SQLite) |
| `agent_lon` | Agent panel: talks to the `claude` / `agy` CLI |
| `chi_muc_nen` | fast index service (MFT + USN, named pipe) and its check tool |
| `bo_cai` | installer wizard and uninstaller |
| `tich_hop` | Windows shell integration (open-folder takeover, context menu) |
| `dong_goi` | packaging script (`dong_goi.ps1`), user guide (`DOC_TRUOC.txt`) |
| `thu_nghiem` | test and diagnostic scripts |

## License

- AI File Manager source code: [MIT License](LICENSE), © Nguyễn Duy Tùng (duytung.vn).
- The user interface is built with **[Slint](https://slint.dev)**, used under the **Slint Royalty-free License 2.0**. The attribution that license requires is the “Made with Slint” badge at the top of this page. If you distribute a modified build, show that badge on your own public page, show Slint's `AboutSlint` widget in the app, or obtain another Slint license (GPL-3.0 or commercial).
- Licenses of third-party libraries: `GIAY_PHEP_BEN_THU_BA.txt`, shipped with the installer and the zip.
- Claude Code and Antigravity belong to their respective owners; this project is not affiliated with Anthropic or Google.

---

# Tiếng Việt

[English](#ai-file-manager) · **Tiếng Việt**

**AI File Manager** (tên tiếng Việt: Quản lý tệp) là trình quản lý tệp nhanh, nhiều tab cho Windows 10/11, viết bằng Rust, giao diện [Slint](https://slint.dev). Giữ bố cục quen thuộc của File Explorer và thêm tab, chia đôi hai ngăn, tìm cả máy tức thì (chỉ mục MFT), hoàn tác / làm lại có nhật ký, và khung Agent chạy Claude Code hoặc Antigravity CLI ngay trong thư mục đang xem.

> Phiên bản **1.0.0** · Windows 10/11 64 bit · Giấy phép MIT · Giao diện dùng Slint (giấy phép Royalty-free)

[![Made with Slint](https://raw.githubusercontent.com/slint-ui/slint/master/logo/MadeWithSlint-logo-whitebg.png)](https://slint.dev)

## Mục lục

1. [Tính năng](#tính-năng)
2. [Tải về và cài đặt](#tải-về-và-cài-đặt)
3. [Cách chạy](#cách-chạy)
4. [Dữ liệu ứng dụng ghi ra](#dữ-liệu-ứng-dụng-ghi-ra)
5. [Mở thư mục bằng Quản lý tệp thay File Explorer](#mở-thư-mục-bằng-quản-lý-tệp-thay-file-explorer)
6. [Gỡ bỏ](#gỡ-bỏ)
7. [Dùng hằng ngày](#dùng-hằng-ngày)
8. [Phím tắt](#phím-tắt)
9. [Khung Agent (Claude Code / Antigravity CLI)](#khung-agent-claude-code--antigravity-cli)
10. [Chưa có ở bản này](#chưa-có-ở-bản-này)
11. [Dựng từ mã nguồn](#dựng-từ-mã-nguồn)
12. [Cấu trúc mã nguồn](#cấu-trúc-mã-nguồn)
13. [Giấy phép](#giấy-phép)

## Tính năng

- **Bố cục như File Explorer**: Trang chủ (Truy cập nhanh + Gần đây), Máy này, ngăn điều hướng, ô địa chỉ dạng mảnh, thanh lệnh, khung chi tiết.
- **Tab và chia đôi**: Ctrl+T / Ctrl+W, chuột giữa mở tab nền, kéo đổi chỗ tab, hai ngăn cạnh nhau; mở lại ứng dụng thì các tab được mở lại.
- **7 kiểu xem**: Chi tiết, Chi tiết gọn, Biểu tượng lớn / vừa / nhỏ, Danh sách, Ô; nhóm, chọn và đổi thứ tự cột, nhớ bố cục theo từng thư mục.
- **Tìm tức thì**: trong thư mục đang mở và mọi thư mục con, hoặc cả máy. Ở bản cài, dịch vụ nền đọc bảng MFT và nhật ký USN của ổ C: nên kết quả cả máy hiện gần như ngay.
- **Cú pháp tìm**: `ext:`, `kind:`, `size:`, `date:`, `name:"…"`; gõ không dấu vẫn tìm ra tên có dấu.
- **Một bảng chuột phải duy nhất**: lệnh của ứng dụng, của Windows và của phần mềm khác (Gửi tới, WinRAR, 7-Zip, Notepad++…) trong cùng một bảng theo giao diện ứng dụng, không trùng lệnh.
- **Khung Xem trước**: các trang Word, Excel, PowerPoint, PDF; tệp chữ và mã nguồn; bên trong tệp zip và thư mục.
- **Kéo thả OLE** sang và từ ứng dụng khác, kéo bằng chuột phải, rê lên tab để chuyển tab.
- **Chép nhanh nhiều tệp nhỏ**: trên ổ SSD, thư mục nhiều tệp được chép và xoá nhiều tệp cùng lúc; ổ quay và ổ chưa rõ loại vẫn chép lần lượt.
- **Hoàn tác / làm lại có nhật ký trên đĩa**: xoá, chuyển, chép, đổi tên, thư mục mới, nén / giải nén ZIP; mở lại ứng dụng vẫn hoàn tác được.
- **Hộp trùng tên** như File Explorer (thay / bỏ qua / chọn từng tệp).
- **Khung Agent**: khung dạng cửa sổ dòng lệnh nối với CLI `claude` hoặc `agy` thật, ba mức quyền.
- **Giao diện song ngữ**: tiếng Anh và tiếng Việt. Mặc định theo ngôn ngữ hiển thị của Windows; đổi trong Cài đặt.
- **Bộ cài dạng wizard** có bảo trì (sửa đổi / cài lại / gỡ) và chế độ cài không giao diện.

## Tải về và cài đặt

Tải ở [trang Releases](../../releases/latest). Chọn một trong hai:

### a) Trình cài đặt `AIFileManager-1.0.0-setup.exe` (nên dùng)

Nháy đúp tệp. Windows hỏi quyền quản trị (UAC) đúng một lần. Các trang:

1. Chào mừng (đóng Quản lý tệp nếu đang mở).
2. Giấy phép: đánh dấu đồng ý mới đi tiếp được.
3. Nơi cài: mặc định `C:\Program Files\QuanLyTep`. Chọn nơi khác thì thư mục phải mới hoặc trống; bộ cài khoá quyền để chỉ quản trị ghi được.
4. Thành phần và tuỳ chọn:
   - Chỉ mục nhanh (mặc định bật, xem [Dữ liệu ứng dụng ghi ra](#dữ-liệu-ứng-dụng-ghi-ra));
   - Lối tắt trong menu Start (mặc định bật, cho mọi tài khoản);
   - Lối tắt trên màn hình nền (mặc định tắt);
   - Dùng Quản lý tệp để mở thư mục thay File Explorer (mặc định tắt, xem bên dưới);
   - Mở ứng dụng sau khi cài.
5. Sẵn sàng: tóm tắt mọi lựa chọn. Bấm Cài đặt.
6. Đang cài: có thanh tiến độ. Bấm Huỷ thì mọi việc đã làm được trả lại.
7. Xong: có ô "Mở Quản lý tệp" và "Xem hướng dẫn".

Enter là nút chính (Tiếp / Cài đặt), Esc là Huỷ.

Cài xong có `quanlytep.exe` (ứng dụng), `quanlytep_chimuc.exe` (chỉ mục nhanh), `quanlytep_chimuc_kiem.exe` (công cụ kiểm chỉ mục), `go_cai_dat.exe` (bộ gỡ, bảo trì), hướng dẫn, giấy phép, và mục "Quản lý tệp" trong Cài đặt Windows › Ứng dụng › Ứng dụng đã cài đặt. Máy còn bản cài cũ ở `%LOCALAPPDATA%\Programs\QuanLyTep` thì bộ cài tự gỡ bản đó; cài đặt cá nhân giữ nguyên.

**Bảo trì**: chạy lại tệp setup, hoặc Cài đặt Windows › Ứng dụng › Quản lý tệp › Sửa đổi. Ba lựa chọn: *Sửa đổi* (thêm / bỏ thành phần, không chép lại tệp), *Cài lại / Cập nhật* (chép lại tệp chương trình từ tệp setup đang chạy, giữ cài đặt, chỉ mục và dữ liệu), *Gỡ cài đặt*. Quản lý tệp đang mở thì bộ cài báo đóng ứng dụng trước.

**Cài không giao diện** (cửa sổ lệnh quản trị):

```
AIFileManager-1.0.0-setup.exe /S
```

| Cờ | Ý nghĩa |
|---|---|
| `--thu-muc="E:\Ung dung\QuanLyTep"` | nơi cài khác |
| `--khong-chi-muc` / `--chi-muc` | bỏ / có chỉ mục nhanh |
| `--khong-loi-tat-start` / `--loi-tat-start` | tắt / bật lối tắt menu Start |
| `--loi-tat-desktop` / `--khong-loi-tat-desktop` | bật / tắt lối tắt màn hình nền |
| `--mo-thu-muc-mac-dinh` / `--tat-mo-thu-muc` | bật / tắt mở thư mục bằng Quản lý tệp |
| `--khong-mo` | không mở ứng dụng sau khi cài |
| `--sua` | sửa đổi bản đang cài (với `/S`: không hỏi) |
| `--go` | gỡ (với `/S`: không hỏi) |
| `--cho <giây>` | ứng dụng đang mở thì chờ đóng (mặc định 30) |
| `--thu-khong-ghi` | chỉ in các bước sẽ làm, không ghi gì |
| `--help` | xem hết |

Cờ thành phần không ghi thì: cài mới theo mặc định, cài lại / sửa đổi giữ như bản đang cài. Mã thoát: 0 xong, 1 lỗi, 2 sai tham số, 3 tệp cài hỏng, 5 Quản lý tệp đang mở.

> **Cảnh báo SmartScreen**: tệp chưa ký số nên Windows có thể hiện "Windows đã bảo vệ PC của bạn". Bấm *Thông tin thêm* → *Vẫn chạy*. Trình duyệt cũng có thể báo tệp "không thường được tải". Chỉ chạy tệp tải từ trang Releases của repo này.

### b) Bản zip `AIFileManager-1.0.0-win64.zip` (không cài)

Giải nén vào một thư mục riêng (ví dụ `D:\QuanLyTep`) rồi nháy đúp `quanlytep.exe`. Không ghi gì vào registry. Bản zip không có chỉ mục nhanh và không bật được mở thư mục bằng Quản lý tệp.

## Cách chạy

- Windows 10 hoặc 11, 64 bit. Không cần cài Visual C++ Redistributable (thư viện C đã liên kết tĩnh trong tệp chạy).
- Mở sẵn một thư mục: `quanlytep.exe --thu-muc "D:\Dự án"`
- Mở chia đôi hai ngăn: `quanlytep.exe --thu-muc "D:\A" --chia-doi --thu-muc-phai "D:\B"`
- Xem mọi tham số: `quanlytep.exe --help`
- Đang mở sẵn một cửa sổ mà chạy lại `quanlytep.exe "D:\Dự án"` thì cửa sổ đang mở mở thư mục đó thành tab mới (như trình duyệt). Muốn mỗi lần một cửa sổ riêng: Cài đặt › Cửa sổ › Mở thư mục mới trong › Cửa sổ mới.

## Dữ liệu ứng dụng ghi ra

**Ứng dụng (quyền thường)** chỉ ghi vào thư mục riêng của tài khoản `%LOCALAPPDATA%\QuanLyTep\`: kho hình xem trước (`xem_truoc.sqlite`), chỉ mục tìm cả máy (`chi_muc`), nhật ký hoàn tác (`nhat_ky`), các tab để mở lại (`phien`), cài đặt (`cai_dat.txt`), kiểu xem từng thư mục (`xem_thu_muc.txt`) và đường dẫn đã gõ (`dia_chi_da_go.txt`). Muốn để dữ liệu chỗ khác: `quanlytep.exe --du-lieu "D:\DuLieuQuanLyTep"`. Ứng dụng chỉ ghi registry (HKCU) khi bạn bật *Mở thư mục bằng Quản lý tệp*.

**Chỉ mục nhanh (chỉ có ở bản cài bằng bộ cài)**:

- `quanlytep_chimuc.exe` chạy nền bằng tác vụ "QuanLyTep ChiMuc" mỗi khi tài khoản đã cài đăng nhập, quyền cao nhất nên không hỏi UAC. Không có cửa sổ, không cần mạng.
- Nó **chỉ đọc tên tệp** của ổ C: (bảng MFT và nhật ký USN), không đọc nội dung tệp, rồi trả lời ô tìm qua một ống có tên chỉ tài khoản của bạn mở được, chỉ cho phép hỏi (không cho ghi gì).
- Dữ liệu ở `C:\ProgramData\QuanLyTep\ChiMuc\` (chỉ quản trị và SYSTEM ghi được, bạn chỉ đọc): `chi_muc_C.bin` (tên tệp của ổ C:), `moc_C.txt`, `nhat_ky.txt` (chỉ số đếm và thời gian, không có tên tệp).
- Khi chỉ mục nhanh trả lời thì phần ổ C: của ô tìm gần như tức thì và chỉ hiện mục bạn có quyền xem; không có, đang lập hay ngừng giữa chừng thì tự quay về chỉ mục thường, không báo lỗi. Trạng thái hiện ở thanh trạng thái và trong bảng chọn ổ (bánh răng trong ô tìm "Cả máy").
- Kiểm chỉ mục nhanh (cửa sổ lệnh thường): `"C:\Program Files\QuanLyTep\quanlytep_chimuc_kiem.exe" trang-thai`

## Mở thư mục bằng Quản lý tệp thay File Explorer

Mặc định tắt. Bật ở bộ cài, hoặc trong ứng dụng: Cài đặt › Cửa sổ › Mở thư mục bằng Quản lý tệp. Không cần quyền quản trị, áp ngay, chỉ cho tài khoản của bạn, chỉ ở bản đã cài bằng bộ cài.

Khi bật:

- Nháy đúp thư mục hay ổ đĩa (trên màn hình nền, trong File Explorer) và lệnh "mở thư mục" của ứng dụng khác sẽ mở bằng Quản lý tệp, thành tab mới nếu ứng dụng đang mở.
- Win+E có đặt, nhưng Windows 11 từ bản 26200 trở đi bỏ qua cài đặt này cho Win+E, nên Win+E có thể vẫn mở File Explorer.
- Không đổi được: "Hiện trong thư mục" của trình duyệt và các ứng dụng gọi thẳng `explorer.exe`; thư mục ảo (Thùng rác, Control Panel) vẫn mở bằng File Explorer.
- Vẫn mở được File Explorer: trong File Explorer chuột phải thư mục › *Mở trong cửa sổ mới*; hoặc Win+R, gõ `explorer C:\` rồi Enter.

Chỉ ghi vào `HKCU\Software\Classes` (Directory, Drive và khoá Win+E). Giá trị cũ được lưu trước khi ghi (`HKCU\Software\QuanLyTep`, giá trị `MoThuMucSaoLuu`); tắt, hoặc gỡ ứng dụng, thì trả lại đúng như cũ. Nếu ứng dụng không mở được khi bạn nháy đúp thư mục, nó tự mở thư mục đó bằng File Explorer.

Rủi ro còn lại: thư mục cài bị xoá tay (không qua gỡ) thì nháy đúp thư mục sẽ báo lỗi không tìm thấy chương trình. Cách chữa, theo thứ tự: (1) cài lại bằng bộ cài, rồi tắt mục này hoặc gỡ ứng dụng cho đúng cách; (2) hoặc trả lại bằng tay: Win+R, gõ `cmd`, Enter, rồi chạy:

```
reg delete "HKCU\Software\Classes\Directory\shell\open" /f
reg delete "HKCU\Software\Classes\Directory\shell" /ve /f
reg delete "HKCU\Software\Classes\Drive\shell\open" /f
reg delete "HKCU\Software\Classes\Drive\shell" /ve /f
reg delete "HKCU\Software\Classes\CLSID\{52205fd8-5dfb-447d-801a-d0b52f2e83e1}" /f
```

Dòng nào báo "unable to find" thì bỏ qua. Không cần quyền quản trị, không cần khởi động lại. (Nếu trước khi bật, một chương trình khác như Files hay Total Commander đã đặt các khoá này, cài lại chương trình đó.)

## Gỡ bỏ

**Bản cài bằng bộ cài**: Cài đặt Windows › Ứng dụng › Ứng dụng đã cài đặt › Quản lý tệp › Gỡ cài đặt, hoặc chọn *Gỡ cài đặt* ở trang Bảo trì. Windows hỏi UAC một lần. Trang Gỡ cài đặt có hai ô:

- *Giữ cài đặt cá nhân* (mặc định chọn): bỏ chọn thì xoá cả `%LOCALAPPDATA%\QuanLyTep\` (cài đặt, tab, nhật ký hoàn tác, hình xem trước).
- *Giữ chỉ mục đã lập* (mặc định không chọn): chọn thì giữ `C:\ProgramData\QuanLyTep\` để cài lại không phải lập chỉ mục từ đầu.

Bộ gỡ dừng chỉ mục nhanh, xoá tác vụ "QuanLyTep ChiMuc", xoá thư mục cài, lối tắt, mục gỡ, trả lại cách mở thư mục như cũ (nếu đã bật).

Gỡ không giao diện (cửa sổ lệnh quản trị): `"C:\Program Files\QuanLyTep\go_cai_dat.exe" --go /S` (thêm `--xoa-du-lieu` để xoá cả cài đặt cá nhân, `--giu-chi-muc` để giữ chỉ mục).

**Bản zip**: đóng ứng dụng, xoá thư mục chứa `quanlytep.exe`, xoá thư mục dữ liệu `%LOCALAPPDATA%\QuanLyTep\` (dán dòng này vào ô địa chỉ để mở nhanh).

## Dùng hằng ngày

**Trang chủ và Máy này**: Trang chủ có khối "Truy cập nhanh" (đúng Truy cập nhanh của Windows: thư mục đã ghim và hay dùng, đồng bộ với File Explorer; ghim / bỏ ghim bằng chuột phải) và khối "Gần đây". Máy này có khối "Ổ đĩa và thiết bị" (mỗi ổ kèm biểu tượng của Windows, thanh dung lượng và dòng "x GB còn trống trong tổng số y GB") và, khi có, khối "Vị trí mạng"; các thư mục quen nằm ở Trang chủ và ngăn trái, như Windows 11. Cả hai trang và ngăn trái dùng đúng biểu tượng File Explorer đang hiện. Chọn nơi mở ứng dụng ở Cài đặt › Cửa sổ › Mở ứng dụng tại.

**Tìm**: Ctrl+F, Ctrl+E hoặc F3. Viên bên trái ô chọn chế độ *Thư mục* (thư mục đang mở VÀ mọi thư mục con) hoặc *Cả máy* (theo tên trên các ổ đã chọn, bánh răng trong ô). Esc xoá ô tìm, về thư mục. Nút phễu có ba cột Loại, Ngày sửa, Cỡ; bấm một ô thì ứng dụng ghi điều kiện vào ô tìm. Gõ tay cũng được, ghép nhiều điều kiện bằng dấu cách:

| Cú pháp | Ý nghĩa |
|---|---|
| `ext:pdf` hoặc `*.pdf` | theo đuôi tệp |
| `kind:anh` | theo loại: `thu_muc`, `tai_lieu`, `anh`, `nhac`, `video`, `nen`, `chuong_trinh` |
| `size:>10MB` hoặc `size:lon` | theo cỡ: `rong`, `rat_nho`, `nho`, `vua`, `lon`, `rat_lon`, `khong_lo` |
| `date:hom_nay` hoặc `date:>2026-01-01` | theo ngày: `hom_qua`, `tuan_nay`, `thang_nay`, `nam_nay`… |
| `name:"bản vẽ"` hoặc `"bản vẽ"` | cả cụm đúng thứ tự |

Chữ thường không cần dấu: `ban ve` vẫn tìm ra `Bản vẽ`.

**Chuột phải**: một bảng duy nhất cho mọi lệnh. Hàng nút trên cùng có Cắt, Chép, Đổi tên, Sao chép đường dẫn, Chia sẻ, Xoá; bên dưới xếp theo nhóm: mở (Mở bằng, Sửa, In, tab mới, cửa sổ mới, Terminal), nén (ZIP, WinRAR, 7-Zip), ứng dụng khác (Notepad++, PDF24…), Windows (Gửi tới, Tạo lối tắt, Cấp quyền truy cập, Khôi phục bản trước…) và Thuộc tính. Cắt, chép, dán, đổi tên, xoá đi qua ứng dụng nên hoàn tác được. Giữ Shift để có thêm lệnh mở rộng của Windows. Lâu không mở bảng thì lần đầu có thể thêm vài hàng sau một thoáng, vì có ứng dụng trả lời Windows chậm. Phím Menu hoặc Shift+F10 mở bảng tại mục đang chọn; Alt+Enter mở hộp Thuộc tính. Chuột phải vào tab có Tab mới, Nhân đôi tab, Đóng tab, Đóng các tab bên phải, Đóng các tab khác.

**Khung Xem trước**: Word, Excel, PowerPoint, PDF hiện từng trang, lật bằng ‹ › hoặc lăn chuột. Tệp chữ và mã nguồn hiện phần đầu, tệp zip và thư mục liệt kê bên trong. Chỗ ngắt trang Word có thể lệch chút ít so với Word; biểu đồ và ảnh EMF / WMF không được vẽ.

**Kéo thả**: kéo mục vào thư mục, sang ngăn kia, vào lối tắt / ổ đĩa ở ngăn trái, hoặc sang ứng dụng khác (và ngược lại). Cùng ổ là chuyển, khác ổ là chép; giữ Ctrl để chép, Shift để chuyển, Alt để tạo lối tắt. Kéo bằng chuột phải: thả ra thì hỏi Sao chép / Di chuyển / Tạo lối tắt / Huỷ. Rê mục đang kéo lên một tab chừng nửa giây thì chuyển sang tab đó.

**Hoàn tác, Làm lại**: Ctrl+Z hoàn tác việc gần nhất (bấm tiếp để lùi dần); Ctrl+Y (hoặc Ctrl+Shift+Z) làm lại. Cũng có ở nút "…" của thanh lệnh. Làm việc mới thì không làm lại được nữa. Nhật ký hoàn tác được lưu nên mở lại ứng dụng vẫn hoàn tác được.

**Trùng tên khi dán, thả, chuyển sang ngăn kia**: hỏi như File Explorer: "Thay các tệp ở đích", "Bỏ qua các tệp này" hoặc "Để tôi chọn từng tệp" (bảng hai cột; đánh dấu cả hai thì bản mang tới thêm " (2)"). Thư mục cùng tên thì gộp. Thay vẫn hoàn tác được vì bản ở đích vào Thùng rác trước; ổ không có Thùng rác (USB, ổ mạng) thì chỉ bỏ qua hoặc giữ cả hai. Tạo mới trùng tên thì tự thêm " (2)".

**Nén / giải nén ZIP**: chọn mục, "…" › Nén thành tệp ZIP (tạo .zip cạnh các mục và vào đổi tên ngay). Chọn tệp .zip, "…" › Giải nén tất cả (mỗi tệp giải vào thư mục mới cùng tên, cạnh nó). Cả hai hoàn tác được.

**Tuỳ chọn thư mục**: các công tắc của hộp Folder Options trong File Explorer nằm trong Cài đặt, ở đúng nhóm của chúng; ô tìm của Cài đặt tìm ra theo tên. *Chung*: bấm một lần để mở mục (Ctrl / Shift vẫn là chọn), hiện thanh trạng thái. *Giao diện*: đường dẫn đầy đủ trên tiêu đề tab. *Tệp và thư mục*: ẩn tệp hệ thống được bảo vệ, tô màu tên tệp NTFS được nén hoặc mã hoá, biểu tượng loại tệp trên hình thu nhỏ, gợi ý khi rê chuột vào mục (loại, kích thước, ngày; thư mục có thêm dung lượng), xem trước tài liệu ở khung xem trước, gõ trong danh sách thì chọn mục hay đưa vào ô tìm. *Ngăn điều hướng*: ẩn ổ trống, hiện chữ ổ đĩa, hiện Máy này, hiện Mạng. *Tìm kiếm*: không dùng chỉ mục khi tìm tên tệp, tìm cả thư mục hệ thống, luôn tìm cả tên lẫn nội dung tệp. Cài đặt › Nâng cao › *Khôi phục tuỳ chọn thư mục mặc định* đưa tất cả về mặc định của Windows. Không đưa sang vì không áp dụng ở đây: luôn hiện menu, chạy tiến trình riêng, trình hướng dẫn chia sẻ, thông báo của nhà cung cấp đồng bộ.

**Kiểu xem, Hiện, Nhóm theo**: nút Xem có Chi tiết, Chi tiết gọn, Biểu tượng lớn / vừa / nhỏ, Danh sách, Ô; Ctrl+Shift+1…8 như File Explorer; Ctrl + lăn chuột đổi cỡ. Xem › Hiện: ô đánh dấu, đuôi tên tệp, mục ẩn, khung bên phải. Sắp xếp › Nhóm theo: không, tên, ngày sửa, loại, kích thước; bấm tiêu đề nhóm để thu gọn / mở. Kiểu Chi tiết: chuột phải hàng tiêu đề để chọn cột, đổi thứ tự; kéo mép tiêu đề để đổi bề rộng; Ctrl + dấu cộng (bàn phím số) giãn vừa nội dung. Bố cục, sắp xếp, nhóm được nhớ theo từng thư mục.

**Tab và mở lại phiên**: Ctrl+T tab mới, Ctrl+W đóng tab, Ctrl+Tab / Ctrl+Shift+Tab chuyển vòng, Ctrl+1…8 tới tab thứ mấy, Ctrl+9 tab cuối; kéo tab để đổi chỗ. Bấm chuột giữa vào thư mục (ở mọi kiểu xem, ngăn trái, ô địa chỉ) thì mở trong tab nền; chuột giữa vào tab thì đóng. Đóng cửa sổ rồi mở lại: các tab, tab đang xem và chia đôi được mở lại; đổi ở Cài đặt › Cửa sổ › Khi mở lại.

**Ô địa chỉ**: mũi tên sau mỗi mảnh mở danh sách thư mục con; mũi tên đầu mở Trang chủ, thư mục quen, Máy này, ổ đĩa; mảnh "…" mở các mảnh bị ẩn. Bấm chỗ trống, Alt+D, Ctrl+L hoặc F4 để gõ, có gợi ý (↑ ↓ chọn, Tab nhận để gõ tiếp, Enter đi, Esc thôi). Nhận đường dẫn thường hoặc tương đối, `\\máy\thư_mục`, `%BIẾN%` (ví dụ `%TEMP%`), `shell:tên` (ví dụ `shell:Downloads`), đường dẫn tệp (mở thư mục chứa và chọn tệp), và lệnh `cmd`, `powershell`, `wt` (mở ở thư mục đang xem).

## Phím tắt

Bấm F1 (hoặc nút "?" ở đầu bảng Cài đặt) để xem đủ mọi phím tắt. Hay dùng nhất:

| Phím | Việc |
|---|---|
| Ctrl+Shift+N | Thư mục mới |
| F2 | Đổi tên (Enter đồng ý, Esc thôi) |
| Ctrl+X / C / V | Cắt / Chép / Dán (dùng chung bảng tạm với File Explorer) |
| Delete | Xoá vào Thùng rác |
| Shift+Delete | Xoá vĩnh viễn (hỏi lại; **không hoàn tác được**) |
| Ctrl+Z / Ctrl+Y | Hoàn tác / Làm lại |
| Ctrl+A | Chọn hết; Ctrl+bấm, Shift+bấm chọn thêm / chọn một đoạn |
| Ctrl+Shift+C | Sao chép đường dẫn |
| Alt+Enter | Thuộc tính |
| Alt+Trái / Phải / Lên, Backspace | Lùi / Tới / Lên thư mục cha; Backspace = Lùi |
| Tab | Đổi ngăn khi chia đôi |
| F5 / F11 | Tải lại / Toàn màn hình |
| Ctrl+N | Cửa sổ mới |

## Khung Agent (Claude Code / Antigravity CLI)

Mục *Agent* ở khung bên phải là một cửa sổ dòng lệnh nối thẳng với CLI thật: Claude Code (lệnh `claude`) hoặc Antigravity CLI (lệnh `agy`). Lượt dùng tính vào tài khoản của bạn.

**Thiết lập lần đầu**: trên máy chưa có CLI nào, khung hiện *Thiết lập Agent* kèm hai nút, và Cài đặt › Agent có một thẻ cho mỗi CLI:

1. **Cài đặt** mở một cửa sổ PowerShell chạy lệnh chính thức, lệnh được ghi sẵn trên thẻ: `irm https://claude.ai/install.ps1 | iex` cho Claude Code, `irm https://antigravity.google/cli/install.ps1 | iex` cho Antigravity CLI. Không cần quyền quản trị, và ứng dụng tự nhận ra khi chương trình đã có.
2. **Đăng nhập** mở `claude auth login` (làm tiếp trong trình duyệt; cần gói Claude Pro, Max, Team hoặc Enterprise, hoặc tài khoản Console) hoặc mở `agy`, ở lần chạy đầu nó đăng nhập bằng tài khoản Google.
3. Gõ yêu cầu vào khung.

Thẻ còn cho biết phiên bản, đường dẫn, Claude Code đã đăng nhập hay chưa, và có các nút *Cập nhật*, *Tệp cài đặt* (tệp `settings.json` của chính CLI, mở bằng Notepad), *Kiểm tra lại*. Không gì được tải về hay chạy trước khi bạn bấm nút.

- CLI chạy trong thư mục của ngăn đang dùng lúc mở phiên (ghi ở đầu khung). Đi sang thư mục khác thì phiên vẫn ở thư mục cũ; bấm "Chuyển (/cd)" để đổi.
- Enter gửi, Shift+Enter xuống dòng, ↑ / ↓ gọi lại câu cũ. Esc, Ctrl+C (khi không bôi chữ) hoặc nút Dừng dừng lượt đang chạy.
- Cài đặt › Agent: CLI, mô hình (Mặc định / Nhanh / Kỹ, hoặc một tên chính xác gửi bằng `--model`), mức suy luận (`--effort`: low, medium, high, xhigh, max), mức quyền khi mở, và có mở sẵn phiên cùng ứng dụng hay không. Mọi thứ khác vẫn nằm trong tệp cài đặt của chính CLI, ứng dụng không bao giờ sửa tệp đó; ô nhập đối số tuỳ ý được chủ động bỏ ra, vì có thể vượt qua các mức quyền.

Chọn CLI là chạy đúng lệnh của CLI đó như gõ trong cửa sổ dòng lệnh: giữ nguyên cài đặt, MCP, skill của bạn. Khi Claude Code cần xin phép (chạy lệnh, xem thư mục ngoài thư mục làm việc…), khung hiện "Cho phép …?" kèm ba nút: *Cho phép*, *Cho phép cả phiên* (không hỏi lại việc giống vậy tới khi đóng phiên, không ghi vào cài đặt của Claude Code), *Từ chối*. Phiên Claude Code trong khung bật sẵn công cụ PowerShell (`CLAUDE_CODE_USE_POWERSHELL_TOOL=1`) để lệnh Windows chạy thẳng; bạn đã tự đặt biến này thì giữ theo bạn.

Ba mức quyền (viên màu ở đầu khung, hoặc `/quyen`) là chế độ quyền của CLI:

- **Chỉ đọc** (mặc định): không sửa tệp. Việc khác Claude Code sẽ hỏi; Antigravity thì chặn.
- **Cho sửa tệp**: Claude Code chạy chế độ auto, tự làm việc an toàn (đọc, liệt kê, sửa tệp, lệnh xem) và chỉ hỏi hoặc chặn việc rủi ro. Cần Claude Code bản 2.1.336 trở lên; bản cũ hơn thì tự sửa tệp, chạy lệnh vẫn hỏi (khung sẽ nhắc cập nhật). Antigravity: tự sửa tệp, chạy lệnh bị chặn.
- **Toàn quyền**: mọi công cụ, kể cả chạy lệnh. Ứng dụng chạy CLI với cờ `--dangerously-skip-permissions`: CLI làm mọi việc mà không hỏi lại, kể cả ngoài thư mục đang xem, và **không có hoàn tác**. Mỗi lần bật đều phải xác nhận; mức này không được nhớ (mở lại ứng dụng là về mức mặc định).

Bước bị chặn vì thiếu quyền (Antigravity, hoặc công cụ sửa tệp ở mức Chỉ đọc) hiện nền vàng kèm liên kết đổi mức.

Lệnh gõ tại chỗ (ứng dụng tự làm):

| Lệnh | Việc |
|---|---|
| `/claude`, `/anti` (`/agy`) | đổi CLI |
| `/moi` | phiên mới |
| `/dung` | dừng lượt đang chạy |
| `/quyen chi-doc \| sua-tep \| toan-quyen` | đổi mức quyền |
| `/model <tên>` | đổi mô hình (`/model mac-dinh`: để CLI tự chọn) |
| `/cd` | chuyển phiên sang thư mục đang xem |
| `/xoa` | xoá màn hình |
| `/giup` | trợ giúp |

Câu khác bắt đầu bằng "/" được gửi nguyên văn cho CLI.

> CLI đọc được tệp trong thư mục làm việc theo mức quyền, và gửi những gì nó đọc cho máy chủ của nó (Anthropic hoặc Google) dưới tài khoản của bạn. Đừng mở phiên ở thư mục có dữ liệu không được phép gửi ra ngoài.

## Chưa có ở bản này

- Ổ mạng, USB không có Thùng rác: Delete bị chặn, phải dùng Shift+Delete.
- Lệnh tệp chưa dùng được ngay trên danh sách kết quả tìm "Cả máy" (mở thư mục chứa tệp trước).

## Dựng từ mã nguồn

Cần: Windows 10/11 x64, [Rust](https://rustup.rs) (stable, bộ MSVC) và Visual Studio Build Tools (gói C++). Python 3 tuỳ chọn (lập danh sách giấy phép bên thứ ba khi đóng gói).

```powershell
git clone https://github.com/gabeohp91/ai-file-manager.git
cd ai-file-manager
cargo build --release --workspace       # dựng mọi crate
cargo test  --workspace --release       # chạy bộ kiểm thử
.\target\release\quanlytep.exe          # chạy ứng dụng
.\dong_goi\dong_goi.ps1                 # đóng gói setup.exe và win64.zip (sau cargo build --release)
```

Lần dựng release đầu khá lâu (`lto = "fat"`, một codegen unit).

## Cấu trúc mã nguồn

Tên crate, module, hàm, biến bằng tiếng Việt; chú thích trong mã đang được chuyển sang song ngữ (tiếng Anh trên, tiếng Việt dưới). Chuỗi hiện cho người dùng viết bằng tiếng Anh trong tệp `.slint` (`@tr(...)`), bản dịch tiếng Việt được gói vào khi dựng.

| Crate | Vai trò |
|---|---|
| `loi` | lõi: liệt kê thư mục, thao tác tệp, nhật ký hoàn tác, cài đặt |
| `giao_dien` | giao diện Slint và tệp chạy `quanlytep` (`THIET_KE.md` là luật thiết kế) |
| `tim` | tìm kiếm: phân tích câu tìm, chỉ mục cả máy, client chỉ mục nhanh |
| `quy_tac` | quy tắc: chuẩn hoá tên, đồng bộ tên, dọn rác, kế hoạch có hoàn tác |
| `xem_truoc` | kho hình xem trước (SQLite) |
| `agent_lon` | khung Agent: nói chuyện với CLI `claude` / `agy` |
| `chi_muc_nen` | dịch vụ chỉ mục nhanh (MFT + USN, ống có tên) và công cụ kiểm |
| `bo_cai` | bộ cài wizard và bộ gỡ |
| `tich_hop` | tích hợp shell Windows (mở thư mục, menu chuột phải) |
| `dong_goi` | script đóng gói (`dong_goi.ps1`), hướng dẫn (`DOC_TRUOC.txt`) |
| `thu_nghiem` | script thử và chẩn đoán |

## Giấy phép

- Mã nguồn Quản lý tệp: [Giấy phép MIT](LICENSE), © Nguyễn Duy Tùng (duytung.vn).
- Giao diện dựng bằng **[Slint](https://slint.dev)**, dùng theo **Giấy phép Slint Royalty-free 2.0**. Phần ghi công mà giấy phép đó yêu cầu là huy hiệu “Made with Slint” ở đầu trang này. Phân phối bản đã sửa thì phải đặt huy hiệu đó ở trang công khai của bạn, hiện thành phần `AboutSlint` của Slint trong ứng dụng, hoặc dùng giấy phép Slint khác (GPL-3.0 hoặc thương mại).
- Giấy phép thư viện bên thứ ba: `GIAY_PHEP_BEN_THU_BA.txt`, kèm trong bộ cài và bản zip.
- Claude Code và Antigravity thuộc chủ sở hữu tương ứng; dự án này không liên kết với Anthropic hay Google.
