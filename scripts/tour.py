import json
import subprocess
import sys
from functools import lru_cache
from multiprocessing import Pool
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter, ImageFont

WIDTH, HEIGHT = 1440, 960
CARD = (1120, 700)
CARD_TOP = 216
RATE = 30
FADE = 0.4
SHOTS = Path("target/tour")
IMAGES = Path("img")
WHITE = (245, 246, 250)
MUTED = (164, 170, 186)
WHOLE = (0.5, 0.5, 1.0)

# Cell rasterization metrics (2x retina crispness, matching MonoGit)
CELL_W = 14
CELL_H = 26
FONT_SIZE = 20
PAD_X = 20
PAD_Y = 14
TITLEBAR_H = 44

SCENES = [
    ("intro", 2.4, "MonoBox", "Docker & Podman container dashboard for your terminal", None, WHOLE, WHOLE),
    ("dashboard", 4.0, "All your containers at a glance", "Compose stacks, health badges, live CPU/Mem & recent logs", None, WHOLE, (0.5, 0.44, 1.10)),
    ("logs", 3.6, "Live log streaming & search", "Real-time follow, severity highlighting & instant regex search", None, WHOLE, (0.56, 0.46, 1.14)),
    ("inspect", 3.2, "Structured & Raw JSON inspect", "Networks, mounts, health probes & one-key JSON toggle", None, WHOLE, (0.5, 0.46, 1.12)),
    ("env", 3.0, "Environment & secret masking", "Auto-mask sensitive credentials with one-key toggle", None, WHOLE, (0.5, 0.46, 1.12)),
    ("metrics", 2.8, "Live resource history graphs", "Track CPU and memory utilization over time", None, WHOLE, (0.5, 0.48, 1.12)),
    ("confirm", 2.4, "Safe by default", "Every destructive container action asks for confirmation first", None, WHOLE, (0.5, 0.5, 1.12)),
    ("settings", 3.2, "8 curated dark themes", "Tokyo Night, Catppuccin Mocha, Rose Pine, Dracula & more", None, WHOLE, (0.5, 0.44, 1.12)),
    ("shortcuts", 2.6, "Built-in shortcut reference", "Press ? anywhere to search every keybinding", None, WHOLE, (0.5, 0.46, 1.08)),
    ("outro", 2.4, "Fast. Safe. Zero telemetry.", "Built in Rust with Ratatui, Crossterm & Tokio", None, WHOLE, WHOLE),
]

SYMBOL_GLYPHS = set("⎇⚙⊘◑№⚠↵●○✓✗✖↑↓←→▸▾▶➔⏱≡⇣◷⏸⏳▁▂▃▄▅▆▇█▓░■□")


@lru_cache
def ui_font(size, weight):
    face = ImageFont.truetype("/System/Library/Fonts/SFNS.ttf", size)
    face.set_variation_by_name(weight)
    return face


@lru_cache
def mono_font(size, bold=False):
    face = ImageFont.truetype("/System/Library/Fonts/SFNSMono.ttf", size)
    try:
        face.set_variation_by_name("Bold" if bold else "Regular")
    except Exception:
        pass
    return face


@lru_cache
def fallback_font(size):
    return ImageFont.truetype("/System/Library/Fonts/Menlo.ttc", size, index=0)


@lru_cache
def emoji_font():
    return ImageFont.truetype("/System/Library/Fonts/Apple Color Emoji.ttc", 32)


@lru_cache(maxsize=64)
def render_emoji_bitmap(sym, target_h):
    canvas = Image.new("RGBA", (44, 44), (0, 0, 0, 0))
    draw = ImageDraw.Draw(canvas)
    try:
        draw.text((4, 4), sym, font=emoji_font(), embedded_color=True)
    except Exception:
        return None
    bbox = canvas.getbbox()
    if not bbox:
        return None
    cropped = canvas.crop(bbox)
    ratio = target_h / max(cropped.height, 1)
    new_w = max(1, int(round(cropped.width * ratio)))
    return cropped.resize((new_w, target_h), Image.LANCZOS)


