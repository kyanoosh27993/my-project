//! گفت‌وگوهای فایل — دسکتاپ با rfd؛ اندروید با SAF (موج ۵).
//!
//! مسیر پیش‌فرض گفت‌وگو از آخرین پوشهٔ استفاده‌شدهٔ تنظیمات می‌آید.

use crate::app::App;

/// انتخاب فایل برای خواندن
#[cfg(not(target_os = "android"))]
pub fn pick_file(dir: &str, filters: &[(&str, &[&str])]) -> Option<std::path::PathBuf> {
    let mut d = rfd::FileDialog::new();
    for (name, exts) in filters.iter().copied() {
        d = d.add_filter(name, exts);
    }
    if !dir.is_empty() {
        d = d.set_directory(dir);
    }
    d.pick_file()
}

/// انتخاب مسیر ذخیره
#[cfg(not(target_os = "android"))]
pub fn pick_save(dir: &str, name: &str, filters: &[(&str, &[&str])]) -> Option<std::path::PathBuf> {
    let mut d = rfd::FileDialog::new().set_file_name(name);
    for (n, exts) in filters.iter().copied() {
        d = d.add_filter(n, exts);
    }
    if !dir.is_empty() {
        d = d.set_directory(dir);
    }
    d.save_file()
}

/// انتخاب پوشه
#[cfg(not(target_os = "android"))]
pub fn pick_folder(dir: &str) -> Option<std::path::PathBuf> {
    let mut d = rfd::FileDialog::new();
    if !dir.is_empty() {
        d = d.set_directory(dir);
    }
    d.pick_folder()
}

/// اندروید: انتخاب فایل ناهمگام است (SAF) — این توابع همیشه None می‌دهند و پیام راهنما می‌دهند.
/// مسیر درست: `crate::android::open_for_scan(kind)` / `create_for_write(label, bytes)`.
#[cfg(target_os = "android")]
pub fn pick_file(_dir: &str, _filters: &[(&str, &[&str])]) -> Option<std::path::PathBuf> {
    None
}
#[cfg(target_os = "android")]
pub fn pick_save(
    _dir: &str,
    _name: &str,
    _filters: &[(&str, &[&str])],
) -> Option<std::path::PathBuf> {
    None
}
#[cfg(target_os = "android")]
pub fn pick_folder(_dir: &str) -> Option<std::path::PathBuf> {
    None
}

/// به‌روزرسانی «آخرین پوشه» پس از یک گفت‌وگو
pub fn remember_dir(app: &mut App, ctx: &eframe::egui::Context, path: &std::path::Path) {
    if let Some(d) = path.parent().map(|d| d.display().to_string()) {
        if app.settings.last_dir != d {
            app.settings.last_dir = d.clone();
            crate::pages::settings::store_settings(ctx, &app.settings);
        }
    }
}

/// پیام راهنما وقتی انتخاب فایل در دسترس نیست (اندروید پیش از SAF)
pub fn unavailable(app: &mut App) {
    app.push_toast(
        "انتخاب فایل روی این پلتفرم هنوز فعال نشده است.",
        crate::app::ToastKind::Info,
    );
}
