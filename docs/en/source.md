# Build from source

[← README](../../README.md#english) · [Docs index](../README.md#english)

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

The first release build takes a while. To build files for publishing, use `.\dong_goi\dung_phat_hanh.ps1`: it builds, keeps the folder paths of your PC out of the binaries, then packs them.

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
