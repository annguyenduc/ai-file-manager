"""Vẽ biểu tượng ứng dụng "Quản lý tệp" (bản 2).

Bản 1 là một thư mục xanh trơn, nhìn y như biểu tượng thư mục của Windows nên
người dùng tưởng exe "không có biểu tượng". Bản 2 dễ nhận hơn:
- nền ô vuông bo góc, chuyển màu nhấn của token (#1583c9 → #0a5283);
- thư mục trắng ở giữa;
- kính lúp màu hổ phách (màu viền chọn, #f0a050) ở góc phải dưới: tìm nhanh.
Ở cỡ nhỏ (≤ 24 điểm ảnh) bỏ tờ giấy, kính lúp to và dày hơn để còn nhìn ra.

Vẽ bằng Pillow ở 1024 điểm ảnh rồi thu nhỏ (LANCZOS) cho từng cỡ.
Ra: quanlytep.ico (16, 20, 24, 32, 40, 48, 64, 128, 256, mỗi cỡ một ảnh PNG)
và bieu_tuong_64.png (biểu tượng cửa sổ cho Slint).
Chạy lại: python ve_bieu_tuong.py (trong thư mục res).
"""
import io
import os
import struct

from PIL import Image, ImageDraw

GOC = 1024
NEN_TREN = (0x15, 0x83, 0xC9)
NEN_DUOI = (0x0A, 0x52, 0x83)
TRANG = (0xFF, 0xFF, 0xFF)
GIAY = (0xD6, 0xE8, 0xF6)
HO_PHACH = (0xF0, 0xA0, 0x50)
HO_PHACH_DAM = (0xB3, 0x64, 0x0A)


def nen(nho):
    """Ô vuông bo góc, chuyển màu dọc."""
    le = 0 if nho else 24
    bo = 230 if not nho else 260
    mau = Image.new("RGBA", (GOC, GOC))
    for y in range(GOC):
        t = y / (GOC - 1)
        c = tuple(round(NEN_TREN[i] * (1 - t) + NEN_DUOI[i] * t) for i in range(3))
        ImageDraw.Draw(mau).line([(0, y), (GOC, y)], fill=c + (255,))
    mat_na = Image.new("L", (GOC, GOC), 0)
    ImageDraw.Draw(mat_na).rounded_rectangle([le, le, GOC - 1 - le, GOC - 1 - le], radius=bo, fill=255)
    anh = Image.new("RGBA", (GOC, GOC), (0, 0, 0, 0))
    anh.paste(mau, (0, 0), mat_na)
    return anh


def ve(nho):
    anh = nen(nho)
    d = ImageDraw.Draw(anh)
    # Thư mục trắng.
    if nho:
        d.rounded_rectangle([150, 250, 520, 400], radius=60, fill=TRANG)          # tai
        d.rounded_rectangle([150, 320, 874, 800], radius=80, fill=TRANG)          # thân
    else:
        d.rounded_rectangle([190, 250, 500, 380], radius=50, fill=TRANG)          # tai
        d.rounded_rectangle([190, 310, 834, 770], radius=70, fill=GIAY)           # lưng
        d.rounded_rectangle([250, 350, 774, 560], radius=30, fill=TRANG)          # tờ giấy
        d.rounded_rectangle([190, 430, 834, 790], radius=70, fill=TRANG)          # mặt trước
        d.rounded_rectangle([190, 430, 834, 470], radius=20, fill=GIAY)           # nếp gấp
    # Kính lúp hổ phách, góc phải dưới, có viền nền để tách khỏi thư mục.
    cx, cy = (650, 640) if nho else (680, 660)
    r = 210 if nho else 175
    day = 90 if nho else 70
    vien = 34 if nho else 30
    # cán
    can = [(cx + r * 0.62, cy + r * 0.62), (cx + r * 1.45, cy + r * 1.45)]
    d.line(can, fill=NEN_DUOI + (255,), width=day + 2 * vien)
    d.line(can, fill=HO_PHACH_DAM + (255,), width=day)
    # vòng kính
    d.ellipse([cx - r - vien, cy - r - vien, cx + r + vien, cy + r + vien], fill=NEN_DUOI + (255,))
    d.ellipse([cx - r, cy - r, cx + r, cy + r], fill=HO_PHACH + (255,))
    d.ellipse([cx - r + day, cy - r + day, cx + r - day, cy + r - day], fill=(0xFF, 0xF4, 0xE6, 255))
    # Cắt lại theo ô nền (cán kính không tràn ra ngoài góc bo).
    mat_na = nen(nho).split()[3]
    ra = Image.new("RGBA", (GOC, GOC), (0, 0, 0, 0))
    ra.paste(anh, (0, 0), mat_na)
    return ra


def png(anh):
    b = io.BytesIO()
    anh.save(b, format="PNG", optimize=True)
    return b.getvalue()


def main():
    thu_muc = os.path.dirname(os.path.abspath(__file__))
    lon, nho = ve(False), ve(True)
    cac_co = [16, 20, 24, 32, 40, 48, 64, 128, 256]
    anh = {co: png((nho if co <= 24 else lon).resize((co, co), Image.LANCZOS)) for co in cac_co}
    dau = struct.pack("<HHH", 0, 1, len(cac_co))
    vi_tri = 6 + 16 * len(cac_co)
    muc, than = b"", b""
    for co in cac_co:
        nd = anh[co]
        muc += struct.pack("<BBBBHHII", co % 256, co % 256, 0, 0, 1, 32, len(nd), vi_tri + len(than))
        than += nd
    with open(os.path.join(thu_muc, "quanlytep.ico"), "wb") as f:
        f.write(dau + muc + than)
    with open(os.path.join(thu_muc, "bieu_tuong_64.png"), "wb") as f:
        f.write(anh[64])
    print("da_ve", cac_co)


if __name__ == "__main__":
    main()
