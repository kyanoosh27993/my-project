//! صفحه نتایج مغایرت‌گیری: تب‌های تطبیق‌ها / باز بانک / باز دفتر / مغایرت مبلغ.

use crate::app::{App, ResultsTab};
use crate::ui_kit;
use eframe::egui;
use mghb_core::models::ReconciliationResult;

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    ui.heading("نتایج مغایرت‌گیری");
    ui.add_space(6.0);

    if app.project.result.is_none() {
        ui.label("هنوز نتیجه‌ای وجود ندارد. ابتدا داده را وارد کرده و مغایرت‌گیری را اجرا کنید.");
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

    let result = match app.project.result.clone() {
        Some(r) => r,
        None => return,
    };

    // خلاصه بالا
    let st = &result.stats;
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        ui.label(format!("تطبیق‌ها: {}", ui_kit::num(result.matches.len())));
        ui.separator();
        ui.label(format!("باز بانک: {}", ui_kit::num(st.unmatched_bank)));
        ui.label(format!("باز دفتر: {}", ui_kit::num(st.unmatched_ledger)));
        ui.separator();
        ui.label(format!("پوشش بانک: {}", ui_kit::pct(st.bank_coverage_pct)));
        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
            if ui.small_button("اجرای مجدد").clicked() {
                app.run_reconciliation();
                app.push_toast("مغایرت‌گیری دوباره اجرا شد.", crate::app::ToastKind::Info);
            }
        });
    });
    ui.add_space(6.0);

    ui_kit::tab_row(ui, &mut app.results_tab, &ResultsTab::ALL);
    ui.separator();

    egui::ScrollArea::vertical()
        .auto_shrink(false)
        .show(ui, |ui| match app.results_tab {
            ResultsTab::Matches => matches_tab(app, ui, &result),
            ResultsTab::UnmatchedBank => unmatched_bank_tab(ui, &result),
            ResultsTab::UnmatchedLedger => unmatched_ledger_tab(ui, &result),
            ResultsTab::AmountMismatch => mismatch_tab(app, ui, &result),
        });
}

// ---------------------------------------------------------------------------
// تب تطبیق‌ها
// ---------------------------------------------------------------------------

fn matches_tab(app: &mut App, ui: &mut egui::Ui, result: &ReconciliationResult) {
    if result.matches.is_empty() {
        ui.label("تطبیقی یافت نشد.");
        return;
    }
    egui::Grid::new("matches_grid")
        .striped(true)
        .num_columns(8)
        .min_col_width(70.0)
        .show(ui, |ui| {
            header(
                ui,
                &[
                    "نوع",
                    "تاریخ بانک",
                    "شرح بانک",
                    "مبلغ",
                    "تاریخ دفتر",
                    "شرح دفتر",
                    "اطمینان",
                    "شواهد",
                ],
            );
            for m in &result.matches {
                let (b, l) = resolve_sides(
                    app,
                    m.bank_ids.first().copied(),
                    m.ledger_ids.first().copied(),
                );

                ui.label(
                    egui::RichText::new(m.kind.label_fa())
                        .color(ui_kit::kind_color(m.kind))
                        .small(),
                );
                ui.label(
                    b.as_ref()
                        .map(|t| t.date.to_persian_string())
                        .unwrap_or_else(|| "—".into()),
                );
                let extra_b = if m.bank_ids.len() > 1 {
                    format!(" (+{} ردیف)", ui_kit::num(m.bank_ids.len() - 1))
                } else {
                    String::new()
                };
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(format!(
                            "{}{}",
                            b.as_ref().map(|t| t.desc.as_str()).unwrap_or("—"),
                            extra_b
                        ))
                        .small(),
                    )
                    .truncate(),
                );
                if m.kind == mghb_core::models::MatchKind::AmountMismatch {
                    ui.label(
                        egui::RichText::new(ui_kit::ial(m.amount_bank))
                            .color(ui_kit::kind_color(m.kind)),
                    );
                } else {
                    ui.label(ui_kit::ial(m.amount_bank));
                }
                ui.label(
                    l.as_ref()
                        .map(|e| e.date.to_persian_string())
                        .unwrap_or_else(|| "—".into()),
                );
                let extra_l = if m.ledger_ids.len() > 1 {
                    format!(" (+{} ردیف)", ui_kit::num(m.ledger_ids.len() - 1))
                } else {
                    String::new()
                };
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(format!(
                            "{}{}",
                            l.as_ref().map(|e| e.desc.as_str()).unwrap_or("—"),
                            extra_l
                        ))
                        .small(),
                    )
                    .truncate(),
                );
                ui.label(
                    egui::RichText::new(ui_kit::conf_pct(m.confidence))
                        .color(ui_kit::conf_color(m.confidence)),
                );
                ui.add(
                    egui::Label::new(egui::RichText::new(m.evidence.join(" | ")).weak().small())
                        .truncate(),
                );
                ui.end_row();
            }
        });
}

// ---------------------------------------------------------------------------
// تب بانک بدون ثبت
// ---------------------------------------------------------------------------

