# نقشهٔ موج‌ها — بازطراحی v3 (برای ازسرگیری کار)

> هر موج یک یا چند کامیت روی `main` دارد. ستون «وضعیت» فقط پس از تست سبز و پوش به‌روز می‌شود.
> قانون: تا APK و EXE واقعاً روی گوشی/ویندوز اجرا نشوند، **ریلیز نمی‌کنیم** (حداکثر درفت).

| موج | محتوا | کامیت | وضعیت |
|---|---|---|---|
| ۱ | موتور متن RTL (`crates/gui/src/rtl.rs`)، آزمایشگاه متن (`examples/textlab.rs`)، فونت‌های Num | `c19f60a` | ✅ |
| ۲الف | پارسر تاریخ (`core/src/dates.rs`، ۱۱ سبک، رأی‌گیری ستونی، اصلاح/پرچم)، پارسر مبلغ (`core/src/amounts.rs`، ۸ قرارداد، رأی‌گیری ستونی، معکوس‌گروه)، باگ روز هفته، ۴ گزارش کارشناسی (`reviews/`) | `d36fce7`, `f59f61a` | ✅ |
| ۲ب | مدل فایل اسکن‌شده (`core/src/scan.rs`: وضعیت هر سلول، IssueCode، جمع زنده، ویرایش/Override)، خروجی Excel/PDF اسکن (`scan_export.rs`)، `Project.scanned` + `sync_from_scanned`، ریفکتور `pdf::writer::render_pdf_lines` | `b64826b` | ✅ |
| ۳الف | سیستم طراحی: `theme.rs` (توکن‌های `reviews/design.md`)، آیکن‌های برداری (`icons.rs`)، پس‌زمینهٔ آورورا (`aurora.rs`) | `7fc798b` | ✅ |
| ۳ب | ویجت‌های شیشه‌ای (`widgets.rs`)، جدول مجازی RTL (`table.rs` با `ScrollArea::show_rows`)، ویرایشگرهای تک‌خطی RTL (`editors.rs`: `NumEditor` با بافر ASCII، `TextEditor`)، توست‌ها؛ حذف `probe_wgpu`/`pollster`، Wgpu پیش‌فرض با DX12\|VULKAN\|GL + LowPower و fallback Glow (اندروید هم wgpu→glow)، حداقل پنجره ۷۲۰×۴۸۰ | این کامیت | ✅ |
| ۴ | پوسته (`shell.rs`: نوار تب، سایدبار، داک شناور دسکتاپ، نوار وضعیت/ناوبری ۵ آیکن) + صفحه‌ها (`pages/`: داشبورد KPI، بازبینی و ویرایش فایل‌های اسکن‌شده با پرچم رنگی و جمع زنده و «مورد بعدی» و اصلاح گروهی، نتایج با ۴ برگه، خروجی‌ها شامل Excel/PDF اسکن، تنظیمات، درباره)؛ ریسپانسیو (دسکتاپ ≥960 / تبلت ≥600 / گوشی با کارت)؛ تم تیره/روشن شیشه؛ کار سنگین در رشتهٔ کاری (`Jobs`) | این کامیت | ✅ |
| ۵ | اندروید: SAF با `MghbActivity extends NativeActivity` + JNI، IME، کلید بازگشت، `manifest.yaml` (`has_code`, targetSdk 34, versionCode)، کلید امضا، پروفایل ریلیز؛ بسته‌بندی ویندوز، حداقل ۷۲۰×۴۸۰ | — | ⏳ |
| ۶ | CI تأیید: اسموک ویندوز + اسکرین‌شات؛ امولاتور اندروید (APK x86_64) با `screencap`/`logcat`؛ درفت رلیز فقط؛ سپس بررسی ساختاری arm64/EXE | — | ⏳ |
| ۷ | جایگزینی ۳ اسکرین‌شات گیت‌هاب، README فارسی، CHANGELOG، THIRD-PARTY، نسخه 3.0.0، ریلیز فقط پس از تأیید واقعی | — | ⏳ |

## نقطهٔ ازسرگیری
- **موج ۳** شروع می‌شود از `crates/gui/src/app.rs` (پوستهٔ قدیمی حذف و جای آن `ui/` تازه: `theme.rs`, `icons.rs`, `widgets.rs`, `table.rs`, `shell.rs`, `pages/*`).
- همهٔ متن UI باید از `rtl.rs` بگذرد (هیچ `ui.label("…فارسی…")` مستقیم با رقم).
- جدول‌ها هرگز با `egui::Grid` در RTL؛ همیشه `show_rows`.
- تست‌های مرحلهٔ داده: `cargo test --workspace` (core 72 lib + 16 integration + 6 pdf؛ gui 18 lib).
