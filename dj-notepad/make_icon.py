from PIL import Image, ImageDraw, ImageFont
S = 256
im = Image.new("RGBA", (S, S), (0, 0, 0, 0))
d = ImageDraw.Draw(im)
d.rounded_rectangle([8, 8, 248, 248], radius=44, fill=(255, 246, 224, 255),
                    outline=(160, 120, 60, 255), width=6)
d.rounded_rectangle([8, 8, 248, 74], radius=44, fill=(237, 230, 218, 255))
d.rectangle([8, 44, 248, 74], fill=(237, 230, 218, 255))
d.line([8, 74, 248, 74], fill=(160, 150, 135, 255), width=4)
try:
    font = ImageFont.truetype("arialbd.ttf", 118)
except Exception:
    font = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", 118)
d.text((128, 168), "Dj", font=font, fill=(172, 43, 37, 255), anchor="mm")
im.save("src/app.ico", sizes=[(16,16),(24,24),(32,32),(48,48),(64,64),(128,128),(256,256)])
print("src/app.ico written")
