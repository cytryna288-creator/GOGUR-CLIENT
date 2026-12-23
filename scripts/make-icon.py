"""Draws the launcher icon (an isometric cube). Usage: python make-icon.py out.png"""
import sys
from PIL import Image, ImageDraw

S = 1024
img = Image.new("RGBA", (S, S), (0, 0, 0, 0))
d = ImageDraw.Draw(img)
d.rounded_rectangle((32, 32, 992, 992), radius=220, fill=(14, 18, 27, 255))
top, left, right, bottom, mid = (512, 190), (232, 352), (792, 352), (512, 838), (512, 514)
d.polygon([top, right, mid, left], fill=(94, 234, 172, 255))
d.polygon([left, mid, bottom, (232, 676)], fill=(30, 150, 110, 255))
d.polygon([mid, right, (792, 676), bottom], fill=(52, 196, 140, 255))
img.save(sys.argv[1])
