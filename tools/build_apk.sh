#!/usr/bin/env bash
# ساخت APK اندروید با dex جاوا (MghbActivity) — tools/build_apk.sh
#
# زنجیرهٔ کامل (بر پایهٔ اجماع کارشناسان در docs/11-redesign/reviews/platform.md بند ۲):
#   ۱) javac → کلاس‌های MghbActivity        ۲) d8 → classes.dex (min-api 24)
#   ۳) x build --platform android --arch <a> --release (کتابخانه + manifest + آیکن؛ بدون dex)
#   ۴) تزریق classes.dex به APK           ۵) zipalign -f 4        ۶) apksigner (release یا debug)
#   ۷) تأیید ساختاری: dex هست، activity/has_code درست، lib برای arch، امضا معتبر
#
# متغیرهای محیطی:
#   ANDROID_HOME (یا ANDROID_SDK_ROOT)  — build-tools/<v>/{d8,apksigner,zipalign,aapt}
#   JAVA_HOME                            — JDK (javac)؛ اگر نبود از PATH
#   MGHB_KEYSTORE, MGHB_KEY_ALIAS, MGHB_KEY_PASS  — کلید امضای ریلیز؛ اگر نبود، کلید «توسعه»
#                                              در ~/.mghb/dev-release.jks ساخته می‌شود
#   MGHB_ARCHS  — "arm64 x64" (پیش‌فرض) یا "arm64" یا "x64"
#   MGHB_OUT    — پوشهٔ خروجی (پیش‌فرض: target/android)
#
# خروجی: mghb-<version>-android-<arch>.apk + SHA256SUMS.txt
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
GUI="$ROOT/crates/gui"
ANDROID_HOME="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-}}"
: "${MGHB_ARCHS:=arm64 x64}"
OUT="${MGHB_OUT:-$ROOT/target/android}"
mkdir -p "$OUT"
VERSION="$(grep -m1 '^version' "$ROOT/Cargo.toml" | sed 's/.*"\(.*\)"/\1/')"

log() { echo -e "\033[1;35m[apk]\033[0m $*" >&2; }
die() { echo -e "\033[1;31m[apk] خطا:\033[0m $*" >&2; exit 1; }

# --- ابزارها -----------------------------------------------------------------
JAVAC="${JAVA_HOME:+$JAVA_HOME/bin/}javac"; command -v "$JAVAC" >/dev/null || JAVAC=javac
command -v "$JAVAC" >/dev/null || die "javac پیدا نشد (JAVA_HOME را تنظیم کنید)"
[ -n "$ANDROID_HOME" ] || die "ANDROID_HOME تنظیم نشده (build-tools لازم است)"
BT="$(ls -d "$ANDROID_HOME"/build-tools/* 2>/dev/null | sort -V | tail -1)"
[ -n "$BT" ] || die "build-tools در $ANDROID_HOME نیست"
D8="$BT/d8"; APKSIGNER="$BT/apksigner"; ZIPALIGN="$BT/zipalign"; AAPT="$BT/aapt"
PLATFORM_JAR="$(ls -d "$ANDROID_HOME"/platforms/android-* 2>/dev/null | sort -V | tail -1)/android.jar"
[ -f "$PLATFORM_JAR" ] || die "platforms/android-*/android.jar نیست"
command -v x >/dev/null || die "x (xbuild) نصب نیست: cargo install --git https://github.com/rust-mobile/xbuild --locked xbuild"
# xbuild به llvm-readobj (بستهٔ llvm) برای فهرست وابستگی‌های .so نیاز دارد؛ بدون آن «Create apk»
# بی‌پیام شکست می‌خورد (باگ CI قبلی: بستهٔ llvm فقط metapackage بود).
command -v llvm-readobj >/dev/null || command -v llvm-readelf >/dev/null || command -v readelf >/dev/null || die "llvm-readobj/readelf نیست (apt install llvm)"
command -v clang >/dev/null || die "clang نیست (apt install clang) — xbuild لینکر اندروید است"

# --- ۱) javac ----------------------------------------------------------------
log "javac MghbActivity …"
WORK="$(mktemp -d -t mghb-apk-XXXXXX)"
trap 'rm -rf "$WORK"' EXIT
JC="$WORK/classes"; mkdir -p "$JC"
# خطای javac باید واضح باشد (d8 فقط «NoSuchFileException … *.class» می‌گوید)
JAVAC_OUT="$WORK/javac.log"
"$JAVAC" --release 8 -Xlint:-options -cp "$PLATFORM_JAR" -d "$JC" \
  "$GUI/android/ir/kyanoosh/mghb/MghbActivity.java" >"$JAVAC_OUT" 2>&1
