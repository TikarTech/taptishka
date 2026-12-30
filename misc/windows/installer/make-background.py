# Regenerates background.png (run from this folder; needs numpy and Pillow).
import numpy as np
from PIL import Image
W,H=1392,864            # 2x of the 696x432 wizard client area
y,x=np.mgrid[0:H,0:W].astype(np.float32); u,v=x/W,y/H
img=np.zeros((H,W,3),np.float32)+np.array([28,28,28],np.float32)   # Fluent dark
def glow(cx,cy,r,col,a):
    global img
    d=((u-cx)*1.611)**2+(v-cy)**2
    m=(np.exp(-d/r**2)*a)[...,None]
    img=img*(1-m)+np.array(col,np.float32)*m
glow(0.00,0.00,0.70,(62,62,66),0.80)   # soft light, top left
glow(1.00,1.05,0.60,(46,46,50),0.60)
rng=np.random.default_rng(1)
img+=rng.uniform(-0.6,0.6,(H,W,1))      # dithering against banding
Image.fromarray(np.clip(img+0.5,0,255).astype(np.uint8)).save('background.png',optimize=True)
