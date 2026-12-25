"""Kanit as small greyscale letters for src/ui.rs: height, count, then per letter code, width, offset, advance; then the pixels."""
from PIL import Image,ImageDraw,ImageFont
import os
os.chdir(os.path.dirname(os.path.abspath(__file__)))
def bake(ttf,size,chars,out):
    f=ImageFont.truetype('fonts/'+ttf,size); box=[f.getbbox(c) for c in chars if c!=' ']; top=min(b[1] for b in box); h=max(b[3] for b in box)-top
    head=bytes([h,len(chars)]); px=b''
    for c in chars:
        b=f.getbbox(c); w=max(0,b[2]-b[0]) if c!=' ' else 0; im=Image.new('L',(max(w,1),h)); ImageDraw.Draw(im).text((-b[0],-top),c,255,font=f)
        head+=bytes([ord(c),w,b[0]&255,round(f.getlength(c))]); px+=im.tobytes() if w else b''
    open('../assets/'+out,'wb').write(head+px); print(out,h,len(head+px))
A=''.join(chr(c) for c in range(32,127))
bake('Kanit-SemiBoldItalic.ttf',17,A,'s.fnt'); bake('Kanit-BlackItalic.ttf',25,A,'m.fnt'); bake('Kanit-BlackItalic.ttf',118,'0123456789','x.fnt')
