//! کتابخانه رابط گرافیکی — معماری دسکتاپ (باینری) و اندروید (cdylib).
//!
//! روی اندروید، xbuild این کرت را به‌صورت cdylib می‌بندد و نقطه ورود
//! `android_main` (مصوبه D1 — مسیر توصیه‌شده eframe/winit) فراخوانی می‌شود.
//!
//! ساختار v3: `theme` (توکن‌ها) → `icons`/`aurora`/`rtl` (زیربنا) → `widgets`/`table`/`editors` (ویجت‌ها)
//! → `shell` (پوسته) → `pages/*` (صفحه‌ها) → `app` (وضعیت) → `entry` (نقاط ورود).

/// لایهٔ اندروید (SAF/IME/Back) — فقط روی اندروید
#[cfg(target_os = "android")]
pub mod android;
pub mod app;
pub mod aurora;
pub mod crash;
pub mod editors;
pub mod entry;
pub mod icons;
pub mod pages;
pub mod rtl;
pub mod shell;
pub mod table;
pub mod theme;
pub mod widgets;

/// نقطه ورود اندروید — NativeActivity از طریق android-activity
#[cfg(target_os = "android")]
#[no_mangle]
fn android_main(app: android_activity::AndroidApp) {
    // SAFETY: مرجع activity_as_ptr متعلق به همین AndroidApp است (unowned، معتبر تا پایان برنامه)
    unsafe { android::init(app.clone()) };
    entry::run_android(app);
}
