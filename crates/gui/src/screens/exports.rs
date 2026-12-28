//! صفحه خروجی‌ها: اکسل، CSV، HTML و PDF — کاملاً آفلاین.

use crate::app::{App, ToastKind};
use crate::ui_kit;
use eframe::egui;
use std::path::PathBuf;

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    ui.heading("خروجی‌ها");
    ui.add_space(6.0);
    ui.label(
        egui::RichText::new(
            "می‌توانید مسیر مقصد را دستی وارد کنید یا با دکمه انتخاب فایل/پوشه تعیین کنید.",
        )
        .weak()
        .small(),
    );
    ui.add_space(4.0);

    // ----- اکسل کامل -----
    ui_kit::section(ui, "اکسل کامل (xlsx)", |ui| {
        if let Some(path) = file_row(ui, &mut app.xlsx_path, "خروجی-مغایرت‌گیری.xlsx")
        {
            match mghb_core::export::export_xlsx(&path, &app.project) {
                Ok(()) => app.push_toast(
                    format!("خروجی اکسل ذخیره شد: {}", path.display()),
                    ToastKind::Success,
                ),
                Err(e) => app.push_toast(format!("خطای خروجی اکسل: {e}"), ToastKind::Error),
            }
        }
    });
    ui.add_space(6.0);

    // ----- CSVها -----
    ui_kit::section(ui, "فایل‌های CSV (پوشه مقصد)", |ui| {
        if let Some(dir) = folder_row(ui, &mut app.csv_dir) {
            match mghb_core::export::export_csv_all(&dir, &app.project) {
                Ok(files) => app.push_toast(
                    format!(
                        "{} فایل CSV ساخته شد در {}",
                        ui_kit::num(files.len()),
                        dir.display()
                    ),
                    ToastKind::Success,
                ),
                Err(e) => app.push_toast(format!("خطای خروجی CSV: {e}"), ToastKind::Error),
            }
        }
    });
    ui.add_space(6.0);

    // ----- HTML -----
    ui_kit::section(ui, "گزارش HTML", |ui| {
        if let Some(path) = file_row(ui, &mut app.html_path, "گزارش-مغایرت‌گیری.html")
        {
            match mghb_core::export::write_html(&path, &app.project) {
                Ok(()) => app.push_toast(
                    format!("گزارش HTML ذخیره شد: {}", path.display()),
                    ToastKind::Success,
                ),
                Err(e) => app.push_toast(format!("خطای گزارش HTML: {e}"), ToastKind::Error),
            }
        }
    });
    ui.add_space(6.0);

    // ----- PDF -----
    ui_kit::section(ui, "گزارش PDF", |ui| {
        if let Some(path) = file_row(ui, &mut app.pdf_path, "گزارش-مغایرت‌گیری.pdf")
        {
            match mghb_core::pdf::write_pdf(&path, &app.project) {
                Ok(()) => app.push_toast(
                    format!("گزارش PDF ذخیره شد: {}", path.display()),
                    ToastKind::Success,
                ),
                Err(e) => app.push_toast(format!("خطای گزارش PDF: {e}"), ToastKind::Error),
            }
        }
    });

    ui.add_space(8.0);
    if app.project.result.is_none() {
        ui.label(
            egui::RichText::new(
                "توجه: هنوز نتیجه مغایرت‌گیری وجود ندارد؛ خروجی‌ها فقط داده خام را در بر می‌گیرند.",
            )
            .color(egui::Color32::from_rgb(196, 124, 0))
            .small(),
        );
    }
}

/// سطر فایل مقصد: دکمه انتخاب + فیلد مسیر + دکمه «ایجاد خروجی».
/// اگر دکمه اجرا کلیک شود، مسیر نهایی را برمی‌گرداند (وگرنه None).
fn file_row(ui: &mut egui::Ui, path_field: &mut String, default_name: &str) -> Option<PathBuf> {
    let mut result = None;
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        if ui.button("انتخاب فایل…").clicked() {
            if let Some(p) = ui_kit::pick_save_file(default_name, &["xlsx", "html", "pdf"]) {
                *path_field = p.display().to_string();
            }
        }
        let field_width = (ui.available_width() - 120.0).max(200.0);
        ui.add_sized(
            [field_width, 24.0],
            egui::TextEdit::singleline(path_field).hint_text("مسیر فایل مقصد…"),
        );
        if ui.button("ایجاد خروجی").clicked() {
            let trimmed = path_field.trim();
            let path = if trimmed.is_empty() {
                ui_kit::pick_save_file(default_name, &["xlsx", "html", "pdf"])
            } else {
                Some(PathBuf::from(trimmed))
            };
            result = path;
        }
    });
    result
}

/// سطر پوشه مقصد برای CSVها؛ اگر «ایجاد CSVها» کلیک شود مسیر را برمی‌گرداند.
fn folder_row(ui: &mut egui::Ui, dir_field: &mut String) -> Option<PathBuf> {
    let mut result = None;
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        if ui.button("انتخاب پوشه…").clicked() {
            if let Some(dir) = ui_kit::pick_folder() {
                *dir_field = dir.display().to_string();
            }
        }
        let field_width = (ui.available_width() - 120.0).max(200.0);
        ui.add_sized(
            [field_width, 24.0],
            egui::TextEdit::singleline(dir_field).hint_text("مسیر پوشه مقصد CSV…"),
        );
        if ui.button("ایجاد CSVها").clicked() {
            let trimmed = dir_field.trim();
            let dir = if trimmed.is_empty() {
                std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
            } else {
                PathBuf::from(trimmed)
            };
            result = Some(dir);
        }
    });
    result
}
