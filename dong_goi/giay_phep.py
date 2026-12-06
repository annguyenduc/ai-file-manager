"""Sinh GIAY_PHEP_BEN_THU_BA.txt từ `cargo metadata` (không cần công cụ cargo nào khác).

Đi theo cây phụ thuộc thường (bỏ build-dependencies, dev-dependencies) của crate giao_dien
cho đích x86_64-pc-windows-msvc, liệt kê từng crate bên thứ ba (tên, phiên bản, giấy phép,
nguồn) rồi chép nguyên văn các tệp giấy phép có trong mã nguồn của crate (LICENSE*, COPYING*,
NOTICE*), gộp các văn bản giống hệt nhau.

Chạy (trong thư mục ung_dung): python dong_goi\\giay_phep.py <tệp ra>
"""
import hashlib
import json
import os
import subprocess
import sys

DICH = "x86_64-pc-windows-msvc"
GOC = "giao_dien"


def main():
    ra = sys.argv[1] if len(sys.argv) > 1 else "GIAY_PHEP_BEN_THU_BA.txt"
    md = json.loads(
        subprocess.run(
            ["cargo", "metadata", "--format-version", "1", "--filter-platform", DICH, "--locked"],
            check=True,
            capture_output=True,
        ).stdout
    )
    goi = {p["id"]: p for p in md["packages"]}
    thanh_vien = set(md["workspace_members"])
    nut = {n["id"]: n for n in md["resolve"]["nodes"]}
    dau = next(i for i in thanh_vien if goi[i]["name"] == GOC)

    # Duyệt cây: chỉ cạnh phụ thuộc thường.
    da_tham, ngan_xep = set(), [dau]
    while ngan_xep:
        i = ngan_xep.pop()
        if i in da_tham:
            continue
        da_tham.add(i)
        for d in nut[i]["deps"]:
            if any(k["kind"] is None for k in d["dep_kinds"]):
                ngan_xep.append(d["pkg"])

    ben_ngoai = sorted((goi[i] for i in da_tham if i not in thanh_vien), key=lambda p: (p["name"].lower(), p["version"]))
    van_ban = {}  # băm -> (nội dung, [crate])
    dong = [
        "GIẤY PHÉP CỦA PHẦN MỀM BÊN THỨ BA",
        "Quản lý tệp 1.0.0",
        "",
        "Tệp quanlytep.exe được biên dịch từ mã nguồn của dự án cùng các thư viện Rust dưới đây",
        f"(cây phụ thuộc thường của crate `{GOC}`, đích {DICH}, sinh tự động từ `cargo metadata`).",
        "Thư viện proc-macro chỉ chạy lúc biên dịch cũng được liệt kê cho đủ.",
        "",
        "LƯU Ý VỀ SLINT: các crate slint, i-slint-* dùng giấy phép ba lựa chọn",
        "(GPL-3.0-only, Slint Royalty-free 2.0, hoặc giấy phép thương mại Slint Software 3.0).",
        "Bản này dùng theo Slint Royalty-free 2.0; huy hiệu ghi công ở https://github.com/gabeohp91/ai-file-manager",
        "",
        f"Số thư viện: {len(ben_ngoai)}",
        "",
        "=" * 78,
        "DANH SÁCH",
        "=" * 78,
    ]
    for p in ben_ngoai:
        nguon = p.get("repository") or p.get("homepage") or ""
        gp = p.get("license") or (f"tệp {p['license_file']}" if p.get("license_file") else "không ghi")
        dong.append(f"{p['name']} {p['version']}  |  {gp}" + (f"  |  {nguon}" if nguon else ""))
        thu_muc = os.path.dirname(p["manifest_path"])
        for ten in sorted(os.listdir(thu_muc)):
            tl = ten.lower()
            if tl.startswith(("license", "licence", "copying", "notice")) and os.path.isfile(os.path.join(thu_muc, ten)):
                try:
                    nd = open(os.path.join(thu_muc, ten), encoding="utf-8", errors="replace").read().strip()
                except OSError:
                    continue
                k = hashlib.sha256(nd.encode()).hexdigest()
                van_ban.setdefault(k, (nd, []))[1].append(f"{p['name']} {p['version']} ({ten})")
    dong += ["", "=" * 78, "VĂN BẢN GIẤY PHÉP (nguyên văn từ mã nguồn các crate, gộp văn bản trùng)", "=" * 78]
    for nd, ds in sorted(van_ban.values(), key=lambda v: v[1][0].lower()):
        dong += ["", "-" * 78, "Áp dụng cho: " + ", ".join(ds), "-" * 78, "", nd]
    with open(ra, "w", encoding="utf-8", newline="\r\n") as f:
        f.write("\n".join(dong) + "\n")

    # Tóm tắt các giấy phép cho người đóng gói kiểm.
    dem = {}
    for p in ben_ngoai:
        dem.setdefault(p.get("license") or "?", []).append(p["name"])
    for gp, ds in sorted(dem.items(), key=lambda x: -len(x[1])):
        print(f"{len(ds):4}  {gp}" + (f"   [{', '.join(sorted(set(ds))[:6])}{'…' if len(set(ds)) > 6 else ''}]" if len(ds) < 12 else ""))
    print("tong", len(ben_ngoai), "van_ban", len(van_ban))


if __name__ == "__main__":
    main()