JAVAC_RC=$?
if [ "$JAVAC_RC" -ne 0 ] || ! ls "$JC"/ir/kyanoosh/mghb/*.class >/dev/null 2>&1; then
  echo "::error::javac ناموفق (exit $JAVAC_RC):" >&2
  cat "$JAVAC_OUT" >&2
  die "javac ناموفق — خروجی بالا"
fi
# --- ۲) d8 -------------------------------------------------------------------
log "d8 → classes.dex …"
DEX="$WORK/dex"; mkdir -p "$DEX"
"$D8" --min-api 24 --lib "$PLATFORM_JAR" --output "$DEX" "$JC"/ir/kyanoosh/mghb/*.class
[ -f "$DEX/classes.dex" ] || die "classes.dex ساخته نشد"

# --- کلید امضا ---------------------------------------------------------------
if [ -n "${MGHB_KEYSTORE:-}" ]; then
  KS="$MGHB_KEYSTORE"; ALIAS="${MGHB_KEY_ALIAS:-mghb}"; PASS="${MGHB_KEY_PASS:?MGHB_KEY_PASS لازم است}"
  log "امضای ریلیز با $KS"
else
  KS="$HOME/.mghb/dev-release.jks"; ALIAS="mghbdev"; PASS="mghb-dev-2049"
  if [ ! -f "$KS" ]; then
    mkdir -p "$(dirname "$KS")"
    log "ساخت کلید توسعه (برای ریلیز واقعی MGHB_KEYSTORE را بدهید): $KS"
    KEYTOOL="${JAVA_HOME:+$JAVA_HOME/bin/}keytool"
    "$KEYTOOL" -genkeypair -v -keystore "$KS" -storepass "$PASS" -alias "$ALIAS" -keyalg RSA -keysize 2048 -validity 10000 \
      -dname "CN=mghb, OU=kyanoosh, O=kyanoosh, L=Tehran, C=IR" >/dev/null 2>&1 || die "keytool ناموفق"
  fi
  log "هشدار: امضا با کلید «توسعه» — برای انتشار در فروشگاه کلید رسمی بدهید"
fi

# --- ۳..۶) هر معماری ---------------------------------------------------------
for A in $MGHB_ARCHS; do
  case "$A" in
    arm64) XARCH=arm64; SOABI="arm64-v8a";;
    x64)   XARCH=x64;   SOABI="x86_64";;
    *) die "معماری نامعتبر: $A";;
  esac
  log "x build --arch $XARCH (release) …"
  # -v: خطای مرحلهٔ «Create apk» را نشان می‌دهد (xbuild بدون verbose آن را می‌بلعد)
  if ! (cd "$GUI" && RUST_LOG=info x build -v --platform android --arch "$XARCH" --release); then
    die "x build ناموفق (خروجی verbose بالا)"
  fi
  # xbuild خروجی را در <workspace-root>/target/x/release/android/ می‌گذارد (x64/ و arm64/ زیرپوشه‌اند
  # وقتی چند معماری) — هم crates/gui/target و هم ریشهٔ workspace را می‌گردیم
  WS="$ROOT"
  # (ls برای الگوی بدون تطابق exit≠0 می‌دهد؛ با pipefail+set -e باید ببلعیم)
  SRC="$( { ls -t "$GUI"/target/x/release/android/"$XARCH"/*.apk "$GUI"/target/x/release/android/*.apk \
               "$WS"/target/x/release/android/"$XARCH"/*.apk "$WS"/target/x/release/android/*.apk 2>/dev/null || true; } | head -1 )"
  [ -n "$SRC" ] && [ -f "$SRC" ] || die "APK xbuild برای $XARCH پیدا نشد (target/x/release/android/*.apk)"
  # اگر قبلاً dex تزریق شده (build قبلی)، از APK تازه xbuild شروع می‌کنیم: dex را برمی‌داریم
  log "پایه: $SRC"
  APK="$OUT/mghb-$VERSION-android-$A.apk"
  cp "$SRC" "$WORK/base.apk"
  # اگر build قبلی dex تزریق کرده بود (APK پایه همان فایل است) آن را برمی‌داریم
  if unzip -l "$WORK/base.apk" 2>/dev/null | grep -q "classes.dex"; then
    zip -q -d "$WORK/base.apk" "classes.dex" || true
  fi
  # ۴) تزریق dex
  (cd "$DEX" && zip -q -j "$WORK/base.apk" classes.dex) || die "تزریق dex ناموفق"
  # ۵) zipalign
  "$ZIPALIGN" -f -p 4 "$WORK/base.apk" "$WORK/aligned.apk" || die "zipalign ناموفق"
  # ۶) امضا (v1+v2+v3؛ minSdk 24)
  "$APKSIGNER" sign --ks "$KS" --ks-pass "pass:$PASS" --ks-key-alias "$ALIAS" --key-pass "pass:$PASS" \
    --v1-signing-enabled true --v2-signing-enabled true --v3-signing-enabled true \
    --out "$APK" "$WORK/aligned.apk" || die "apksigner ناموفق"
  # ۷) تأیید ساختاری
  "$APKSIGNER" verify --min-sdk-version 24 "$APK" >/dev/null || die "امضا تأیید نشد"
  unzip -l "$APK" | grep -q "classes.dex" || die "classes.dex در APK نیست"
  unzip -l "$APK" | grep -q "lib/$SOABI/libmghb_gui.so" || die "کتابخانه برای $SOABI نیست"
  BADGING="$("$AAPT" dump badging "$APK")"
  echo "$BADGING" | grep -q "launchable-activity: name='ir.kyanoosh.mghb.MghbActivity'" || die "اکتیویتی MghbActivity در manifest نیست"
  # aapt badging hasCode را چاپ نمی‌کند؛ xmltree مقدار خام را می‌دهد (true = 0xffffffff)
  "$AAPT" dump xmltree "$APK" AndroidManifest.xml | grep -q "android:hasCode(0x0101000c)=(type 0x12)0xffffffff" || die "hasCode=true نیست"
  "$AAPT" dump xmltree "$APK" AndroidManifest.xml | grep -q '"mghb_gui"' || die "meta-data android.app.lib_name=mghb_gui نیست"
  log "OK → $APK ($(du -h "$APK" | cut -f1))"
  (cd "$OUT" && sha256sum "$(basename "$APK")" >> SHA256SUMS.txt)
done
log "همه ساخته شدند: $OUT"
