# گزارش موج ۴ — بسته‌بندی، CI و انتشار نهایی

## هدف
CI گیت‌هاب برای تست و ساخت EXE ویندوز و APK اندروید، README کامل و ریلز نهایی با سه دارایی.

## کارهای انجام‌شده
- `.github/workflows/ci.yml`: تست هسته+CLI و Clippy روی لینوکس + بیلد کامل ویندوز (با کش cargo)
- `.github/workflows/release.yml`: روی تگ v* → تست → بیلد ویندوز (mghb-gui.exe + mghb-cli.exe + samples در zip) → بیلد APK اندروید arm64 با xbuild (نصب از گیت‌هاب rust-mobile؛ نسخه crates.io از ۲۰۲۲ متوقف بود) → زیپ سورس از `git archive` → ریلز خودکار
- `crates/gui/x.toml`: بسته‌بندی اندروید (package ir.kyanoosh.mghb، label فارسی، min_sdk 24)
- معماری استاندارد اندروید در `mghb-gui`: lib (cdylib) + bin با نقطه ورود `android_main` و `NativeOptions.android_app` (الگوی رسمی eframe/winit)
- README کامل فارسی، CHANGELOG، RELEASE-NOTES؛ به‌روزرسانی ROADMAP و DECISIONS

## شواهد نهایی CI (اجرای واقعی رانرها)
- تست‌ها روی رانر لینوکس: **۴۱ تست سبز** + clippy بدون خطا (شامل اصلاح clippy::inherent_to_string)
- بیلد ویندوز: **mghb-gui.exe + mghb-cli.exe** ساخته و در `mghb-gui-windows-x64-v1.0.0.zip` (۱۳٫۰MB) قرار گرفت — محتوای زیپ راستی‌آزمایی شد (exe + samples + README)
- بیلد اندروید: کامپایل aarch64-linux-android موفق (Build rust Finished ۲m53s) و **mghb-gui.apk** تولید و در `mghb-gui-android-arm64-v1.0.0.zip` (۹٫۳MB) قرار گرفت — محتوای زیپ راستی‌آزمایی شد (bundle/mghb-gui.apk)
- ریلز v1.0.0: هر سه دارایی (source + windows + android) منتشر شد: https://github.com/kyanoosh27993/my-project/releases/tag/v1.0.0
- تمام ادعاها با لاگ واقعی رانرها (API گیت‌هاب) و دانلود/بررسی فایل‌های ریلز اثبات شد

## درس‌های ثبت‌شده در مسیر CI (با شواهد لاگ)
1. fontconfig برای parley/fontique روی رانر لینوکس لازم بود → نصب در workflow
2. xbuild نسخه crates.io (0.2.0، سال ۲۰۲۲) بیلد را SKIPPED می‌کرد → نصب از گیت‌هاب rust-mobile
3. xbuild مدرن به lib(cdylib) نیاز دارد → معماری کرت GUI اصلاح شد
4. build script سمت C اندروید (game-activity) به llvm-ar نیاز داشت → نصب llvm
5. خروجی xbuild در ریشه workspace است نه کرت GUI → اصلاح مسیر find

## وضعیت ریلز
**ریلز v1.0.0 کامل شد**: source-v1.0.0.zip + mghb-gui-windows-x64-v1.0.0.zip + mghb-gui-android-arm64-v1.0.0.zip
