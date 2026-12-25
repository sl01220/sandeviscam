"""cam.png and shape.png -> assets/cam.bin: width, height, then per pixel r g b a of the camera and cover, colour of its outline."""
from PIL import Image
a,b=[Image.open(f).convert('RGBa').resize((170,110),Image.BOX).convert('RGBA') for f in('cam.png','shape.png')]
x0,y0,x1,y1=a.getbbox(); a,b=a.crop((x0,y0,x1,y1)),b.crop((x0,y0,x1,y1)); w,h=a.size; o=bytearray([w,h])
for p,q in zip(a.getdata(),b.getdata()): o+=bytes([*p,q[3],q[0]*q[3]//255])
open('../assets/cam.bin','wb').write(o); print(w,h,len(o))
