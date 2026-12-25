"""Sandeviscam logo: a camera that leaves a trail of itself. python3 make.py -> SVGs"""
import colorsys
def cam(x,y,s,fill,extra=''):
    return f'<g transform="translate({x} {y}) scale({s}) skewX(-9)" {fill}><path d="M-120-62 h52 l18-34 h84 l18 34 h68 a24 24 0 0 1 24 24 v116 a24 24 0 0 1 -24 24 h-240 a24 24 0 0 1 -24 -24 v-116 a24 24 0 0 1 24 -24z"/>{extra}</g>'
def hexc(h,s=.88,v=1): return '#%02x%02x%02x'%tuple(int(255*c) for c in colorsys.hsv_to_rgb(h%1,s,v))
def icon(n=8,step=27,big=1.28):
    o='<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512"><defs><radialGradient id="l" cx=".38" cy=".35" r=".8"><stop offset="0" stop-color="#d8fff0"/><stop offset=".35" stop-color="#28ff9a"/><stop offset="1" stop-color="#00594a"/></radialGradient></defs><clipPath id="r"><rect width="512" height="512" rx="112"/></clipPath><g clip-path="url(#r)"><rect width="512" height="512" fill="#050807"/>'
    fx,fy=316,264
    for i in range(n,0,-1):
        c=hexc(.44+.075*i); a=1-.09*(i-1)
        o+=cam(fx-i*step,fy,big*(1-.012*i),f'fill="{c}" fill-opacity="{a:.2f}" stroke="#050807" stroke-width="7"')
    lens='<circle cx="8" cy="20" r="62" fill="#050807"/><circle cx="8" cy="20" r="46" fill="url(#l)"/><path d="M8 -4 L18 14 L36 20 L18 26 L8 44 L-2 26 L-20 20 L-2 14z" fill="#050807"/><rect x="82" y="-42" width="32" height="16" rx="8" fill="#ff2d6f"/>'
    return o+cam(fx,fy,big,'fill="#fff" stroke="#050807" stroke-width="9"',lens)+"</g></svg>"
open('icon.svg','w').write(icon())
# simpler for tiny sizes: fewer, wider copies
open('icon-small.svg','w').write(icon(5,40))
# the start screen moves: the camera and its outline apart, half of this size, put together in src/ui.rs
D='<defs>'+icon().split('<defs>')[1].split('</defs>')[0]+'</defs>'; H='<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 340 220">'
open('cam.svg','w').write(H+D+cam(170,124,.98,'fill="#fff" stroke="#050807" stroke-width="9"',icon().split('stroke-width="9"')[1].split('24z"/>')[1].split('</g>')[0])+'</svg>')
open('shape.svg','w').write(H+cam(170,124,.98,'fill="#f00" stroke="#000" stroke-width="7"')+'</svg>')
