"""Rebuild the indexed LiveArea images with Pillow from the repository root."""
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

ROOT = Path("vita/sce_sys")
AREA = ROOT / "livearea/contents"
AREA.mkdir(parents=True, exist_ok=True)
DARK = "#0c182a"
BLUE = "#41e1fd"
GOLD = "#ffc644"
WHITE = "#f5f9ff"


def save(image, path):
    image.convert("RGB").quantize(colors=240).save(path, optimize=True)


def capsule(size):
    image = Image.new("RGB", (size, size), DARK)
    draw = ImageDraw.Draw(image)
    draw.rounded_rectangle((size*.10, size*.29, size*.90, size*.71), size*.21, WHITE)
    draw.rounded_rectangle((size*.15, size*.34, size*.85, size*.66), size*.16, BLUE)
    draw.rectangle((size*.5, size*.34, size*.70, size*.66), GOLD)
    draw.pieslice((size*.53, size*.34, size*.85, size*.66), -90, 90, GOLD)
    draw.rectangle((size*.475, size*.31, size*.525, size*.69), WHITE)
    return image.rotate(40, resample=Image.Resampling.BICUBIC, fillcolor=DARK)


def label(image, position, size, text, colour):
    font = ImageFont.truetype("content/assets/boogaloo.ttf", size)
    ImageDraw.Draw(image).text(position, text, font=font, fill=colour, anchor="mm")


save(capsule(512).resize((128, 128), Image.Resampling.LANCZOS), ROOT / "icon0.png")
back = Image.new("RGB", (840, 500), DARK)
back.paste(capsule(192), (88, 144))
label(back, (524, 230), 110, "CAPSULE", WHITE)
label(back, (524, 316), 36, "PS VITA", BLUE)
save(back, AREA / "bg.png")
gate = Image.new("RGB", (280, 158), DARK)
label(gate, (140, 78), 62, "CAPSULE", GOLD)
save(gate, AREA / "gate.png")
