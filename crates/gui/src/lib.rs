//! کتابخانه رابط گرافیکی — معماری دسکتاپ (باینری) و اندروید (cdylib).
//!
//! روی اندروید، xbuild این کرت را به‌صورت cdylib می‌بندد و نقطه ورود
//! `android_main` (مصوبه D1 — مسیر توصیه‌شده eframe/winit) فراخوانی می‌شود.

pub mod app;
pub mod aurora;
pub mod crash;
pub mod entry;
pub mod icons;
pub mod rtl;
pub mod screens;
pub mod theme;
pub mod ui_kit;
pub mod widgets;

/// نقطه ورود اندروید — NativeActivity از طریق android-activity
#[cfg(target_os = "android")]
#[no_mangle]
fn android_main(app: android_activity::AndroidApp) {
    entry::run_android(app);
}
