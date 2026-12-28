//! صفحه ورود داده: کارت بانک و کارت دفتر با استنتاج ستون‌ها و پیش‌نمایش.

use crate::app::{App, ImportSummary};
use crate::ui_kit;
use eframe::egui;
use std::path::PathBuf;

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    ui.heading("ورود داده");
    ui.add_space(6.0);

    // --- کارت گردش حساب بانکی ---
    ui_kit::section(ui, "گردش حساب بانکی", |ui| {
        bank_card(app, ui);
    });
    ui.add_space(8.0);

    // --- کارت گردش دفتر حسابداری ---
    ui_kit::section(ui, "گردش دفتر حسابداری", |ui| {
        ledger_card(app, ui);
    });
    ui.add_space(8.0);

    // --- داده نمونه + اجرا ---
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        if ui.button("بارگذاری داده نمونه").clicked() {
            app.load_sample();
        }
        if ui
            .button("بارگذاری نمونه PDF")
            .on_hover_text("تولید و بارگذاری گردش حساب بانکی و دفتر به‌صورت PDF فارسی (موج ۶)")
            .clicked()
        {
            app.load_pdf_sample();
        }
        if ui
            .button("اجرای مغایرت‌گیری")
            .on_hover_text("پس از ورود داده، موتور تطبیق را اجرا کنید")
            .clicked()
        {
            app.run_reconciliation();
            app.screen = crate::app::Screen::Results;
        }
    });
}

fn bank_card(app: &mut App, ui: &mut egui::Ui) {
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        if ui.button("انتخاب فایل…").clicked() {
            if let Some(path) = ui_kit::pick_open_file("گردش حساب بانکی", &["csv", "xlsx", "xls", "pdf"]) {
                app.bank_path = path.display().to_string();
                app.import_bank_from(&path);
            }
        }
        let resp = ui.add_sized(
            {
                let w = ui.available_width() - 140.0;
                [if w.is_finite() { w.max(0.0) } else { 360.0 }, 24.0]
            },
            egui::TextEdit::singleline(&mut app.bank_path)
                .hint_text("مسیر فایل CSV/Excel/PDF را وارد کنید…"),
        );
        if resp.lost_focus()
            && ui.input(|i| i.key_pressed(egui::Key::Enter))
            && !app.bank_path.trim().is_empty()
        {
            app.import_bank_from(&PathBuf::from(app.bank_path.trim()));
        }
        if ui.button("وارد کردن").clicked() && !app.bank_path.trim().is_empty() {
            app.import_bank_from(&PathBuf::from(app.bank_path.trim()));
        }
    });
    ui.add_space(4.0);
    let summary = app.bank_summary.clone();
    let preview: Vec<_> = app.project.bank_txns.iter().take(10).cloned().collect();
    let rows = app.project.bank_txns.len();
    render_summary(ui, summary.as_ref(), rows);
    render_preview(ui, &preview, true);
}

fn ledger_card(app: &mut App, ui: &mut egui::Ui) {
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        if ui.button("انتخاب فایل…").clicked() {
            if let Some(path) =
                ui_kit::pick_open_file("گردش دفتر حسابداری", &["csv", "xlsx", "xls", "pdf"])
            {
                app.ledger_path = path.display().to_string();
                app.import_ledger_from(&path);
            }
        }
        let resp = ui.add_sized(
            {
                let w = ui.available_width() - 140.0;
                [if w.is_finite() { w.max(0.0) } else { 360.0 }, 24.0]
            },
            egui::TextEdit::singleline(&mut app.ledger_path)
                .hint_text("مسیر فایل CSV/Excel/PDF را وارد کنید…"),
        );
        if resp.lost_focus()
            && ui.input(|i| i.key_pressed(egui::Key::Enter))
            && !app.ledger_path.trim().is_empty()
        {
            app.import_ledger_from(&PathBuf::from(app.ledger_path.trim()));
        }
        if ui.button("وارد کردن").clicked() && !app.ledger_path.trim().is_empty() {
            app.import_ledger_from(&PathBuf::from(app.ledger_path.trim()));
        }
    });
    ui.add_space(4.0);
    let summary = app.ledger_summary.clone();
    let preview: Vec<_> = app.project.ledger_entries.iter().take(10).cloned().collect();
    let rows = app.project.ledger_entries.len();
    render_summary(ui, summary.as_ref(), rows);
    render_preview_ledger(ui, &preview);
}

