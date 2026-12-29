#!/usr/bin/env bash
# اجرای واقعی APK روی امولاتور اندروید (صدا زده می‌شود از android-emulator-runner؛ خط‌به‌خط اجرا نمی‌شود)
# آرگومان: مسیر APK، [حداکثر ثانیه انتظار برای فریم]، [پوشهٔ خروجی]
#
# درسِ اجرای ۲۰۲۶-۱۲-۲۸: «پروسه زنده + PNG چندرنگ» مثبت کاذب داد — eframe بدون android_app
# پنجره نمی‌ساخت، پروندهٔ اپ بی‌پنجره زنده می‌ماند و اسکرین‌شات صفحهٔ خانهٔ لانچر بود.
# حالا تنها گواهِ موفقیت، خط FRAME_OK است که برنامه بعد از ترسیم اولین فریم واقعی می‌نویسد،
# به‌علاوهٔ فوکوس پنجرهٔ اپ و نبودِ خطای JNI/کرش در logcat.
set -u
APK="${1:?APK path}"; MAX_WAIT="${2:-90}"
OUT_DIR="${3:-.}"
PKG="ir.kyanoosh.mghb"
ACT="$PKG/$PKG.MghbActivity"
mkdir -p "$OUT_DIR"
fail() { echo "::error::$*"; adb logcat -d > "$OUT_DIR/logcat.txt" 2>/dev/null || true; exit 1; }

echo "== clear logcat"
adb logcat -c 2>/dev/null || true
echo "== install: $APK"
adb install -r -t "$APK" || fail "adb install ناموفق"
echo "== start"
adb shell am start -W -n "$ACT" || fail "am start ناموفق"

# --- انتظار برای اولین فریم واقعی (بدون آن، هر چیز دیگری بی‌معناست) ---
PID=""
FRAME_LINE=""
t0=$(date +%s)
while :; do
  PID=$(adb shell pidof "$PKG" 2>/dev/null | tr -d '\r ')
  if [ -z "$PID" ]; then
    echo "برنامه زنده نیست (کرش؟)"
    adb logcat -d | grep -E "FATAL EXCEPTION|panicked at|RustStdoutStderr|UnsatisfiedLinkError|AndroidRuntime" | tail -120
    fail "APK روی امولاتور کرش کرد (pidof خالی)"
  fi
  FRAME_LINE=$(adb logcat -d 2>/dev/null | grep -E "mghb-log: FRAME_OK" | tail -1)
  if [ -n "$FRAME_LINE" ]; then break; fi
  if [ $(( $(date +%s) - t0 )) -ge "$MAX_WAIT" ]; then
    echo "== mghb-log lines:"; adb logcat -d | grep -E "mghb-log" | tail -40
    fail "FRAME_OK در $MAX_WAIT ثانیه نیامد — پنجره/رندر ساخته نشد"
  fi
  sleep 3
done
echo "== FRAME_OK ✓ pid=$PID"
echo "$FRAME_LINE"

# --- پایداری: چند ثانیه بعد از فریم هم زنده بماند ---
sleep 6
PID2=$(adb shell pidof "$PKG" 2>/dev/null | tr -d '\r ')
[ -n "$PID2" ] || { adb logcat -d | grep -E "FATAL EXCEPTION|panicked at|RustStdoutStderr" | tail -80; fail "برنامه بعد از فریم اول کرش کرد"; }
echo "pid after settle: $PID2"

# --- خطاهای قطعی در logcat ---
adb logcat -d > "$OUT_DIR/logcat.txt"
if grep -qE "FATAL EXCEPTION|UnsatisfiedLinkError|panicked at|No implementation found" "$OUT_DIR/logcat.txt"; then
  echo "== خطاهای logcat:"; grep -E "FATAL EXCEPTION|UnsatisfiedLinkError|panicked at|No implementation found" -A 12 "$OUT_DIR/logcat.txt" | head -80
  fail "کرش/پانیک/خطای JNI در logcat"
fi
if grep -qE "mghb-log: خطای اجرای اندروید" "$OUT_DIR/logcat.txt"; then
  fail "خطای اجرای اندروید (هر دو رندرکننده شکست خوردند)"
fi

