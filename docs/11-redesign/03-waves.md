# نقشهٔ موج‌ها — بازطراحی v3 (برای ازسرگیری کار)

> هر موج یک یا چند کامیت روی `main` دارد. ستون «وضعیت» فقط پس از تست سبز و پوش به‌روز می‌شود.
> قانون: تا APK و EXE واقعاً روی گوشی/ویندوز اجرا نشوند، **ریلیز نمی‌کنیم** (حداکثر درفت).

| موج | محتوا | کامیت | وضعیت |
|---|---|---|---|
| ۱ | موتور متن RTL (`crates/gui/src/rtl.rs`)، آزمایشگاه متن (`examples/textlab.rs`)، فونت‌های Num | `c19f60a` | ✅ |
| ۲الف | پارسر تاریخ (`core/src/dates.rs`، ۱۱ سبک، رأی‌گیری ستونی، اصلاح/پرچم)، پارسر مبلغ (`core/src/amounts.rs`، ۸ قرارداد، رأی‌گیری ستونی، معکوس‌گروه)، باگ روز هفته، ۴ گزارش کارشناسی (`reviews/`) | `d36fce7`, `f59f61a` | ✅ |
| ۲ب | مدل فایل اسکن‌شده (`core/src/scan.rs`: وضعیت هر سلول، IssueCode، جمع زنده، ویرایش/Override)، خروجی Excel/PDF اسکن (`scan_export.rs`)، `Project.scanned` + `sync_from_scanned`، ریفکتور `pdf::writer::render_pdf_lines` | `b64826b` | ✅ |
| ۳الف | سیستم طراحی: `theme.rs` (توکن‌های `reviews/design.md`)، آیکن‌های برداری (`icons.rs`)، پس‌زمینهٔ آورورا (`aurora.rs`) | `7fc798b` | ✅ |
| ۳ب | ویجت‌های شیشه‌ای (`widgets.rs`)، جدول مجازی RTL (`table.rs` با `ScrollArea::show_rows`)، ویرایشگرهای تک‌خطی RTL (`editors.rs`: `NumEditor` با بافر ASCII، `TextEditor`)، توست‌ها؛ حذف `probe_wgpu`/`pollster`، Wgpu پیش‌فرض با DX12\|VULKAN\|GL + LowPower و fallback Glow (اندروید هم wgpu→glow)، حداقل پنجره ۷۲۰×۴۸۰ | `8e2ce0e` | ✅ |
| ۴ | پوسته (`shell.rs`: نوار تب، سایدبار، داک شناور دسکتاپ، نوار وضعیت/ناوبری ۵ آیکن) + صفحه‌ها (`pages/`: داشبورد KPI، بازبینی و ویرایش فایل‌های اسکن‌شده با پرچم رنگی و جمع زنده و «مورد بعدی» و اصلاح گروهی، نتایج با ۴ برگه، خروجی‌ها شامل Excel/PDF اسکن، تنظیمات، درباره)؛ ریسپانسیو (دسکتاپ ≥960 / تبلت ≥600 / گوشی با کارت)؛ تم تیره/روشن شیشه؛ کار سنگین در رشتهٔ کاری (`Jobs`) | `8e2ce0e` | ✅ |
| ۵ | اندروید: `MghbActivity extends NativeActivity` (جاوا→dex) + JNI (`jni 0.22`, `jni_mangle`)، SAF، IME، Back، ارتفاع صفحه‌کلید؛ `manifest.yaml` (`has_code: true`، targetSdk **33** — NDK بسته‌بندی‌شدهٔ xbuild فقط تا 33)، `tools/build_apk.sh` (javac→d8→xbuild→dex→zipalign→apksigner→تأیید ساختاری)؛ پروفایل ریلیز | `10df479`, `a4c4a76`, `7d37336` | ✅ (ساختاری) |
| ۶ | CI تأیید: ویندوز اسموک + اسکرین‌شات چندرنگ ✅؛ لینوکس تست/فرمت سخت‌گیرانه ✅؛ اندروید امولاتور API 34 (نیاز به `llvm clang lld` — بستهٔ `llvm` فقط metapackage است)؛ ریلز فقط درفت | `a4c4a76`, `7d37336`, `5a9f3ec` | ✅ سبز شد اما **مثبت کاذب** بود (صفحهٔ لانچر) → موج ۸ |
| ۷ | جایگزینی ۳ اسکرین‌شات گیت‌هاب ✅، README فارسی ✅، CHANGELOG/RELEASE-NOTES ✅، نسخه 3.0.0 ✅، ریلیز فقط پس از تأیید واقعی دستگاه | این کامیت | ⏳ |
| ۸ | **اندروید واقعاً اجرا شود** (`c4090bf`): `android_app` در `entry::run_android` (گم شده بود → eframe پنجره نمی‌ساخت، پروسهٔ زنده = مثبت کاذب CI)، `System.loadLibrary("mghb_gui")` در `MghbActivity` (JNI namespace)، `cache_dir()` به‌جای `/tmp`، `show_error` (AlertDialog)، گزارش `FRAME_OK` بعد از اولین فریم؛ `emulator_smoke.sh` سخت‌گیرانه (FRAME_OK اجباری، فوکوس پنجره، ردِ JNI/پانیک) → **FRAME_OK واقعی روی امولاتور API 34: `renderer=wgpu 411x866`** ✅. **بخش ۲** (`a193c81`, `400b2d9`): از اسکرین‌شات امولاتور: inset نوار وضعیت/ناوبری (`nativeInsets` → `raw_input_hook`)، Tooltip خاموش روی اندروید، کارت شروع عمودی در گوشی، حذف h1 تکراری، برچسب کوتاه ناوبری، حاشیهٔ نشان؛ `JobMsg::Wake`؛ `build_apk.sh`: خطای javac واضح. **بخش ۳** (`2fcf03d`): Tooltip جمع‌وجور دسکتاپ (layout top_down) + تست `tooltip_is_compact_across_passes`. شواهد: `android-emulator.png` | `c4090bf`, `a193c81`, `400b2d9`, `2fcf03d` | ✅ اجرا روی امولاتور ✅ (گوشی واقعی: ⏳ کاربر) |
## نقطهٔ ازسرگیری
- **موج ۳** شروع می‌شود از `crates/gui/src/app.rs` (پوستهٔ قدیمی حذف و جای آن `ui/` تازه: `theme.rs`, `icons.rs`, `widgets.rs`, `table.rs`, `shell.rs`, `pages/*`).
- همهٔ متن UI باید از `rtl.rs` بگذرد (هیچ `ui.label("…فارسی…")` مستقیم با رقم).
- جدول‌ها هرگز با `egui::Grid` در RTL؛ همیشه `show_rows`.
- تست‌های مرحلهٔ داده: `cargo test --workspace` (core 72 lib + 16 integration + 6 pdf؛ gui 18 lib).
