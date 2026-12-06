"""Vẽ biểu tượng ứng dụng "Quản lý tệp" (bản 4, 2026-12-06).

Bản 4: giữ ý của bản 3 (thư mục phẳng gần biểu tượng File Explorer của Windows 11, dải màu
xanh ngọc → xanh → tím ở đáy, tia sáng AI) nhưng vẽ lại theo kiểu Fluent:
- lưng và tai chuyển màu hổ phách từ trên xuống, tai có dốc cong thay vì gãy góc;
- tờ giấy có bóng mờ phía dưới, mặt trước chuyển màu vàng sáng → vàng đậm, mép trên sáng;
- dải màu mỏng hơn, có vệt sáng ở mép trên;
- tia sáng bốn cánh cạnh cong (đường astroid) thay cho hình thoi nhọn.
Ở cỡ nhỏ (≤ 24 điểm ảnh) bỏ tờ giấy, dải dày hơn, một tia sáng to để còn nhìn ra.
Bản 2 và bản 3 lưu ở _Archive (gốc dự án).

Vẽ bằng Pillow ở 1024 điểm ảnh rồi thu nhỏ (LANCZOS) cho từng cỡ.
Ra: quanlytep.ico (16, 20, 24, 32, 40, 48, 64, 128, 256, mỗi cỡ một ảnh PNG)
và bieu_tuong_64.png (biểu tượng cửa sổ cho Slint).
Chạy lại: python ve_bieu_tuong.py (trong thư mục res).
"""
import io
import math
import os
import struct

from PIL import Image, ImageChops, ImageDraw, ImageFilter

GOC = 1024
LUNG_TREN, LUNG_DUOI = (0xF4, 0xAE, 0x3F), (0xDB, 0x86, 0x1C)    # lưng + tai
MAT_TREN, MAT_DUOI = (0xFF, 0xDB, 0x6E), (0xFF, 0xBE, 0x2E)      # mặt trước
GIAY_TREN, GIAY_DUOI = (0xFF, 0xFF, 0xFF), (0xEE, 0xF1, 0xF5)
DAI = [(0x12, 0xC2, 0xD0), (0x2F, 0x6C, 0xF6), (0x8B, 0x4C, 0xF2)]  # xanh ngọc → xanh → tím
TRANG = (0xFF, 0xFF, 0xFF)


def mat_na(hinh):
    """Mặt nạ L từ một hàm vẽ (ImageDraw → None)."""
    m = Image.new("L", (GOC, GOC), 0)
    hinh(ImageDraw.Draw(m))
    return m


def doc(tren, duoi, y0, y1):
    """Lớp chuyển màu dọc từ y0 (tren) tới y1 (duoi)."""
    lop = Image.new("RGBA", (GOC, GOC), duoi + (255,))
    d = ImageDraw.Draw(lop)
    for y in range(GOC):
        t = min(1.0, max(0.0, (y - y0) / max(1, y1 - y0)))
        d.line([(0, y), (GOC, y)], fill=tuple(round(tren[i] * (1 - t) + duoi[i] * t) for i in range(3)) + (255,))
    return lop


def ngang3(x0, x1):
    """Lớp chuyển màu ngang ba điểm của dải."""
    lop = Image.new("RGBA", (GOC, GOC), (0, 0, 0, 0))
    d = ImageDraw.Draw(lop)
    for x in range(GOC):
        t = min(1.0, max(0.0, (x - x0) / max(1, x1 - x0)))
        a, b, u = (DAI[0], DAI[1], t * 2) if t < 0.5 else (DAI[1], DAI[2], t * 2 - 1)
        d.line([(x, 0), (x, GOC)], fill=tuple(round(a[i] * (1 - u) + b[i] * u) for i in range(3)) + (255,))
    return lop


def to(anh, lop, m):
    anh.alpha_composite(Image.composite(lop, Image.new("RGBA", (GOC, GOC), (0, 0, 0, 0)), m))


