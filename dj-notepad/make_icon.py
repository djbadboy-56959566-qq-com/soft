from PIL import Image, ImageDraw, ImageFont
S = 512
im = Image.new("RGBA", (S, S), (0, 0, 0, 0))
grad = Image.new("RGBA", (S, S))
gd = ImageDraw.Draw(grad)
for y in range(S):  # blue -> orange-red gradient, matches Dj icon
    t = y / S
    gd.line([(0, y), (S, y)],
            fill=(int(37 + 195 * t), int(99 - 6 * t), int(235 - 231 * t), 255))
mask = Image.new("L", (S, S), 0)
ImageDraw.Draw(mask).rounded_rectangle([8, 8, S - 8, S - 8], radius=96, fill=255)
im.paste(grad, (0, 0), mask)
d = ImageDraw.Draw(im)
font = None
for path in ("arialbd.ttf",
             "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
             "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf"):
    try:
        font = ImageFont.truetype(path, 300); break
    except Exception:
        pass
if font is None:
    font = ImageFont.load_default(size=300)
d.text((S // 2 + 6, S // 2 + 10), "Dj", font=font, fill=(0, 0, 0, 90), anchor="mm")
d.text((S // 2, S // 2), "Dj", font=font, fill=(255, 255, 255, 255), anchor="mm")
im.save("src/app.ico", sizes=[(16,16),(24,24),(32,32),(48,48),(64,64),(128,128),(256,256)])
print("src/app.ico written")
