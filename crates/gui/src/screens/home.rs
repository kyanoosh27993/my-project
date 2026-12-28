//! داشبورد خانه: آمار کلی، دکمه‌های سریع و راهنمای سه‌مرحله‌ای.

use crate::app::{App, ResultsTab, Screen};
use crate::ui_kit;
use eframe::egui;

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    ui.heading("خانه");
    ui.add_space(6.0);

    let has_data = !app.project.bank_txns.is_empty() || !app.project.ledger_entries.is_empty();

    if !has_data {
        ui.label("هنوز داده‌ای بارگذاری نشده است. برای شروع می‌توانید داده نمونه داخلی را بارگذاری کنید یا از صفحه «ورود داده» فایل بانک/دفتر را وارد کنید.");
        ui.add_space(12.0);
        if ui
            .add(
                egui::Button::new(egui::RichText::new("بارگذاری داده نمونه").size(16.0))
                    .min_size(egui::vec2(220.0, 42.0)),
            )
            .clicked()
        {
            app.load_sample();
        }
        ui.add_space(12.0);
        show_guide(ui);
        return;
    }

    // ----- کارت‌های آمار -----
    let stats = app.project.result.as_ref().map(|r| r.stats.clone());
    ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
        ui_kit::stat_card(
            ui,
            "تراکنش بانکی",
            &ui_kit::num(app.project.bank_txns.len()),
        );
        ui_kit::stat_card(
            ui,
            "ثبت دفتری",
            &ui_kit::num(app.project.ledger_entries.len()),
        );
        if let Some(st) = &stats {
            let matched = st.ref_exact + st.exact + st.fuzzy + st.aggregate_b2l + st.aggregate_l2b;
            ui_kit::stat_card(ui, "تطبیق‌ها", &ui_kit::num(matched));
            ui_kit::stat_card(ui, "باز بانک", &ui_kit::num(st.unmatched_bank));
            ui_kit::stat_card(ui, "باز دفتر", &ui_kit::num(st.unmatched_ledger));
            ui_kit::stat_card(ui, "پوشش بانک", &ui_kit::pct(st.bank_coverage_pct));
        } else {
            ui_kit::stat_card(ui, "تطبیق‌ها", "—");
            ui_kit::stat_card(ui, "باز بانک", "—");
            ui_kit::stat_card(ui, "باز دفتر", "—");
            ui_kit::stat_card(ui, "پوشش بانک", "—");
        }
    });
    ui.add_space(10.0);

    // ----- دکمه‌های سریع -----
    ui.strong("اقدام سریع");
    ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
        if ui.button("ورود داده").clicked() {
            app.screen = Screen::Data;
        }
        if ui
            .button("اجرای مغایرت‌گیری")
            .on_hover_text("اجرای موتور تطبیق و سند پیشنهادی روی داده فعلی")
            .clicked()
        {
            app.run_reconciliation();
            app.screen = Screen::Results;
        }
        if ui.button("خروجی‌ها").clicked() {
            app.screen = Screen::Exports;
        }
        if ui.button("نتایج مغایرت‌گیری").clicked() {
            app.screen = Screen::Results;
        }
    });
    ui.add_space(10.0);

    if let Some(res) = app.project.result.clone() {
        ui_kit::section(ui, "خلاصه وضعیت مغایرت‌گیری", |ui| {
            let st = &res.stats;
            ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                ui.label(format!(
                    "تطبیق مرجع دقیق: {} | تطبیق دقیق: {} | فازی: {} | تجمیعی بانک→دفتر: {} | تجمیعی دفتر→بانک: {} | مغایرت مبلغ: {}",
                    ui_kit::num(st.ref_exact),
                    ui_kit::num(st.exact),
                    ui_kit::num(st.fuzzy),
                    ui_kit::num(st.aggregate_b2l),
                    ui_kit::num(st.aggregate_l2b),
                    ui_kit::num(st.amount_mismatch),
                ));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                ui.label(format!(
                    "جمع باز بانک — واریز: {} | برداشت: {}",
                    ui_kit::ial(st.sum_unmatched_bank_deposit),
                    ui_kit::ial(st.sum_unmatched_bank_withdrawal),
                ));
                ui.label(format!(
                    "جمع باز دفتر — بدهکار: {} | بستانکار: {}",
                    ui_kit::ial(st.sum_unmatched_ledger_debit),
                    ui_kit::ial(st.sum_unmatched_ledger_credit),
                ));
            });
            ui.add_space(4.0);
            if ui.button("مشاهده نتایج کامل").clicked() {
                app.screen = Screen::Results;
                app.results_tab = ResultsTab::Matches;
            }
        });
        ui.add_space(8.0);
    }

    show_guide(ui);
}

fn show_guide(ui: &mut egui::Ui) {
    ui_kit::section(ui, "راهنمای سریع (۳ مرحله)", |ui| {
        ui.label("۱. ورود داده: فایل گردش حساب بانکی و دفتر حسابداری را وارد کنید (استنتاج ستون‌ها خودکار است).");
        ui.label("۲. اجرای مغایرت‌گیری: موتور ۵ گذر تطبیق (مرجع، دقیق، فازی، تجمیعی، مغایرت مبلغ) را اجرا کنید و سندهای پیشنهادی را ببینید.");
        ui.label("۳. خروجی‌ها: نتایج را به‌صورت اکسل، CSV، گزارش HTML یا PDF ذخیره کنید؛ همه‌چیز کاملاً آفلاین.");
    });
}