# --- پنجرهٔ اپ باید فوکوس داشته باشد (نه لانچر/صفحهٔ خالی) ---
echo "== focus"
FOCUS=$(adb shell dumpsys window 2>/dev/null | grep -E "mCurrentFocus|mFocusedApp" | head -3)
echo "$FOCUS"
echo "$FOCUS" | grep -q "$PKG" || fail "پنجرهٔ اپ فوکوس ندارد (شاید لانچر/اسپلش دیده می‌شود)"

# --- اسکرین‌شات ---
echo "== screencap"
adb exec-out screencap -p > "$OUT_DIR/emulator.png" || fail "screencap ناموفق"
ls -la "$OUT_DIR/emulator.png"

# --- گزارش کرش اپ (نباید باشد) ---
echo "== crash log from app (نباید باشد)"
adb shell "run-as $PKG cat files/mghb-crash-log.txt" 2>/dev/null \
  || echo "(run-as در دسترس نیست — اپ debuggable نیست؛ گزارش فقط از logcat)"

echo "== renderer lines"
grep -E "mghb-log" "$OUT_DIR/logcat.txt" | head -20 || true
echo "$FRAME_LINE" | grep -q "FRAME_OK" || fail "FRAME_LINE گم شد"

# --- PNG باید چندرنگ باشد (نه تک‌رنگ/خالی) ---
echo "== RENDER CHECK: تصویر باید چندرنگ باشد"
python3 - "$OUT_DIR/emulator.png" <<'PY' || fail "screencap تک‌رنگ/خالی است"
import struct, zlib, sys, collections
p = sys.argv[1]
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
# --- تعامل واقعی: «افزودن فایل بانک» → انتخابگر سند (SAF) → Back → برگشت به اپ ---
# این مسیر JNI nativeOnResult را واقعی exercises می‌کند (UnsatisfiedLinkError را CI رد می‌کند).
purple_tap() {
  # دکمهٔ Primary بنفش بزرگ در نیمهٔ پایین (نشان برنامه در بالا هم بنفش است)
  adb exec-out screencap -p > "$OUT_DIR/tap.png" 2>/dev/null || return 1
  python3 - "$OUT_DIR/tap.png" <<'PY'
import struct, zlib, sys
d = open(sys.argv[1], 'rb').read(); pos = 8; idat = b''; w = h = 0
while pos < len(d):
    ln, = struct.unpack('>I', d[pos:pos+4]); t = d[pos+4:pos+8]; body = d[pos+8:pos+8+ln]
    if t == b'IHDR': w, h, bd, ct, _, _, il = struct.unpack('>IIBBBBB', body)
    if t == b'IDAT': idat += body
    pos += 12 + ln
raw = zlib.decompress(idat); bpp = {2:3, 6:4, 0:1}[ct]; stride = w*bpp + 1
# فقط هر ۸مین پیکسل و فقط ردیف‌های هر ۸مین خط؛ فیلترها را کامل اعمال می‌کنیم (پیکسل‌ها باید درست باشند)
prev = bytearray(w*bpp); xs = []; ys = []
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
    if y % 8 == 0 and y > h // 2:
        for x in range(0, w, 8):
            r, g, b2 = line[x*bpp], line[x*bpp+1], line[x*bpp+2]
            if 90 <= r <= 160 and 40 <= g <= 120 and b2 >= 220:
                xs.append(x); ys.append(y)
    prev = line
if len(xs) < 10: sys.exit(1)
print(sum(xs)//len(xs), sum(ys)//len(ys))
PY
}
echo "== SAF round-trip"
TAP=$(purple_tap || true)
if [ -n "$TAP" ]; then
  echo "tap on primary button at ($TAP)"
  adb shell input tap $TAP
  sleep 3
  F_SAF=$(adb shell dumpsys window 2>/dev/null | grep -E 'mCurrentFocus' | head -1)
  echo "focus after tap: $F_SAF"
  if echo "$F_SAF" | grep -qiE "documentsui|document"; then
    echo "SAF picker opened ✓"
    adb shell input keyevent 4   # انتخابگر را می‌بندد → onActivityResult(canceled) → nativeOnResult
    sleep 3
    F_BACK=$(adb shell dumpsys window 2>/dev/null | grep -E 'mCurrentFocus' | head -1)
    echo "focus after picker-back: $F_BACK"
    echo "$F_BACK" | grep -q "$PKG" || echo "(هشدار: فوکوس برنگشت به اپ)"
  else
    echo "(انتخابگر سند باز نشد — شاید ضربه خطا خورد؛ ادامه)"
    adb shell input keyevent 4 >/dev/null 2>&1 || true
    sleep 2
  fi
  PID3=$(adb shell pidof "$PKG" 2>/dev/null | tr -d '\r ')
  [ -n "$PID3" ] || { adb logcat -d | grep -E "FATAL|AndroidRuntime|UnsatisfiedLink|No implementation|mghb-log" | tail -60; fail "اپ پس از SAF کرش کرد"; }
  adb logcat -d | grep -E "UnsatisfiedLinkError|No implementation found" >/dev/null && { adb logcat -d | grep -E "UnsatisfiedLinkError|No implementation found" | head -5; fail "خطای JNI در مسیر SAF"; }
else
  echo "(دکمهٔ Primary پیدا نشد — دیباگ: tap.png)"
fi
# --- ناوبری: ضربه روی هر تب پایین → اپ زنده بماند؛ برگشت به خانه ---
echo "== nav taps"
for i in 1 2 3 4; do
  X=$(( 1080 - (i * 216 + 108) )); Y=2190
  adb shell input tap $X $Y >/dev/null 2>&1 || true
  sleep 2
  PID4=$(adb shell pidof "$PKG" 2>/dev/null | tr -d '\r ')
  [ -n "$PID4" ] || { adb logcat -d | grep -E "FATAL|AndroidRuntime|panicked|mghb-log" | tail -60; fail "اپ پس از ضربه روی تب $i کرش کرد"; }
done
adb shell input tap 972 2190 >/dev/null 2>&1 || true   # خانه (راست‌ترین)
sleep 2
adb logcat -d > "$OUT_DIR/logcat-interact.txt"
grep -E "FATAL EXCEPTION|Fatal signal|panicked at|UnsatisfiedLinkError|No implementation found" "$OUT_DIR/logcat-interact.txt" >/dev/null && { grep -E "FATAL EXCEPTION|Fatal signal|panicked at|UnsatisfiedLinkError|No implementation found" -A 10 "$OUT_DIR/logcat-interact.txt" | head -40; fail "کرش/JNI در تعامل"; }
adb exec-out screencap -p > "$OUT_DIR/emulator-after-taps.png" || true

# --- تغییر پیکربندی واقعی: چرخش و تغییر اندازهٔ صفحه ---
# اپ باید زنده بماند و فوکوس داشته باشد (بدون relaunch یا با relaunch تمیز: android_main دوباره
# اجرا می‌شود؛ پس از آن اپ روی خانه است). glue بدون guard، relaunch را می‌کشت.
count_starts() { adb logcat -d 2>/dev/null | grep -c "mghb-log: اجرای برنامه" || true; }
alive_or_fail() {
  local P; P=$(adb shell pidof "$PKG" 2>/dev/null | tr -d '\r ')
  [ -n "$P" ] || { adb logcat -d | grep -E "FATAL|AndroidRuntime|Fatal signal|panicked|mghb-log" | tail -60; fail "$1 (پروسهٔ اپ مرد)"; }
  local F; F=$(adb shell dumpsys window 2>/dev/null | grep -E 'mCurrentFocus' | head -1)
  echo "$F" | grep -q "$PKG" || { echo "focus: $F"; adb logcat -d | grep -E "ANR in $PKG|FATAL|mghb-log" | tail -30; fail "$1 (پنجرهٔ اپ فوکوس ندارد)"; }
}
S0=$(count_starts); echo "starts before config changes: $S0"
echo "== rotate to landscape"
adb shell settings put system accelerometer_rotation 0 >/dev/null 2>&1 || true
adb shell settings put system user_rotation 1 >/dev/null 2>&1 || true
sleep 5
alive_or_fail "بعد از چرخش"
adb exec-out screencap -p > "$OUT_DIR/emulator-landscape.png" || true
echo "== rotate back to portrait"
adb shell settings put system user_rotation 0 >/dev/null 2>&1 || true
sleep 4
alive_or_fail "بعد از چرخش برگشت"
echo "== wm size 1000x2200"
adb shell wm size 1000x2200 >/dev/null 2>&1 || true
sleep 5
alive_or_fail "بعد از تغییر اندازهٔ صفحه"
adb exec-out screencap -p > "$OUT_DIR/emulator-resized.png" || true
echo "== wm size reset"
adb shell wm size reset >/dev/null 2>&1 || true
sleep 4
alive_or_fail "بعد از reset اندازه"
S1=$(count_starts); echo "starts after config changes: $S1 (relaunch: $((S1 - S0)))"
adb logcat -d > "$OUT_DIR/logcat-config.txt"
if grep -qE "FATAL EXCEPTION|Fatal signal|panicked at|ANR in $PKG|UnsatisfiedLinkError|No implementation found" "$OUT_DIR/logcat-config.txt"; then
  grep -E "FATAL EXCEPTION|Fatal signal|panicked at|ANR in|UnsatisfiedLinkError|No implementation found" -A 10 "$OUT_DIR/logcat-config.txt" | head -40
  fail "کرش/ANR در تغییر پیکربندی"
fi

# --- کلید بازگشت در خانه → برنامه به پس‌زمینه می‌رود؛ نباید کرش/ANR بدهد ---
# (ANR پس از ۵ ثانیه ثبت می‌شود → حداقل ۹ ثانیه صبر؛ قبلاً با ۵ ثانیه با شانس سبز می‌شد)
echo "== back key at home"
adb logcat -c 2>/dev/null || true
adb shell input keyevent 4
sleep 9
adb logcat -d > "$OUT_DIR/logcat-exit.txt"
if grep -qE "FATAL EXCEPTION|Fatal signal|panicked at|ANR in $PKG|Input dispatching timed out" "$OUT_DIR/logcat-exit.txt"; then
  grep -E "FATAL EXCEPTION|Fatal signal|panicked at|ANR in|Input dispatching" -A 10 "$OUT_DIR/logcat-exit.txt" | head -40
  fail "کرش/ANR هنگام کلید بازگشت در خانه"
fi
FOCUS_BACK=$(adb shell dumpsys window 2>/dev/null | grep -E 'mCurrentFocus' | head -1)
echo "focus after back: $FOCUS_BACK"
echo "$FOCUS_BACK" | grep -q "$PKG" && echo "(اپ هنوز فوکوس دارد — moveTaskToBack اعمال نشد؟ هشدار)" || true
# --- مسیر destroy واقعی (مثل finish سیستمی): اپ دوباره جلو، سپس am finish ---
# winit 0.30 onDestroy را به برنامه نمی‌رساند و glue رشتهٔ UI را بلاک می‌کند →
# Rust باید با nativeDestroyed → ViewportCommand::Close حلقه را ببندد (وگرنه ANR/گیر).
echo "== destroy path (am finish)"
adb shell am start -W -n "$ACT" 2>&1 | grep -E "Status|Error" || true
sleep 3
adb logcat -c 2>/dev/null || true
# فرم صحیح: am finish <package> <component>  (خروجی نشان داده می‌شود)
AM_OUT=$(adb shell am finish "$PKG" "$ACT" 2>&1 | tr -d '\r')
echo "am finish → $AM_OUT"
sleep 9
adb logcat -d > "$OUT_DIR/logcat-destroy.txt"
if grep -E "onDestroy → بستن حلقه" "$OUT_DIR/logcat-destroy.txt" >/dev/null; then
  echo "nativeDestroyed → حلقه بسته شد ✓"
else
  echo "(nativeDestroyed دیده نشد — شاید am finish اجرا نشد؛ لاگ: logcat-destroy.txt)"
  grep -E "$PKG" "$OUT_DIR/logcat-destroy.txt" | grep -E "ActivityManager|ActivityTaskManager|WindowManager" | tail -5 || true
fi
if grep -qE "FATAL EXCEPTION|Fatal signal|panicked at|ANR in $PKG" "$OUT_DIR/logcat-destroy.txt"; then
  grep -E "FATAL EXCEPTION|Fatal signal|panicked at|ANR in" -A 10 "$OUT_DIR/logcat-destroy.txt" | head -40
  fail "کرش/ANR در مسیر destroy"
fi
echo "== OK: اپ روی امولاتور واقعاً فریم ترسیم کرد (FRAME_OK)، زنده ماند، فوکوس داشت، تصویر چندرنگ است، Back بدون کرش/ANR و destroy تمیز بود"