def bong(anh, m, lech, mo, do_dam):
    """Bóng mờ của mặt nạ `m`, dời xuống `lech`."""
    b = m.filter(ImageFilter.GaussianBlur(mo)).point(lambda v: int(v * do_dam))
    lop = Image.new("RGBA", (GOC, GOC), (0x5A, 0x34, 0x00, 0))
    lop.putalpha(ImageChops.offset(b, 0, lech))
    anh.alpha_composite(lop)


def sao(d, cx, cy, r, mau):
    """Tia sáng bốn cánh, cạnh cong vào trong (astroid, hơi phồng ở tâm)."""
    diem = []
    for i in range(240):
        t = 2 * math.pi * i / 240
        c, s = math.cos(t), math.sin(t)
        k = 0.12  # độ phồng
        x = r * (abs(c) ** 3 * (1 - k) + abs(c) * k) * (1 if c >= 0 else -1)
        y = r * (abs(s) ** 3 * (1 - k) + abs(s) * k) * (1 if s >= 0 else -1)
        diem.append((cx + x, cy + y))
    d.polygon(diem, fill=mau)


def ve(nho):
    anh = Image.new("RGBA", (GOC, GOC), (0, 0, 0, 0))
    l, r = (36, 988) if nho else (84, 940)
    tren_mat = 360 if nho else 390
    day = 892 if nho else 884
    bo = 96 if nho else 84

    # Back with its tab: the tab slopes down to the back with a curve.
    # Lưng có tai: tai dốc xuống lưng theo đường cong.
    def lung(d):
        d.rounded_rectangle([l, 132, 440, 330], radius=72, fill=255)
        d.rounded_rectangle([l, 220, r, day - 40], radius=bo, fill=255)
        # Straight left edge where the tab meets the back (no dent between the two rounded corners).
        # Mép trái thẳng chỗ tai nối lưng (không lõm giữa hai góc bo).
        d.rectangle([l, 200, l + 200, 400], fill=255)
        diem = [(360, 132), (430, 132)]
        for i in range(21):
            t = i / 20
            s = (1 - math.cos(math.pi * t)) / 2
            diem.append((430 + 120 * t, 132 + 88 * s))
        diem += [(550, 330), (360, 330)]
        d.polygon(diem, fill=255)
    to(anh, doc(LUNG_TREN, LUNG_DUOI, 132, day), mat_na(lung))

    # Sheet of paper peeking out, with its soft shadow on the front face.
    # Tờ giấy ló ra, có bóng mờ trên mặt trước.
    if not nho:
        giay = mat_na(lambda d: d.rounded_rectangle([168, 268, 856, 560], radius=40, fill=255))
        to(anh, doc(GIAY_TREN, GIAY_DUOI, 268, 560), giay)

    # Front face: soft shadow above it, vertical gradient, bright top edge.
    # Mặt trước: bóng mờ phía trên, chuyển màu dọc, mép trên sáng.
    mat = mat_na(lambda d: d.rounded_rectangle([l, tren_mat, r, day], radius=bo, fill=255))
    bong(anh, mat, -10, 18, 0.35)
    to(anh, doc(MAT_TREN, MAT_DUOI, tren_mat, day), mat)
    vien = ImageChops.subtract(mat, ImageChops.offset(mat, 0, 14))
    to(anh, Image.new("RGBA", (GOC, GOC), (0xFF, 0xEC, 0xA8, 255)), vien)

    # Colour band along the bottom, cut to the front face, with a light line on its top edge.
    # Dải màu dọc đáy, cắt theo mặt trước, mép trên có vệt sáng.
    y0 = 640 if nho else 704
    vung = ImageChops.multiply(mat, mat_na(lambda d: d.rectangle([0, y0, GOC, GOC], fill=255)))
    to(anh, ngang3(l, r), vung)
    sang = ImageChops.multiply(vung, mat_na(lambda d: d.rectangle([0, y0, GOC, y0 + 10], fill=255)))
    to(anh, Image.new("RGBA", (GOC, GOC), (255, 255, 255, 90)), sang)

    # AI sparkle on the band.
    # Tia sáng AI trên dải.
    d = ImageDraw.Draw(anh)
    if nho:
        sao(d, 770, 766, 118, TRANG)
    else:
        sao(d, 776, 794, 92, TRANG)
        sao(d, 660, 762, 40, TRANG + (230,))
    return anh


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
