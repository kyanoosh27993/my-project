//! نقطه ورود باینری دسکتاپ (ویندوز/لینوکس). روی اندروید، lib.rs/android_main استفاده می‌شود.
//!
//! پشتیبانی از پارامترهای خط فرمان:
//! - `--demo` : بارگذاری داده نمونه و اجرای مغایرت‌گیری در شروع
//! - `--screenshot <path>` : گرفتن اسکرین‌شات پس از ~۱.۵ ثانیه و خروج
//!
//! در نسخهٔ release ویندوز، کنسول باز نمی‌شود؛ خطاها از طریق پنجرهٔ پیام
//! (MessageBox) و فایل گزارش به کاربر نشان داده می‌شوند — به گزارش crash.rs.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() -> eframe::Result<()> {
    mghb_gui::entry::run_desktop()
}