fn unmatched_bank_tab(ui: &mut egui::Ui, result: &ReconciliationResult) {
    if result.unmatched_bank.is_empty() {
        ui.label("همه تراکنش‌های بانکی تطبیق داده شده‌اند. ✔");
        return;
    }
    egui::Grid::new("unmatched_bank_grid")
        .striped(true)
        .num_columns(5)
        .min_col_width(80.0)
        .show(ui, |ui| {
            header(ui, &["تاریخ", "شرح", "واریز", "برداشت", "ارجاع"]);
            for t in &result.unmatched_bank {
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
                ui.label(t.reference.clone().unwrap_or_else(|| "—".into()));
                ui.end_row();
            }
            ui.strong("جمع");
            ui.strong("");
            ui.strong(ui_kit::ial(result.stats.sum_unmatched_bank_deposit));
            ui.strong(ui_kit::ial(result.stats.sum_unmatched_bank_withdrawal));
            ui.strong("");
            ui.end_row();
        });
}

// ---------------------------------------------------------------------------
// تب دفتر بدون مبنا
// ---------------------------------------------------------------------------

fn unmatched_ledger_tab(ui: &mut egui::Ui, result: &ReconciliationResult) {
    if result.unmatched_ledger.is_empty() {
        ui.label("همه ثبت‌های دفتری مبنا پیدا کرده‌اند. ✔");
        return;
    }
    egui::Grid::new("unmatched_ledger_grid")
        .striped(true)
        .num_columns(6)
        .min_col_width(80.0)
        .show(ui, |ui| {
            header(
                ui,
                &["تاریخ", "شماره سند", "شرح", "بدهکار", "بستانکار", "حساب"],
            );
            for e in &result.unmatched_ledger {
                ui.label(e.date.to_persian_string());
                ui.label(e.doc_no.clone().unwrap_or_else(|| "—".into()));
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
                ui.label(e.account.clone().unwrap_or_else(|| "—".into()));
                ui.end_row();
            }
            ui.strong("جمع");
            ui.strong("");
            ui.strong("");
            ui.strong(ui_kit::ial(result.stats.sum_unmatched_ledger_debit));
            ui.strong(ui_kit::ial(result.stats.sum_unmatched_ledger_credit));
            ui.strong("");
            ui.end_row();
        });
}

// ---------------------------------------------------------------------------
// تب مغایرت مبلغ (قرمز ملایم)
// ---------------------------------------------------------------------------

fn mismatch_tab(app: &mut App, ui: &mut egui::Ui, result: &ReconciliationResult) {
    let mismatches: Vec<_> = result
        .matches
        .iter()
        .filter(|m| m.kind == mghb_core::models::MatchKind::AmountMismatch)
        .collect();
    if mismatches.is_empty() {
        ui.label("مغایرت مبلغی با مرجع یکسان یافت نشد. ✔");
        return;
    }
    // جدول مغایرت‌ها روی پس‌زمینه قرمز ملایم + متن قرمز
    let red_bg = ui_kit::soft_red_bg(ui);
    egui::Frame::new()
        .fill(red_bg)
        .corner_radius(6.0)
        .inner_margin(egui::Margin::same(8))
        .show(ui, |ui| {
            egui::Grid::new("mismatch_grid")
                .num_columns(7)
                .min_col_width(70.0)
                .show(ui, |ui| {
                    header(
                        ui,
                        &[
                            "تاریخ بانک",
                            "شرح بانک",
                            "مبلغ بانک",
                            "مبلغ دفتر",
                            "اختلاف",
                            "اطمینان",
                            "شواهد",
                        ],
                    );
                    for m in &mismatches {
                        let (b, _l) = resolve_sides(
                            app,
                            m.bank_ids.first().copied(),
                            m.ledger_ids.first().copied(),
                        );
                        ui.label(
                            b.as_ref()
                                .map(|t| t.date.to_persian_string())
                                .unwrap_or_else(|| "—".into()),
                        );
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(
                                    b.as_ref().map(|t| t.desc.as_str()).unwrap_or("—"),
                                )
                                .small()
                                .color(egui::Color32::from_rgb(170, 40, 40)),
                            )
                            .truncate(),
                        );
                        ui.label(
                            egui::RichText::new(ui_kit::ial(m.amount_bank))
                                .color(egui::Color32::from_rgb(170, 40, 40)),
                        );
                        ui.label(
                            egui::RichText::new(ui_kit::ial(m.amount_ledger))
                                .color(egui::Color32::from_rgb(170, 40, 40)),
                        );
                        ui.label(
                            egui::RichText::new(ui_kit::ial(m.amount_diff))
                                .strong()
                                .color(egui::Color32::from_rgb(196, 30, 30)),
                        );
                        ui.label(
                            egui::RichText::new(ui_kit::conf_pct(m.confidence))
                                .color(ui_kit::conf_color(m.confidence)),
                        );
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(m.evidence.join(" | ")).weak().small(),
                            )
                            .truncate(),
                        );
                        ui.end_row();
                    }
                });
        });
}

// ---------------------------------------------------------------------------
// ابزار مشترک
// ---------------------------------------------------------------------------

fn header(ui: &mut egui::Ui, cols: &[&str]) {
    for c in cols {
        ui.strong(egui::RichText::new(*c).size(14.0));
    }
    ui.end_row();
}

fn resolve_sides(
    app: &App,
    bank_idx: Option<usize>,
    ledger_idx: Option<usize>,
) -> (
    Option<mghb_core::models::BankTxn>,
    Option<mghb_core::models::LedgerEntry>,
) {
    let b = bank_idx.and_then(|i| app.project.bank_txns.get(i).cloned());
    let l = ledger_idx.and_then(|i| app.project.ledger_entries.get(i).cloned());
    (b, l)
}