def is_emoji(sym):
    if not sym:
        return False
    cp = ord(sym[0])
    return cp >= 0x1F300 or cp in (0x26A1, 0x2601, 0x26A0, 0x23F3, 0x23F8, 0x2716)


@lru_cache
def backdrop():
    small = Image.new("RGB", (WIDTH // 8, HEIGHT // 8), (13, 14, 22))
    draw = ImageDraw.Draw(small)
    draw.ellipse((-30, -50, 95, 65), fill=(36, 68, 148))
    draw.ellipse((110, 48, 220, 160), fill=(88, 44, 134))
    draw.ellipse((55, 72, 135, 155), fill=(18, 66, 98))
    return small.filter(ImageFilter.GaussianBlur(24)).resize((WIDTH, HEIGHT), Image.BICUBIC)


@lru_cache
def mask(size, radius):
    big = Image.new("L", (size[0] * 2, size[1] * 2), 0)
    ImageDraw.Draw(big).rounded_rectangle((0, 0, *big.size), radius * 2, fill=255)
    return big.resize(size, Image.LANCZOS)


def dim_rgb(rgb):
    return tuple(max(0, int(c * 0.55)) for c in rgb)


def draw_box_glyph(draw, sym, x, y, w, h, fg):
    cx = x + w // 2
    cy = y + h // 2
    if sym == "─":
        draw.line((x, cy, x + w, cy), fill=fg, width=2)
        return True
    if sym == "━":
        draw.line((x, cy, x + w, cy), fill=fg, width=4)
        return True
    if sym == "│":
        draw.line((cx, y, cx, y + h), fill=fg, width=2)
        return True
    if sym == "┃":
        draw.line((cx, y, cx, y + h), fill=fg, width=4)
        return True
    if sym == "├":
        draw.line((cx, y, cx, y + h), fill=fg, width=2)
        draw.line((cx, cy, x + w, cy), fill=fg, width=2)
        return True
    if sym == "└":
        draw.line((cx, y, cx, cy), fill=fg, width=2)
        draw.line((cx, cy, x + w, cy), fill=fg, width=2)
        return True
    if sym == "▎":
        draw.rectangle((x, y, x + 4, y + h - 1), fill=fg)
        return True
    if sym == "▌":
        draw.rectangle((x, y + 3, x + w // 2, y + h - 4), fill=fg)
        return True
    if sym == "█":
        draw.rectangle((x, y + 2, x + w, y + h - 3), fill=fg)
        return True
    if sym == "╭":
        draw.arc((cx, cy, cx + w, cy + h), 180, 270, fill=fg, width=2)
        return True
    if sym == "╮":
        draw.arc((cx - w, cy, cx, cy + h), 270, 360, fill=fg, width=2)
        return True
    if sym == "╰":
        draw.arc((cx, cy - h, cx + w, cy), 90, 180, fill=fg, width=2)
        return True
    if sym == "╯":
        draw.arc((cx - w, cy - h, cx, cy), 0, 90, fill=fg, width=2)
        return True
    return False


@lru_cache(maxsize=64)
def render_terminal_window(json_path):
    data = json.loads(Path(json_path).read_text())
    cols = data["cols"]
    rows = data["rows"]
    bg = tuple(data["bg"])
    title = data.get("title", "monobox")

    win_w = cols * CELL_W + PAD_X * 2
    win_h = TITLEBAR_H + rows * CELL_H + PAD_Y * 2
    titlebar_bg = tuple(min(255, c + 12) for c in bg)
    border_col = tuple(min(255, c + 36) for c in bg)

    img = Image.new("RGB", (win_w, win_h), bg)
    draw = ImageDraw.Draw(img)

    # macOS-style terminal titlebar
    draw.rectangle((0, 0, win_w, TITLEBAR_H), fill=titlebar_bg)
    draw.line((0, TITLEBAR_H - 1, win_w, TITLEBAR_H - 1), fill=border_col, width=1)
    for idx, color in enumerate([(255, 95, 87), (254, 188, 46), (40, 200, 64)]):
        left = 20 + idx * 24
        draw.ellipse((left, 15, left + 14, 29), fill=color)
    draw.text(
        (win_w / 2, TITLEBAR_H / 2),
        title,
        font=ui_font(15, "Medium"),
        fill=(164, 170, 194),
        anchor="mm",
    )

    f_reg = mono_font(FONT_SIZE, bold=False)
    f_bold = mono_font(FONT_SIZE, bold=True)
    f_fb = fallback_font(FONT_SIZE)

    cells = data["cells"]
    ox = PAD_X
    oy = TITLEBAR_H + PAD_Y

    for r in range(rows):
        row_y = oy + r * CELL_H
        base_idx = r * cols
        for c in range(cols):
            cell = cells[base_idx + c]
            cell_bg = tuple(cell["bg"])
            cell_fg = tuple(cell["fg"])
            if cell["dim"]:
                cell_fg = dim_rgb(cell_fg)
                cell_bg = dim_rgb(cell_bg)
            x = ox + c * CELL_W
            if cell_bg != bg:
                draw.rectangle((x, row_y, x + CELL_W, row_y + CELL_H), fill=cell_bg)

            sym = cell["s"]
            if not sym or sym == " ":
                continue
            if draw_box_glyph(draw, sym, x, row_y, CELL_W, CELL_H, cell_fg):
                continue

            if is_emoji(sym):
                bmp = render_emoji_bitmap(sym, CELL_H - 6)
                if bmp is not None:
                    if cell["dim"]:
                        bmp = bmp.copy()
                        bmp.putalpha(bmp.getchannel("A").point(lambda a: int(a * 0.55)))
                    img.paste(bmp, (x + 1, row_y + 3), bmp)
                    continue

            f = f_bold if cell["bold"] else f_reg
            if sym in SYMBOL_GLYPHS:
                f = f_fb
            draw.text((x + 1, row_y + 2), sym, font=f, fill=cell_fg)

    draw.rectangle((0, 0, win_w - 1, win_h - 1), outline=border_col, width=2)
    return img


@lru_cache
def shots(name):
    return sorted(SHOTS.glob(f"{name}-*.json"))


@lru_cache
def shadow():
    layer = Image.new("L", (WIDTH, HEIGHT + 200), 0)
    left = (WIDTH - CARD[0]) // 2
    ImageDraw.Draw(layer).rounded_rectangle(
        (left, CARD_TOP + 24, left + CARD[0], CARD_TOP + 24 + CARD[1]), 24, fill=195
    )
    return layer.filter(ImageFilter.GaussianBlur(34)).crop((0, 0, WIDTH, HEIGHT))


def eased(value):
    value = min(max(value, 0), 1)
    return value * value * (3 - 2 * value)


def headline(image, title, detail, top, size, visible):
    layer = Image.new("RGBA", image.size, (0, 0, 0, 0))
    draw = ImageDraw.Draw(layer)
    alpha = int(255 * visible)
    draw.text((WIDTH / 2, top), title, font=ui_font(size, "Bold"), fill=(*WHITE, alpha), anchor="mm")
    draw.text(
        (WIDTH / 2, top + size * 0.95),
        detail,
        font=ui_font(int(size * 0.44), "Regular"),
        fill=(*MUTED, alpha),
        anchor="mm",
    )
    image.paste(layer, (0, 0), layer)


def cover(image, title, detail, visible):
    logo_path = IMAGES / "logo.png"
    if logo_path.exists():
        icon = Image.open(logo_path).convert("RGBA")
        side = int(220 + 20 * visible)
        icon = icon.resize((side, side), Image.LANCZOS)
        icon.putalpha(icon.getchannel("A").point(lambda value: int(value * visible)))
        image.paste(icon, ((WIDTH - side) // 2, 370 - side // 2), icon)
        headline(image, title, detail, 590, 78, visible)
    else:
        headline(image, title, detail, 440, 82, visible)


def picture(name, progress, seconds, rate):
    found = shots(name)
    index = int(seconds * rate) % len(found) if rate else int(progress * len(found))
    return render_terminal_window(str(found[min(index, len(found) - 1)]))


def zoomed(shot, start, end, progress):
    amount = eased(progress * 2.4 - 0.25)
    across, down, zoom = (one + (other - one) * amount for one, other in zip(start, end))
    width, height = shot.width / zoom, shot.height / zoom
    left = min(max(across * shot.width - width / 2, 0), shot.width - width)
    top = min(max(down * shot.height - height / 2, 0), shot.height - height)
    return shot.resize(CARD, Image.LANCZOS, (left, top, left + width, top + height))


def frame(job):
    index, number = job
    name, length, title, detail, rate, start, end = SCENES[index]
    seconds = number / RATE
    visible = eased(seconds / FADE) * eased((length - seconds) / FADE)
    image = backdrop().copy()
    if not shots(name):
        cover(image, title, detail, visible)
        return image.tobytes()
    card = zoomed(picture(name, seconds / length, seconds, rate), start, end, seconds / length)
    lift = int(34 * (1 - eased(seconds / FADE)))
    shade = shadow().point(lambda value: int(value * visible))
    image.paste((0, 0, 0), (0, 0), shade)
    outline = mask(CARD, 20).point(lambda value: int(value * visible))
    image.paste(card, ((WIDTH - CARD[0]) // 2, CARD_TOP + lift), outline)
    headline(image, title, detail, 84, 54, visible)
    return image.tobytes()


def still(name, target):
    found = shots(name)
    if not found:
        return
    shot = render_terminal_window(str(found[-1]))
    size = (1400, round(1400 * shot.height / shot.width))
    card = shot.resize(size, Image.LANCZOS)
    image = Image.new("RGBA", size, (0, 0, 0, 0))
    image.paste(card, (0, 0), mask(size, 24))
    image.quantize(220, method=Image.Quantize.FASTOCTREE, dither=Image.Dither.NONE).save(
        IMAGES / f"{target}.png", optimize=True
    )


def ffmpeg(*arguments):
    return ["ffmpeg", "-nostdin", "-v", "error", "-y", *map(str, arguments)]


def main():
    IMAGES.mkdir(parents=True, exist_ok=True)
    film, gif = IMAGES / "demo.mp4", IMAGES / "demo.gif"
    jobs = [
        (index, number)
        for index, scene in enumerate(SCENES)
        for number in range(round(scene[1] * RATE))
    ]
    source = ["-f", "rawvideo", "-pix_fmt", "rgb24", "-s", f"{WIDTH}x{HEIGHT}", "-r", RATE, "-i", "-"]
    command = ffmpeg(
        *source,
        "-c:v", "libx264",
        "-crf", 20,
        "-pix_fmt", "yuv420p",
        "-movflags", "+faststart",
        film,
    )
    command.remove("-nostdin")
    encoder = subprocess.Popen(command, stdin=subprocess.PIPE)
    with Pool(6) as pool:
        for pixels in pool.imap(frame, jobs, chunksize=12):
            encoder.stdin.write(pixels)
    encoder.stdin.close()
    if encoder.wait():
        sys.exit("ffmpeg could not write the film")

    palette = (
        "fps=10,scale=760:-1:flags=lanczos,split[a][b];"
        "[a]palettegen=max_colors=96:stats_mode=diff[p];"
        "[b][p]paletteuse=dither=bayer:bayer_scale=5:diff_mode=rectangle"
    )
    subprocess.run(ffmpeg("-i", film, "-filter_complex", palette, "-loop", 0, gif), check=True)

    for name in ("dashboard", "logs", "inspect", "env", "metrics", "settings", "shortcuts"):
        still(name, name)

    print(f"Generated {film}, {gif}, and PNG stills in {IMAGES}")


if __name__ == "__main__":
    main()
