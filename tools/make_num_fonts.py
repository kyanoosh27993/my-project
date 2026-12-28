#!/usr/bin/env python3
"""تولید فونت‌های «Num» — نسخهٔ مشتق‌شدهٔ وزیرمتن که در آن رقم‌های ASCII (U+0030..0039)
به گلیف رقم‌های فارسی (U+06F0..U+06F9) نگاشت شده‌اند.

چرا؟ موتور متن egui (harfrust) متنِ فقط-رقمیِ فارسی را RTL حدس می‌زند و کل رشته را معکوس
می‌کند (شواهد: آزمایشگاه متن، پراب P1..P9). اگر همان ارقام را به‌صورت ASCII به شکل‌دهنده
بدهیم، جهت LTR تضمینی است؛ و با این فونت مشتق‌شده گلیف‌ها همچنان رقم فارسی هستند.
در نتیجه «۱۴۰۳/۰۵/۱۲» و «۵٬۰۰۰٬۰۰۰» همیشه درست و به ترتیب منطقی نمایش داده می‌شوند.
ارقام این فونت «جدولی» (هم‌عرض) هستند تا مبالغ و تاریخ‌ها در ستون‌ها مرتب باشند.

استفاده: python3 tools/make_num_fonts.py  (در ریشهٔ مخزن)
"""
import sys
from pathlib import Path

from fontTools.ttLib import TTFont

ROOT = Path(__file__).resolve().parent.parent
FONT_DIR = ROOT / "assets" / "fonts"
SOURCES = ["Vazirmatn-Regular.ttf", "Vazirmatn-Bold.ttf"]


def derive(src: Path, dst: Path) -> None:
    font = TTFont(src)
    cmap = font.getBestCmap()
    missing = [d for d in range(10) if (0x06F0 + d) not in cmap]
    if missing:
        sys.exit(f"{src.name}: Persian digit glyphs missing: {missing}")

    # ۱) ارقام فارسی هم‌عرضِ رقم‌های جدولی ASCII فونت اصلی می‌شوند (قبل از نگاشت خوانده می‌شود)
    hmtx = font["hmtx"]
    tab = max(hmtx[cmap[0x30 + d]][0] for d in range(10))
    for d in range(10):
        g = cmap[0x06F0 + d]
        hmtx[g] = (tab, hmtx[g][1])

    # ۲) رقم ASCII → گلیف رقم فارسی (همهٔ زیرجدول‌های cmap)
    #    و جداکننده‌ها: ',' → ٬ (هزارگان)، '.' → ٫ (اعشار)، '%' → ٪ (درصد)
    #    (این نویسه‌های ASCII در قطعهٔ LTR عددی جهت درست دارند و اکنون شکل فارسی دارند)
    for table in font["cmap"].tables:
        for d in range(10):
            table.cmap[0x30 + d] = cmap[0x06F0 + d]
        if 0x066C in cmap and 0x2C in table.cmap:
            table.cmap[0x2C] = cmap[0x066C]
        if 0x066B in cmap and 0x2E in table.cmap:
            table.cmap[0x2E] = cmap[0x066B]
        if 0x066A in cmap and 0x25 in table.cmap:
            table.cmap[0x25] = cmap[0x066A]

    # ۳) نام خانواده — نام PostScript (6) و Identifiers نمی‌توانند فاصله داشته باشند
    suffix = "Num" if "Regular" in src.name else "Num"
    for rec in font["name"].names:
        if not rec.isUnicode():
            continue
        if rec.nameID in (1, 4, 16):
            rec.string = (rec.toUnicode() + " Num").encode("utf_16_be")
        elif rec.nameID in (3, 6):
            base = "VazirmatnNum" + ("-Bold" if "Bold" in src.name else "-Regular")
            rec.string = (f"{base};UF;TR;GPOS" if rec.nameID == 3 else base).encode("utf_16_be")

    font.save(dst)
    print(f"{dst.name}: {dst.stat().st_size:,} bytes")


def main() -> None:
    for s in SOURCES:
        src = FONT_DIR / s
        if not src.exists():
            sys.exit(f"missing source font: {src}")
        derive(src, FONT_DIR / (src.stem + "-Num.ttf"))


if __name__ == "__main__":
    main()
