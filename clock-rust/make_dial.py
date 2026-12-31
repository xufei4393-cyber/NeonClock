from PIL import Image, ImageDraw, ImageFont, ImageFilter
import math

S = 1024
cx = cy = S // 2
r = 430
img = Image.new("RGBA", (S, S), (0, 0, 0, 0))
d = ImageDraw.Draw(img)

# 外圈光晕
for radius, color in [
    (466, (0, 36, 52, 255)),
    (452, (0, 92, 118, 255)),
    (442, (0, 180, 212, 255)),
    (432, (16, 46, 68, 255)),
    (418, (0, 210, 240, 255)),
    (410, (5, 12, 22, 255)),
]:
    d.ellipse((cx-radius, cy-radius, cx+radius, cy+radius), fill=color)

# 径向渐变盘面
steps = 60
for i in range(steps):
    t = i / (steps - 1)
    rr = int(400 * (1 - t))
    col = (
        int(5 + 4 * t),
        int(12 + 20 * t),
        int(22 + 28 * t),
        255,
    )
    d.ellipse((cx-rr, cy-rr, cx+rr, cy+rr), fill=col)

# 细环
for radius, color, width in [
    (398, (0, 150, 185, 180), 2),
    (330, (0, 90, 120, 120), 2),
    (250, (0, 70, 95, 90), 2),
]:
    d.ellipse((cx-radius, cy-radius, cx+radius, cy+radius), outline=color, width=width)

# 60 刻度
for i in range(60):
    a = math.radians(i * 6 - 90)
    major = i % 5 == 0
    r1 = 366 if major else 378
    r2 = 392
    w = 6 if major else 3
    color = (0, 225, 255, 255) if major else (0, 145, 180, 220)
    d.line((cx+math.cos(a)*r1, cy+math.sin(a)*r1,
            cx+math.cos(a)*r2, cy+math.sin(a)*r2), fill=color, width=w)

# 12 个光点
for i in range(12):
    a = math.radians(i * 30 - 90)
    x, y = cx + math.cos(a)*347, cy + math.sin(a)*347
    d.ellipse((x-5, y-5, x+5, y+5), fill=(0, 220, 250, 255))

# 数字
try:
    font = ImageFont.truetype("C:/Windows/Fonts/consola.ttf", 54)
except Exception:
    font = ImageFont.load_default()
for n in range(1, 13):
    a = math.radians(n * 30 - 90)
    x, y = cx + math.cos(a)*300, cy + math.sin(a)*300
    d.text((x, y), str(n), font=font, fill=(190, 245, 255, 255), anchor="mm")

# 中心装饰环
d.ellipse((cx-34, cy-34, cx+34, cy+34), outline=(0, 190, 225, 255), width=5)
d.ellipse((cx-18, cy-18, cx+18, cy+18), fill=(0, 40, 58, 255), outline=(0, 225, 255, 255), width=4)

# 轻微外发光
glow = img.filter(ImageFilter.GaussianBlur(10))
out = Image.new("RGBA", (S, S), (0, 0, 0, 0))
out.alpha_composite(glow)
out.alpha_composite(img)
out.save("clock-rust/assets/dial.png")
# 合成到主窗底色上，输出 1024x1024 顶向下 BGRA，供 Rust 直接 StretchDIBits 缩放绘制
bg = Image.new("RGBA", (S, S), (6, 11, 20, 255))
bg.alpha_composite(out)
r, g, b, a = bg.convert("RGBA").split()
raw = Image.merge("RGBA", (b, g, r, a)).tobytes()
with open("clock-rust/assets/dial.bgra", "wb") as f:
    f.write(raw)
print("saved", out.size, "raw", len(raw))
