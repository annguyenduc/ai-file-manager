# Features and everyday use

[← README](../../README.md#english) · [Docs index](../README.md#english)

## Features

- **File Explorer layout**: Home (Frequent folders + Recent), This PC, navigation pane, breadcrumb address bar, command bar, details pane.
- **Tabs and split view**: Ctrl+T / Ctrl+W, middle-click to open in a background tab, drag tabs to reorder, two panes side by side; tabs come back when you reopen the app.
- **7 view modes**: Details, Compact details, Large / Medium / Small icons, List, Tiles; grouping, column choice and order, layout remembered per folder.
- **Instant search**: in the current folder and all subfolders, or across the whole PC. On installed copies a background service reads the NTFS MFT and USN journal of drive C:, so whole-PC results appear almost instantly.
- **Search syntax**: `ext:`, `kind:`, `size:`, `date:`, `name:"…"`; typing without Vietnamese accents still matches accented names.
- **One right-click menu**: the commands of the app, of Windows and of other apps (Send to, WinRAR, 7-Zip, Notepad++…) in a single menu in the app's theme, without duplicates.
- **Preview pane**: pages of Word, Excel, PowerPoint and PDF files, text and code, contents of zip files and folders.
- **OLE drag and drop** to and from other apps, right-drag menu, hover over a tab to switch to it.
- **Fast copy of many small files**: on SSD drives, folders with many files are copied and deleted several files at a time; spinning and unknown drives stay one at a time.
- **Separate copy, move and delete window**: large jobs run in their own window and keep going after the app is closed.
- **Phones, tablets and cameras** plugged in over USB show in This PC, with copy and move in both directions.
- **Undo / redo with a journal on disk**: delete, move, copy, rename, new folder, ZIP compress / extract — still undoable after restarting the app.
- **Name-conflict dialog** like File Explorer (replace / skip / choose per file).
- **Agent panel**: a terminal-like panel connected to the real `claude` or `agy` CLI, with three permission levels.
- **Bilingual UI**: English and Vietnamese. Follows the Windows display language by default; change it in Settings.
- **Installer wizard** with maintenance (modify / repair / uninstall) and a silent mode.

## Everyday use

**Navigation pane** — two tabs at the top of the pane. *Quick access* (the default) holds shortcuts that open a place in one click and never expand: Home, Desktop and This PC (with Network and Libraries when shown), then clusters whose heading opens or folds them: *Pinned* (folders pinned to Quick access, when there are any), *Personal* (Downloads, Documents, Pictures, Music, Videos, Recycle Bin) and *Cloud* (OneDrive, and the pinned drives and folders of Google Drive or another cloud service). Inside a cluster, drag a row or right-click › *Move up* / *Move down* to reorder; right-click a folder › *Pin to Quick access* / *Unpin from Quick access*. Below the shortcuts are two sections that open and close. *Folder tree* holds only the drives, each opening down through its real folders, and follows the folder you are viewing. *Performance* shows processor, memory, each disk, network and each graphics card at a glance, like Task Manager's Performance tab (measured only while the section is on screen; click a row to open Task Manager). *System tools* gathers what right-clicking the Start button or the desktop offers: Installed apps, Power options, Event Viewer, System, Device Manager, Network connections, Disk Management, Computer Management, Terminal (in the folder you are viewing; the Admin one makes Windows ask first), Task Manager, Windows Settings, Run, Display settings, Personalize.

**Home and This PC** — Home shows *Frequent folders* (folders Windows sees you open often, minus the pinned and personal folders, which are shortcuts in the navigation pane) and *Recent* files, filtered by type with the chips under the title (Documents, Spreadsheets, Presentations, PDF, Pictures, Drawings). This PC shows *Devices and drives* (each drive with its Windows icon, a usage bar and "x GB free of y GB") and, when there are any, *Network locations*; the known folders are on Home and in the navigation pane, as in Windows 11. Both pages and the navigation pane use the same icons File Explorer shows. Choose the start page in Settings › General › Open the app at.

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

**Copy, move and delete window** — large jobs open their own window with the speed and its chart, data, file count, elapsed and remaining time, and the list of files; jobs that finish at once open no window. It has *Pause* and *Cancel*; × only minimizes it while a job is running. Closing AI File Manager does not stop the job, and it can still be undone after reopening. When a file fails, choose Try again, Skip, Skip all errors or Stop. Jobs on the same drive wait in line, jobs on different drives run side by side. Copying to and from a phone uses the Windows window.

**Deleting where there is no Recycle Bin** (USB, memory card, network drive) — Delete asks to delete permanently right away, like File Explorer.

**Phones and cameras** — plug in the cable, unlock the device and choose "File transfer" in its USB notification; it shows in This PC. Browse, copy and move both ways, rename, create folders and delete as in any folder. Deleting on a device is permanent, so the app always asks first; there is no undo and no thumbnails; opening a file opens a read-only copy on the PC; the search box only filters the open folder.

**ZIP** — select items, "…" › Compress to ZIP file (creates the .zip next to them and starts renaming). Select a .zip, "…" › Extract all (each archive into a new folder of the same name next to it). Both can be undone.

**Settings** — the gear button at the right end of the command bar opens the Settings page in a tab; pressed again while that page is shown, it closes the tab and goes back to the tab you were on.

**Interface scale** — Settings › Appearance › Interface scale sets the size of text, icons and controls in this app only. *Follow Windows* (the default) uses the display scale set in Windows Settings › System › Display; if that looks too small or too large here, pin a size from 100% to 250%. The change applies at once, without a restart. The app also follows "Text size" in Windows Accessibility. With large text or a narrow window the interface rearranges itself instead of cutting text: a long row of choices folds into a drop-down, the control of a Settings card moves under its text, the address bar folds the leading folders into "…".

**Folder options** — the switches of File Explorer's Folder Options live in Settings, in the group they belong to; the search box of Settings finds them by name. *General*: single-click to open an item (Ctrl / Shift still select), show the status bar. *Appearance*: full path in the tab title. *Files and folders*: hide protected operating system files, colour the names of compressed or encrypted NTFS files, file-type icon on thumbnails, pop-up description for items (type, size, dates; for folders also their size), preview documents in the preview pane, typing in the list selects the item or goes to the search box. *Navigation pane*: hide empty drives, show drive letters, show This PC, show Network. *Search*: don't use the index for file names, include system folders, always search file names and contents. Settings › Advanced › *Restore default folder options* puts them all back to the Windows defaults. Not carried over because they do not apply here: always show menus, separate process, sharing wizard, sync provider notifications.

**Views** — the View button: Details, Compact details, Large / Medium / Small icons, List, Tiles; Ctrl+Shift+1…8 like File Explorer; Ctrl+mouse wheel changes size. View › Show: item check boxes, file name extensions, hidden items, details pane. Sort › More…: pick from every Windows property (authors, album, camera model…) to sort, group and show as columns. Sort › Group by: none, name, date modified, type, size, date created; click a group header to collapse it. In Details, right-click the header to choose and reorder columns, drag header edges to resize, Ctrl+numpad plus fits all columns. Layout, sorting and grouping are remembered per folder.

**Tabs and sessions** — Ctrl+T new tab, Ctrl+W close, Ctrl+Tab / Ctrl+Shift+Tab cycle, Ctrl+1…8 go to tab N, Ctrl+9 last tab, Ctrl+Shift+T reopens the tab closed last; drag tabs to reorder. The broom button next to + (or right-click a tab › *Close duplicate tabs*) closes tabs open at the same address and keeps one. Middle-click a folder (in any view, the navigation pane or the address bar), or select folders and press Ctrl+Enter, to open them in background tabs; middle-click a tab to close it. Tabs, the active tab and split view are restored on restart; change in Settings › General › On reopen (previous tabs / Home). The Settings tab always has one pane; split view does not apply to it.

**Address bar** — the arrow after each segment lists its subfolders; the first arrow opens Home, known folders, This PC and drives; the "…" segment shows hidden segments. Click empty space, Alt+D, Ctrl+L or F4 to type; suggestions appear (↑ ↓ choose, Tab accepts and keeps typing, Enter goes, Esc cancels). Accepts normal and relative paths, `\\server\share`, `%VARIABLES%` (e.g. `%TEMP%`), `shell:` names (e.g. `shell:Downloads`), file paths (opens the containing folder and selects the file) and the commands `cmd`, `powershell`, `wt` (opened in the current folder).

## Keyboard shortcuts

Press F1 (or Settings › Advanced › Keyboard shortcuts) for the full list. Most used:

| Keys | Action |
|---|---|
| Ctrl+Shift+N | New folder |
| F2 | Rename (Enter accepts, Esc cancels) |
| Ctrl+X / C / V | Cut / Copy / Paste (clipboard shared with File Explorer) |
| Delete | Move to Recycle Bin |
| Shift+Delete | Delete permanently (asks again; **cannot be undone**) |
| Ctrl+Z / Ctrl+Y | Undo / Redo |
| Ctrl+A | Select all; Ctrl+click / Shift+click add / select a range |
| Drag from empty space | Select several items; hold Shift to add, Ctrl to toggle |
| Ctrl+Shift+C | Copy path |
| Alt+Enter | Properties |
| Alt+Left / Right / Up, Backspace | Back / Forward / Up to parent; Backspace = Back |
| Double-click empty space in the list | Back |
| Tab | Switch pane in split view |
| F5 / F11 | Refresh / Full screen |
| Ctrl+N | New window |
| Ctrl+Shift+T | Reopen the tab closed last |
| Ctrl+Enter | Open the selected folder in a background tab |
| Ctrl+B | Show / hide the navigation pane |
| Alt+Q | Navigation pane: Quick access ↔ Folder tree |
| Alt+S | Split view on / off |
| Alt+P / Alt+A | Open / close the Preview pane / the Agent pane |
| Ctrl+comma | Open / close Settings |

**Mouse** — middle-click a folder for a background tab, middle-click a tab to close it; the Back / Forward buttons of a mouse work anywhere in the window; Ctrl + mouse wheel changes the size of the view (Content, Tiles, Details, List, then small to extra large icons).

**Touchpad (laptops)** — two-finger scrolling is smooth, pixel by pixel; pinching or stretching two fingers changes the size of the view like Ctrl + mouse wheel; a two-finger tap is a right-click. A touchpad has no middle button, so everything a middle-click does has another way: Ctrl+Enter or right-click › *Open in new tab* to open a tab, the × or Ctrl+W to close one. For a real middle-click: Windows Settings › Bluetooth & devices › Touchpad › Three-finger gestures › Taps › *Middle mouse button*. Three- and four-finger swipes belong to Windows (switching windows and desktops); an app does not receive them.

## Not in this version

- File commands directly on "This PC" search results (open the containing folder first).
