#!/usr/bin/env python3
"""画 MyAPIGW 的图标。

**为什么是脚本画的，而不是一张图。** 图标是构建产物的一部分 —— 尺寸、颜色、
形状都要能复现，不能靠"谁手上有那张 png"。

**形状**：一块 macOS 样子的圆角方块（squircle），中间一个盾牌，
盾牌上开一个锁孔。
- 盾牌 = 安全（审计 + 策略）
- 锁孔 = 闸（数据面直转的那道门）

**为什么锁孔是镂空的**：16 像素的托盘图标上，实心的形状会糊成一团；
镂空让它在最小的时候也有结构。

用法：
    python3 tools/make-icon.py app/src-tauri/icons/source.png
    npm --prefix app run tauri icon app/src-tauri/icons/source.png
"""

import math
import sys

from PIL import Image, ImageDraw, ImageFilter

SIZE = 1024
BG_TOP = (31, 111, 235, 255)  # #1f6feb
BG_BOTTOM = (11, 42, 92, 255)  # #0b2a5c
SHIELD_TOP = (236, 244, 255, 255)
SHIELD_BOTTOM = (168, 205, 250, 255)


def squircle(size: int, radius: int) -> Image.Image:
    """macOS 那种圆角方块。"""
    mask = Image.new("L", (size, size), 0)
    ImageDraw.Draw(mask).rounded_rectangle(
        (0, 0, size - 1, size - 1), radius=radius, fill=255
    )
    return mask


def background(size: int) -> Image.Image:
    """底：从上到下渐变的圆角方块。"""
    gradient = Image.new("RGBA", (1, size))
    for y in range(size):
        t = y / (size - 1)
        gradient.putpixel(
            (0, y),
            tuple(
                round(a + (b - a) * t) for a, b in zip(BG_TOP, BG_BOTTOM)
            ),
        )
    image = gradient.resize((size, size))
    image.putalpha(squircle(size, int(size * 0.2237)))
    return image


def shield_points(cx: float, top: float, width: float, height: float):
    """盾牌轮廓：上面是平的（略带弧），下面是尖的。"""
    half = width / 2
    left, right = cx - half, cx + half
    shoulder = top + height * 0.58
    points = []

    # 上边：从左到右，带一点向上的弧。
    for i in range(41):
        t = i / 40
        x = left + width * t
        y = top + math.sin(t * math.pi) * height * 0.012
        points.append((x, y))

    # 右边：从肩往下收到尖。
    for i in range(41):
        t = i / 40
        # 二次贝塞尔：从 (right, shoulder) 到 (cx, top+height)，控制点 (right, shoulder+height*0.30)
        p0 = (right, shoulder)
        p1 = (right, shoulder + height * 0.30)
        p2 = (cx, top + height)
        x = (1 - t) ** 2 * p0[0] + 2 * (1 - t) * t * p1[0] + t**2 * p2[0]
        y = (1 - t) ** 2 * p0[1] + 2 * (1 - t) * t * p1[1] + t**2 * p2[1]
        points.append((x, y))

    # 左边：镜像回来。
    for i in range(41):
        t = 1 - i / 40
        p0 = (left, shoulder)
        p1 = (left, shoulder + height * 0.30)
        p2 = (cx, top + height)
        x = (1 - t) ** 2 * p0[0] + 2 * (1 - t) * t * p1[0] + t**2 * p2[0]
        y = (1 - t) ** 2 * p0[1] + 2 * (1 - t) * t * p1[1] + t**2 * p2[1]
        points.append((x, y))

    return points


def shield(size: int) -> Image.Image:
    """盾牌，带一个镂空的锁孔。"""
    mask = Image.new("L", (size, size), 0)
    draw = ImageDraw.Draw(mask)

    width = size * 0.50
    height = size * 0.60
    cx = size / 2
    top = size * 0.22

    draw.polygon(shield_points(cx, top, width, height), fill=255)

    # 锁孔：一个圆 + 下面一道竖槽，镂空。
    hole = Image.new("L", (size, size), 0)
    hole_draw = ImageDraw.Draw(hole)
    hole_cx = cx
    hole_cy = top + height * 0.42
    hole_r = size * 0.072
    hole_draw.ellipse(
        (hole_cx - hole_r, hole_cy - hole_r, hole_cx + hole_r, hole_cy + hole_r),
        fill=255,
    )
    slot_w = size * 0.052
    slot_top = hole_cy
    slot_bottom = hole_cy + size * 0.115
    hole_draw.rounded_rectangle(
        (hole_cx - slot_w / 2, slot_top, hole_cx + slot_w / 2, slot_bottom),
        radius=slot_w / 2,
        fill=255,
    )
    mask = Image.composite(Image.new("L", (size, size), 0), mask, hole)

    # 盾牌本身的渐变。
    gradient = Image.new("RGBA", (1, size))
    for y in range(size):
        t = y / (size - 1)
        gradient.putpixel(
            (0, y),
            tuple(
                round(a + (b - a) * t) for a, b in zip(SHIELD_TOP, SHIELD_BOTTOM)
            ),
        )
    shield = gradient.resize((size, size))
    shield.putalpha(mask)
    return shield


def main() -> None:
    out = sys.argv[1] if len(sys.argv) > 1 else "app/src-tauri/icons/source.png"

    image = background(SIZE)
    image.alpha_composite(shield(SIZE))

    # 一点点内阴影，让方块看起来不是平的。
    shadow = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
    ImageDraw.Draw(shadow).rounded_rectangle(
        (0, int(SIZE * 0.06), SIZE - 1, SIZE - 1), radius=int(SIZE * 0.2237), fill=(0, 0, 0, 70)
    )
    shadow = shadow.filter(ImageFilter.GaussianBlur(24))
    shadow.putalpha(
        Image.composite(
            shadow.getchannel("A"),
            Image.new("L", (SIZE, SIZE), 0),
            Image.new("L", (SIZE, SIZE), 0),
        )
    )
    composed = Image.alpha_composite(shadow, image)
    composed.save(out)
    print(f"wrote {out} ({SIZE}x{SIZE})")


if __name__ == "__main__":
    main()
