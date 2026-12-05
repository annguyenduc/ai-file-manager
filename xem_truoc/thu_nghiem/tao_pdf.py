# tao_pdf.py <thư mục ra> · Sinh 4 PDF giả khổ A4 bằng reportlab để đo hình trang đầu.
# p1 chữ 1 trang; p2 véc-tơ 2000 nét; p3 véc-tơ 20000 nét; p4 chữ 5 trang.
# Hạt giống cố định nên lần nào chạy cũng ra cùng nội dung. Không nhúng ảnh.
import os
import random
import sys
from reportlab.lib.pagesizes import A4
from reportlab.pdfgen import canvas

W, H = A4
CHU = 'Lorem ipsum dolor sit amet consectetur adipiscing elit sed do eiusmod tempor'.split()


def trang_chu(c, rd):
    c.setFont('Helvetica', 10)
    y = H - 50
    while y > 40:
        c.drawString(40, y, ' '.join(rd.choice(CHU) for _ in range(14)))
        y -= 13


def trang_vecto(c, rd, so):
    c.setLineWidth(0.3)
    for i in range(so):
        c.setStrokeColorRGB(rd.random(), rd.random(), rd.random())
        x, y = rd.uniform(0, W), rd.uniform(0, H)
        if i % 3 == 0:
            c.line(x, y, rd.uniform(0, W), rd.uniform(0, H))
        elif i % 3 == 1:
            c.circle(x, y, rd.uniform(1, 30), stroke=1, fill=0)
        else:
            c.setFillColorRGB(rd.random(), rd.random(), rd.random())
            c.rect(x, y, rd.uniform(2, 40), rd.uniform(2, 40), stroke=1, fill=1)


def tao(ten, cac_trang, ra):
    rd = random.Random(20261203)
    c = canvas.Canvas(os.path.join(ra, ten), pagesize=A4)
    for t in cac_trang:
        t(c, rd)
        c.showPage()
    c.save()


ra = sys.argv[1]
os.makedirs(ra, exist_ok=True)
tao('p1_chu.pdf', [trang_chu], ra)
tao('p2_vecto_2000.pdf', [lambda c, rd: trang_vecto(c, rd, 2000)], ra)
tao('p3_vecto_20000.pdf', [lambda c, rd: trang_vecto(c, rd, 20000)], ra)
tao('p4_chu_5tr.pdf', [trang_chu] * 5, ra)
