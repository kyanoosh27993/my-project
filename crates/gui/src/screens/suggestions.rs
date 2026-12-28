//! صفحه سندهای پیشنهادی: جدول سند و جمع کل مبالغ.

use crate::app::App;
use crate::ui_kit;
use eframe::egui;

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    ui.heading("سندهای پیشنهادی");
    ui.add_space(6.0);

    let suggestions = match app.project.result.as_ref() {
        Some(_) if !app.project.suggestions.is_empty() => app.project.suggestions.clone(),
        Some(_) => {
            ui.label("برای نتایج فعلی سند پیشنهادی‌ای تولید نشد.");
            return;
        }
        None => {
            ui.label("ابتدا مغایرت‌گیری را اجرا کنید تا سندهای پیشنهادی تولید شوند.");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("بارگذاری داده نمونه").clicked() {
                    app.load_sample();
                }
                if ui.button("رفتن به صفحه اجرا").clicked() {
                    app.screen = crate::app::Screen::Run;
                }
            });
            return;
        }
    };

    let total: i64 = suggestions.iter().map(|s| s.amount).sum();

    egui::ScrollArea::vertical()
        .auto_shrink(false)
        .show(ui, |ui| {
            egui::Grid::new("suggestions_grid")
                .striped(true)
                .num_columns(9)
                .min_col_width(60.0)
                .show(ui, |ui| {
                    for c in [
                        "شماره سند",
                        "نوع",
                        "تاریخ",
                        "شرح",
                        "بدهکار حساب",
                        "بستانکار حساب",
                        "مبلغ",
                        "منبع",
                        "اطمینان",
                    ] {
                        ui.strong(egui::RichText::new(c).size(14.0));
                    }
                    ui.end_row();

                    for s in &suggestions {
                        ui.label(s.doc_no.clone());
                        ui.label(
                            egui::RichText::new(s.kind.label_fa())
                                .small()
                                .color(ui_kit::suggest_kind_color(s.kind)),
                        );
                        ui.label(s.date.to_persian_string());
                        ui.add(
                            egui::Label::new(egui::RichText::new(&s.desc).small()).truncate(),
                        );
                        ui.label(s.debit_account.clone());
                        ui.label(s.credit_account.clone());
                        ui.label(ui_kit::ial(s.amount));
                        ui.add(egui::Label::new(egui::RichText::new(&s.source).small()).truncate());
                        ui.label(
                            egui::RichText::new(ui_kit::conf_pct(s.confidence))
                                .color(ui_kit::conf_color(s.confidence)),
                        );
                        ui.end_row();
                    }
                });

            ui.add_space(8.0);
            ui.separator();
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(format!(
                        "جمع کل مبالغ سندهای ثبت جدید: {}",
                        ui_kit::ial(total)
                    ))
                    .strong()
                    .size(16.0),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(format!(
                        "تعداد سندها: {} — این سندها صرفاً پیشنهاد حسابداری هستند و پیش از ثبت باید بازبینی شوند.",
                        ui_kit::num(suggestions.len())
                    ))
                    .weak()
                    .small(),
                );
            });
        });
}
