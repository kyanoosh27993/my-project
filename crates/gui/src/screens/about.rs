//! صفحه درباره: اطلاعات برنامه، نسخه، مجوز و یادداشت آفلاین بودن.

use crate::app::App;
use eframe::egui;
use mghb_core::{APP_NAME_EN, APP_NAME_FA, VERSION};

pub fn show(_app: &mut App, ui: &mut egui::Ui) {
    ui.heading("درباره برنامه");
    ui.add_space(8.0);

    egui::Grid::new("about_grid")
        .num_columns(2)
        .min_col_width(160.0)
        .show(ui, |ui| {
            ui.label("نام برنامه:");
            ui.label(
                egui::RichText::new(APP_NAME_FA)
                    .strong()
                    .family(egui::FontFamily::Name("Vazirmatn-Bold".into())),
            );
            ui.end_row();

            ui.label("نام لاتین:");
            ui.label(APP_NAME_EN);
            ui.end_row();

            ui.label("نسخه:");
            ui.label(VERSION);
            ui.end_row();

            ui.label("مجوز:");
            ui.label("MIT");
            ui.end_row();

            ui.label("سازنده:");
            ui.label("kyanoosh27993");
            ui.end_row();

            ui.label("هسته:");
            ui.label(format!("mghb-core {VERSION}"));
            ui.end_row();

            ui.label("فونت:");
            ui.label("Vazirmatn (مجوز OFL)");
            ui.end_row();
        });

    ui.add_space(10.0);
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.set_min_width((ui.available_width() - 16.0).max(0.0));
        ui.strong("یادداشت حریم خصوصی و آفلاین بودن");
        ui.separator();
        ui.label("این برنامه کاملاً آفلاین کار می‌کند: هیچ داده‌ای به اینترنت ارسال نمی‌شود، هیچ سروری در کار نیست و همه محاسبات روی همین دستگاه انجام می‌گیرد.");
        ui.label("داده‌های بانکی و دفتری شما فقط در حافظه و فایل پروژه محلی (JSON) یا خروجی‌هایی که خودتان انتخاب می‌کنید ذخیره می‌شوند.");
        ui.label("موتور تطبیق پنج گذر دارد: تطبیق مرجع دقیق، تطبیق دقیق، فازی، تجمیعی و تشخیص مغایرت مبلغ؛ سپس سندهای پیشنهادی حسابداری تولید می‌شود.");
    });
}