// ---------------------------------------------------------------------------
// خلاصه واردات + دلایل استنتاج + هشدارها
// ---------------------------------------------------------------------------

fn render_summary(ui: &mut egui::Ui, summary: Option<&ImportSummary>, rows: usize) {
    let Some(s) = summary else {
        if rows > 0 {
            ui.label(format!(
                "تعداد ردیف‌های بارگذاری‌شده: {}",
                ui_kit::num(rows)
            ));
        }
        return;
    };

    ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
        ui.label(format!("نام فایل: {}", s.file_name));
        ui.label(format!("تعداد ردیف‌ها: {}", ui_kit::num(s.rows)));
        ui.label(format!(
            "کدگذاری تشخیص‌داده‌شده: {}",
            s.encoding.as_deref().unwrap_or("نامشخص")
        ));
        if let Some(d) = s.delimiter {
            ui.label(format!("جداکننده: {d}"));
        }
        ui.label(format!(
            "اطمینان استنتاج: {}",
            ui_kit::pct(s.confidence * 100.0)
        ));
        if s.skipped_rows > 0 {
            ui.label(
                egui::RichText::new(format!(
                    "ردیف‌های ردشده: {}",
                    ui_kit::num(s.skipped_rows)
                ))
                .color(egui::Color32::from_rgb(196, 124, 0)),
            );
        }
    });

    if !s.pdf_evidence.is_empty() {
        ui.add_space(4.0);
        ui.strong("شواهد استخراج PDF");
        for line in &s.pdf_evidence {
            ui.label(egui::RichText::new(format!("• {line}")).small());
        }
    }

    if !s.rationale.is_empty() {
        ui.add_space(4.0);
        ui.strong("دلایل استنتاج ستون‌ها");
        for line in &s.rationale {
            ui.label(egui::RichText::new(format!("• {line}")).small());
        }
    }

    if !s.warnings.is_empty() {
        ui.add_space(4.0);
        ui.strong(
            egui::RichText::new("هشدارها").color(egui::Color32::from_rgb(196, 124, 0)),
        );
        for w in &s.warnings {
            ui.label(egui::RichText::new(format!("⚠ {w}")).small());
        }
    }
}

fn render_preview(ui: &mut egui::Ui, txns: &[mghb_core::models::BankTxn], _bank: bool) {
    if txns.is_empty() {
        return;
    }
    ui.add_space(4.0);
    ui.strong("پیش‌نمایش ۱۰ ردیف اول");
    egui::Grid::new("bank_preview")
        .striped(true)
        .num_columns(4)
        .min_col_width(90.0)
        .show(ui, |ui| {
            ui.strong("تاریخ");
            ui.strong("شرح");
            ui.strong("بستانکار (واریز)");
            ui.strong("بدهکار (برداشت)");
            ui.end_row();
            for t in txns {
                ui.label(t.date.to_persian_string());
                ui.add(egui::Label::new(egui::RichText::new(&t.desc).small()).truncate());
                if t.deposit > 0 {
                    ui.label(ui_kit::ial(t.deposit));
                } else {
                    ui.label("—");
                }
                if t.withdrawal > 0 {
                    ui.label(ui_kit::ial(t.withdrawal));
                } else {
                    ui.label("—");
                }
                ui.end_row();
            }
        });
}

fn render_preview_ledger(ui: &mut egui::Ui, entries: &[mghb_core::models::LedgerEntry]) {
    if entries.is_empty() {
        return;
    }
    ui.add_space(4.0);
    ui.strong("پیش‌نمایش ۱۰ ردیف اول");
    egui::Grid::new("ledger_preview")
        .striped(true)
        .num_columns(5)
        .min_col_width(90.0)
        .show(ui, |ui| {
            ui.strong("تاریخ");
            ui.strong("شماره سند");
            ui.strong("شرح");
            ui.strong("بدهکار");
            ui.strong("بستانکار");
            ui.end_row();
            for e in entries {
                ui.label(e.date.to_persian_string());
                ui.label(e.doc_no.clone().unwrap_or_else(|| "—".to_string()));
                ui.add(egui::Label::new(egui::RichText::new(&e.desc).small()).truncate());
                if e.debit > 0 {
                    ui.label(ui_kit::ial(e.debit));
                } else {
                    ui.label("—");
                }
                if e.credit > 0 {
                    ui.label(ui_kit::ial(e.credit));
                } else {
                    ui.label("—");
                }
                ui.end_row();
            }
        });
}
