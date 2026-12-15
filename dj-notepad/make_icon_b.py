from PIL import Image, ImageDraw
S=512; im=Image.new('RGBA',(S,S),(0,0,0,0)); d=ImageDraw.Draw(im)
teal=(8,145,178,255)
d.rounded_rectangle([70,40,380,472],radius=36,outline=teal,width=34)
d.rectangle([70,40,380,120],fill=teal)
for i,y in enumerate((190,270,350)):
    d.line([(130,y),(320 if i<2 else 260,y)],fill=teal,width=30)
# pencil diagonal
d.polygon([(300,430),(440,290),(480,330),(340,470),(285,485)],fill=teal)
d.polygon([(285,485),(300,430),(340,470)],fill=(255,255,255,255))
im.save('src/app_b.ico',sizes=[(16,16),(24,24),(32,32),(48,48),(64,64),(128,128),(256,256)])
print('src/app_b.ico written')
