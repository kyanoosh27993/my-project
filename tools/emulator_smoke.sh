#!/usr/bin/env bash
# اجرای واقعی APK روی امولاتور اندروید (صدا زده می‌شود از android-emulator-runner؛ خط‌به‌خط اجرا نمی‌شود)
# آرگومان: مسیر APK، [پایداری ثانیه]
set -u
APK="${1:?APK path}"; WAIT="${2:-12}"
OUT_DIR="${3:-.}"
fail() { echo "::error::$*"; exit 1; }

echo "== install: $APK"
adb install -r -t "$APK" || fail "adb install ناموفق"
echo "== start"
adb shell am start -W -n ir.kyanoosh.mghb/ir.kyanoosh.mghb.MghbActivity || fail "am start ناموفق"
sleep "$WAIT"
echo "== alive?"
PID=$(adb shell pidof ir.kyanoosh.mghb || true)
[ -n "$PID" ] || { echo "برنامه زنده نیست (کرش؟)"; adb logcat -d | grep -E "FATAL EXCEPTION|panic|RustStdoutStderr|UnsatisfiedLinkError|mghb|AndroidRuntime" | tail -80; adb logcat -d > "$OUT_DIR/logcat.txt"; fail "APK روی امولاتور کرش کرد"; }
echo "pid=$PID"
adb shell dumpsys window windows 2>/dev/null | grep -E "mCurrentFocus|mFocusedApp" || true
echo "== screencap"
adb exec-out screencap -p > "$OUT_DIR/emulator.png" || fail "screencap ناموفق"
ls -la "$OUT_DIR/emulator.png"
echo "== logcat"
adb logcat -d > "$OUT_DIR/logcat.txt"
if grep -E "FATAL EXCEPTION|UnsatisfiedLinkError|panicked at" "$OUT_DIR/logcat.txt"; then
  grep -E "FATAL EXCEPTION|UnsatisfiedLinkError|panicked at" -A 20 "$OUT_DIR/logcat.txt" | head -60
  fail "کرش/پانیک در لاگ"
fi
echo "== crash log from app (نباید باشد)"
adb shell "run-as ir.kyanoosh.mghb cat files/mghb-crash-log.txt" 2>/dev/null \
  || adb shell "cat /sdcard/Android/data/ir.kyanoosh.mghb/files/mghb-crash-log.txt" 2>/dev/null \
  || echo "(فایل کرش نیست — خوب)"
echo "== renderer lines"
grep -E "mghb-log|رندرکننده|wgpu" "$OUT_DIR/logcat.txt" | head -20 || true
echo "== RENDER CHECK: تصویر باید چندرنگ باشد"
python3 - <<'PY' || fail "screencap تک‌رنگ/خالی است"
import struct, zlib, sys, collections
p = "emulator.png" if __import__('os').path.exists("emulator.png") else sys.argv[1]
d = open(p, 'rb').read()
if d[:8] != b'\x89PNG\r\n\x1a\n': sys.exit('not png')
pos = 8; idat = b''; w = h = 0
while pos < len(d):
    ln, = struct.unpack('>I', d[pos:pos+4]); t = d[pos+4:pos+8]; body = d[pos+8:pos+8+ln]
    if t == b'IHDR': w, h, bd, ct, _, _, il = struct.unpack('>IIBBBBB', body); assert il == 0 and bd == 8, (bd, il)
    if t == b'IDAT': idat += body
    pos += 12 + ln
raw = zlib.decompress(idat); bpp = {2:3, 6:4, 0:1}[ct]; stride = w*bpp + 1
prev = bytearray(w*bpp); colors = collections.Counter()
for y in range(h):
    f = raw[y*stride]; line = bytearray(raw[y*stride+1:(y+1)*stride])
    for i in range(len(line)):
        a = line[i-bpp] if i >= bpp else 0; b = prev[i]; c = prev[i-bpp] if i >= bpp else 0
        if f == 1: line[i] = (line[i] + a) & 255
        elif f == 2: line[i] = (line[i] + b) & 255
        elif f == 3: line[i] = (line[i] + (a+b)//2) & 255
        elif f == 4:
            pa, pb, pc = abs(b-c), abs(a-c), abs(a+b-2*c)
            pr = a if pa <= pb and pa <= pc else (b if pb <= pc else c)
            line[i] = (line[i] + pr) & 255
    if y % 24 == 0:
        for x in range(0, w, 24): colors[tuple(line[x*bpp:(x+1)*bpp])] += 1
    prev = line
print(f"screencap {w}x{h}: {len(colors)} رنگ متمایز (نمونه‌گیری هر ۲۴px)")
sys.exit(0 if len(colors) >= 12 else 'few colors')
PY
echo "== OK: برنامه روی امولاتور زنده و رندر چندرنگ است"
