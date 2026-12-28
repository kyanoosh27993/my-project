//! صفحه اجرای مغایرت‌گیری: تنظیمات خلاصه + دکمه اجرا.

use crate::app::App;
use crate::ui_kit;
use eframe::egui;

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    ui.heading("اجرای مغایرت‌گیری");
    ui.add_space(6.0);

    ui_kit::section(ui, "تنظیمات خلاصه موتور تطبیق", |ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label("پنجره تاریخ تطبیق دقیق (روز):");
            ui.add(
                egui::DragValue::new(&mut app.project.config.date_window_exact)
                    .range(0..=30)
                    .speed(1.0),
            );

            ui.label("پنجره تاریخ تطبیق فازی (روز):");
            ui.add(
                egui::DragValue::new(&mut app.project.config.date_window_fuzzy)
                    .range(0..=30)
                    .speed(1.0),
            );

            ui.label("بازه تجمیعی (روز به عقب):");
            ui.add(
                egui::DragValue::new(&mut app.project.config.aggregate_back_days)
                    .range(0..=180)
                    .speed(1.0),
            );

            ui.label("تلورانس (ریال):");
            ui.add(
                egui::DragValue::new(&mut app.project.config.amount_tolerance)
                    .range(0..=100_000_000)
                    .speed(1_000.0),
            );
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                egui::RichText::new("تنظیمات کامل‌تر در صفحه «تنظیمات» در دسترس است.")
                    .weak()
                    .small(),
            );
            if ui.small_button("رفتن به تنظیمات").clicked() {
                app.screen = crate::app::Screen::Settings;
            }
        });
    });

    ui.add_space(10.0);

    let has_data =
        !app.project.bank_txns.is_empty() && !app.project.ledger_entries.is_empty();
    if !has_data {
        ui.label(
            egui::RichText::new(
                "برای اجرا هم فایل بانک و هم دفتر باید وارد شده باشند. می‌توانید داده نمونه را بارگذاری کنید.",
            )
            .color(egui::Color32::from_rgb(196, 44, 44)),
        );
        if ui.button("بارگذاری داده نمونه").clicked() {
            app.load_sample();
        }
        return;
    }

    if ui
        .add(
            egui::Button::new(egui::RichText::new("اجرای مغایرت‌گیری").size(16.0))
                .min_size(egui::vec2(240.0, 44.0)),
        )
        .clicked()
    {
        let nb = app.project.bank_txns.len();
        let nl = app.project.ledger_entries.len();
        app.run_reconciliation();
        let matched = app
            .project
            .result
            .as_ref()
            .map(|r| r.matches.len())
            .unwrap_or(0);
        app.push_toast(
            format!(
                "مغایرت‌گیری انجام شد: {} تطبیق از {} تراکنش بانکی و {} ثبت دفتری",
                ui_kit::num(matched),
                ui_kit::num(nb),
                ui_kit::num(nl)
            ),
            crate::app::ToastKind::Success,
        );
        app.screen = crate::app::Screen::Results;
    }

    if app.project.result.is_some() {
        ui.add_space(8.0);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label("نتیجه قبلی موجود است.");
            if ui.button("مشاهده نتایج").clicked() {
                app.screen = crate::app::Screen::Results;
            }
        });
    }
}
