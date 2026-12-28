//! صفحهٔ «نتایج مغایرت‌گیری»: چهار برگه (تطبیق‌ها، بانک بدون ثبت، دفتر بدون مبنا، مغایرت مبلغ)
//! با جدول مجازی، جزئیات شواهد هر تطبیق، و سندهای پیشنهادی.

use eframe::egui;
use mghb_core::models::{MatchKind, ReconciliationResult};
use mghb_core::persian::to_persian_digits;

use crate::app::App;
use crate::icons::Icon;
use crate::rtl;
use crate::shell::Breakpoint;
use crate::table::{self, Cell, Col};
use crate::theme::{self, Tone};
use crate::widgets as w;

pub fn show(app: &mut App, ui: &mut egui::Ui, bp: Breakpoint, t: crate::theme::Tokens) {
    crate::pages::page_header(
        app,
        ui,
        "نتایج مغایرت‌گیری",
        "چه چیزی تطبیق شد، چه چیزی باز ماند و چرا — با شواهد",
        |app, ui| {
            let mut run = false;
            if ui.is_enabled() {
                run =
                    w::button(ui, "اجرای دوباره", Some(Icon::Refresh), w::Btn::Secondary).clicked();
            }
            if w::button(ui, "خروجی‌ها", Some(Icon::Export), w::Btn::Primary).clicked() {
                app.page = crate::app::Page::Exports;
            }
            if run {
                app.run_reconciliation();
                app.push_toast("مغایرت‌گیری دوباره اجرا شد.", crate::app::ToastKind::Success);
            }
        },
    );
    let Some(res) = app.project.result.clone() else {
        w::card(
            ui,
            ui.available_width().min(560.0),
            160.0,
            Some("هنوز نتیجه‌ای نیست"),
            None,
            |ui| {
                w::label_wrap(
                    ui,
                    "برای دیدن نتایج، فایل‌ها را وارد و بازبینی کنید و سپس مغایرت‌گیری را اجرا کنید.",
                    t.type_.body,
                    t.text2,
                );
                ui.add_space(8.0);
                if w::button(ui, "اجرای مغایرت‌گیری", Some(Icon::Play), w::Btn::Primary).clicked()
                {
                    app.run_reconciliation();
                    app.push_toast("مغایرت‌گیری اجرا شد.", crate::app::ToastKind::Success);
                }
            },
        );
        return;
    };
    let phone = bp == Breakpoint::Phone;
    if phone {
        phone_show(app, ui, &res, t);
        return;
    }
    let s = &res.stats;
    let items: [(&str, Option<usize>); 4] = [
        ("تطبیق‌ها", Some(res.matches.len())),
        ("بانک بدون ثبت", Some(res.unmatched_bank.len())),
        ("دفتر بدون مبنا", Some(res.unmatched_ledger.len())),
        ("مغایرت مبلغ", Some(s.amount_mismatch)),
    ];
    // خلاصهٔ آمار
    w::row(ui, 30.0, |ui| {
        w::status(
            ui,
            &format!(
                "پوشش {}٪",
                to_persian_digits(&format!("{:.0}", s.bank_coverage_pct))
            ),
            Tone::Ok,
        );
        w::status(
            ui,
            &format!("تطبیق با مرجع {}", w::fmt_num(s.ref_exact as i64)),
            Tone::Ok,
        );
        w::status(
            ui,
            &format!("تقریبی {}", w::fmt_num(s.fuzzy as i64)),
            Tone::Info,
        );
        w::status(
            ui,
            &format!(
                "تجمیعی {}",
                w::fmt_num((s.aggregate_b2l + s.aggregate_l2b) as i64)
            ),
            Tone::Info,
        );
    });
    ui.add_space(4.0);
    w::row(ui, t.touch, |ui| {
        let items: Vec<(&str, Option<usize>)> = items.to_vec();
        w::segmented(
            ui,
            &items.iter().map(|(a, b)| (*a, *b)).collect::<Vec<_>>(),
            &mut app.results_tab,
            "results-tabs",
        );
    });
    ui.add_space(4.0);
    let tab = app.results_tab.min(3);
    let mut selected: Option<usize> = None;
    let mut detail: Option<String> = None;
    match tab {
        0 => tab_matches(app, ui, &res, phone, t, &mut selected, &mut detail),
        1 => tab_unmatched_bank(app, ui, &res, phone, t, &mut detail),
        2 => tab_unmatched_ledger(app, ui, &res, phone, t, &mut detail),
        _ => tab_mismatch(app, ui, &res, phone, t, &mut detail),
    }
    // پنل شواهد انتخاب‌شده
    if let Some(d) = detail {
        w::card(
            ui,
            ui.available_width(),
            0.0,
            Some("شواهد"),
            None,
            |ui| {
                for line in d.lines() {
                    w::label_s(ui, line, t.type_.small, t.text2);
                }
            },
        );
    }
    if selected.is_some() {
        app.results_tab = tab;
    }
    // سندهای پیشنهادی
    ui.add_space(8.0);
    w::section_title(ui, "سندهای پیشنهادی");
    let sug = app.project.suggestions.clone();
    if sug.is_empty() {
        w::label_weak(ui, "سند پیشنهادی‌ای نیست.");
        return;
    }
    let cols = vec![
        Col::fixed("تاریخ", 92.0),
        Col::fixed("سند", 70.0),
        Col::fill("شرح", 3.0),
        Col::fill("بدهکار", 1.6),
        Col::fill("بستانکار", 1.6),
        Col::fixed("مبلغ", 104.0),
        Col::fixed("اطمینان", 96.0),
    ];
    let reserved = 150.0;
    let h = (ui.available_height() - reserved).max(96.0);
    let mut state = std::mem::take(&mut app.review.table);
    let (mut sui, _) = w::sub_ui(ui, egui::vec2(ui.available_width(), h));
    table::show(
        &mut sui,
        "suggestions",
        &cols,
        sug.len(),
        &mut state,
        t.row_height,
        |ui, r, c, rect, _| {
            let s = &sug[r];
            let cell = match c {
                0 => Cell::num(s.date.to_persian_string()),
                1 => Cell::num(to_persian_digits(&s.doc_no)),
                2 => Cell::text(s.desc.clone()),
                3 => Cell::text(s.debit_account.clone()),
                4 => Cell::text(s.credit_account.clone()),
                5 => Cell::num(w::fmt_num(s.amount)),
                _ => Cell::num(format!("{}٪", to_persian_digits(&s.confidence.to_string()))),
            };
            table::draw_cell(ui, rect, egui::Id::unique(("sug", r, c)), &cell, false);
        },
    );
    app.review.table = state;
}

fn tab_matches(
    app: &mut App,
    ui: &mut egui::Ui,
    res: &ReconciliationResult,
    phone: bool,
    t: crate::theme::Tokens,
    selected: &mut Option<usize>,
    detail: &mut Option<String>,
) {
    let cols = vec![
        Col::fixed("نوع", 160.0),
        Col::fixed("تاریخ بانک", 86.0),
        Col::fill("شرح بانک", 3.0),
        Col::fixed("تاریخ دفتر", 86.0),
        Col::fill("شرح دفتر", 2.0),
        Col::fixed("مبلغ", 104.0),
        Col::fixed("اطمینان", 96.0),
    ];
    let rows = res.matches.len();
    let mut state = std::mem::take(&mut app.review.table);
    state.sort = None;
    let h = (ui.available_height() - 250.0).max(160.0);
    let (mut tui, _) = w::sub_ui(ui, egui::vec2(ui.available_width(), h));
    let out = table::show(
        &mut tui,
        if phone { "m-cards" } else { "matches" },
        &cols,
        rows,
        &mut state,
        if phone { 64.0 } else { t.row_height },
        |ui, r, c, rect, sel| {
            let m = &res.matches[r];
            let bank = m
                .bank_ids
                .first()
                .and_then(|i| app.project.bank_txns.get(*i));
            let ledger = m
                .ledger_ids
                .first()
                .and_then(|i| app.project.ledger_entries.get(*i));
            let tone = match m.kind {
                MatchKind::AmountMismatch => Tone::Bad,
                MatchKind::Fuzzy => Tone::Info,
                _ => Tone::Ok,
            };
            if phone {
                let (bd, ld) = (
                    bank.map(|b| b.date.to_string()).unwrap_or_default(),
                    ledger.map(|l| l.date.to_string()).unwrap_or_default(),
                );
                let txt = format!("{} · {} ↔ {}", m.kind.label_fa(), bd, ld);
                let l1 = rtl::layout_line(ui.ctx(), &txt, crate::app::font(t.type_.body), t.text1);
                rtl::paint_line(
                    ui,
                    egui::pos2(rect.right() - 8.0 - l1.size.x, rect.top() + 6.0),
                    &l1,
                );
                let desc = format!(
                    "{} / {}",
                    bank.map(|b| b.desc.clone()).unwrap_or_default(),
                    ledger.map(|l| l.desc.clone()).unwrap_or_default()
                );
                w::label_right(ui, &desc, rect.width() - 16.0, t.type_.small, t.text2);
                let _ = (c, sel);
                return;
            }
            let cell = match c {
                0 => Cell::text(m.kind.label_fa()).tone(tone),
                1 => Cell::num(bank.map(|b| b.date.to_persian_string()).unwrap_or_default()),
                2 => Cell::text(bank.map(|b| b.desc.clone()).unwrap_or_default()),
                3 => Cell::num(
                    ledger
                        .map(|l| l.date.to_persian_string())
                        .unwrap_or_default(),
                ),
                4 => Cell::text(ledger.map(|l| l.desc.clone()).unwrap_or_default()),
                5 => Cell::num(w::fmt_num(m.amount_bank)),
                _ => Cell::num(format!("{}٪", to_persian_digits(&m.confidence.to_string()))),
            };
            table::draw_cell(ui, rect, egui::Id::unique(("m", r, c)), &cell, sel);
        },
    );
    app.review.table = state;
    if let Some((r, _)) = out.cell_clicks.last() {
        let m = &res.matches[*r];
        *selected = Some(*r);
        *detail = Some(format!(
            "{} — اطمینان {}٪\nبانک: {} ردیف · دفتر: {} ثبت\n{}\n{}",
            m.kind.label_fa(),
            to_persian_digits(&m.confidence.to_string()),
            to_persian_digits(&m.bank_ids.len().to_string()),
            to_persian_digits(&m.ledger_ids.len().to_string()),
            m.evidence.join("\n"),
            if m.kind == MatchKind::AmountMismatch {
                format!("اختلاف: {} ریال", w::fmt_num(m.amount_diff))
            } else {
                String::new()
            }
        ));
    }
}

fn tab_unmatched_bank(
    app: &mut App,
    ui: &mut egui::Ui,
    res: &ReconciliationResult,
    phone: bool,
    t: crate::theme::Tokens,
    detail: &mut Option<String>,
) {
    let cols = vec![
        Col::fixed("تاریخ", 100.0),
        Col::fill("شرح", 3.0),
        Col::fixed("واریز", 110.0),
        Col::fixed("برداشت", 110.0),
        Col::fixed("مرجع", 110.0),
    ];
    let mut state = std::mem::take(&mut app.review.table);
    state.sort = None;
    let h = (ui.available_height() - 200.0).max(160.0);
    let (mut tui, _) = w::sub_ui(ui, egui::vec2(ui.available_width(), h));
    let out = table::show(
        &mut tui,
        "unmatched-bank",
        &cols,
        res.unmatched_bank.len(),
        &mut state,
        if phone { 60.0 } else { t.row_height },
        |ui, r, c, rect, _| {
            let b = &res.unmatched_bank[r];
            if phone {
                let l = rtl::layout_line(
                    ui.ctx(),
                    &b.date.to_persian_string(),
                    crate::widgets::num_font(t.type_.small, false),
                    t.text2,
                );
                rtl::paint_line(
                    ui,
                    egui::pos2(rect.right() - 8.0 - l.size.x, rect.top() + 6.0),
                    &l,
                );
                w::label_right(ui, &b.desc, rect.width() - 16.0, t.type_.body, t.text1);
                let amt = format!("+{} −{}", w::fmt_num(b.deposit), w::fmt_num(b.withdrawal));
                let l3 = rtl::layout_line(
                    ui.ctx(),
                    &amt,
                    crate::widgets::num_font(t.type_.small, false),
                    t.bad,
                );
                rtl::paint_line(
                    ui,
                    egui::pos2(
                        rect.right() - 8.0 - l3.size.x,
                        rect.bottom() - 6.0 - l3.size.y,
                    ),
                    &l3,
                );
                let _ = c;
                return;
            }
            let cell = match c {
                0 => Cell::num(b.date.to_persian_string()),
                1 => Cell::text(b.desc.clone()),
                2 => Cell::num(if b.deposit == 0 {
                    "—".into()
                } else {
                    w::fmt_num(b.deposit)
                })
                .color(t.ok),
                3 => Cell::num(if b.withdrawal == 0 {
                    "—".into()
                } else {
                    w::fmt_num(b.withdrawal)
                })
                .color(t.bad),
                _ => Cell::text(b.reference.clone().unwrap_or_default()),
            };
            table::draw_cell(ui, rect, egui::Id::unique(("ub", r, c)), &cell, false);
        },
    );
    app.review.table = state;
    if let Some((r, _)) = out.cell_clicks.last() {
        let b = &res.unmatched_bank[*r];
        *detail = Some(format!(
            "تراکنش بانکی بدون ثبت دفتری: {} «{}» — واریز {} / برداشت {} ریال",
            b.date.to_persian_string(),
            b.desc,
            w::fmt_num(b.deposit),
            w::fmt_num(b.withdrawal)
        ));
    }
}

fn tab_unmatched_ledger(
    app: &mut App,
    ui: &mut egui::Ui,
    res: &ReconciliationResult,
    phone: bool,
    t: crate::theme::Tokens,
    detail: &mut Option<String>,
) {
    let cols = vec![
        Col::fixed("تاریخ", 100.0),
        Col::fixed("سند", 90.0),
        Col::fill("شرح", 3.0),
        Col::fixed("بدهکار", 110.0),
        Col::fixed("بستانکار", 110.0),
        Col::fixed("حساب", 120.0),
    ];
    let mut state = std::mem::take(&mut app.review.table);
    state.sort = None;
    let h = (ui.available_height() - 200.0).max(160.0);
    let (mut tui, _) = w::sub_ui(ui, egui::vec2(ui.available_width(), h));
    let out = table::show(
        &mut tui,
        "unmatched-ledger",
        &cols,
        res.unmatched_ledger.len(),
        &mut state,
        if phone { 60.0 } else { t.row_height },
        |ui, r, c, rect, _| {
            let l = &res.unmatched_ledger[r];
            if phone {
                let l1 = rtl::layout_line(
                    ui.ctx(),
                    &l.date.to_persian_string(),
                    crate::widgets::num_font(t.type_.small, false),
                    t.text2,
                );
                rtl::paint_line(
                    ui,
                    egui::pos2(rect.right() - 8.0 - l1.size.x, rect.top() + 6.0),
                    &l1,
                );
                w::label_right(ui, &l.desc, rect.width() - 16.0, t.type_.body, t.text1);
                let amt = format!(
                    "بدهکار {} · بستانکار {}",
                    w::fmt_num(l.debit),
                    w::fmt_num(l.credit)
                );
                let l3 = rtl::layout_line(ui.ctx(), &amt, crate::app::font(t.type_.caption), t.fix);
                rtl::paint_line(
                    ui,
                    egui::pos2(
                        rect.right() - 8.0 - l3.size.x,
                        rect.bottom() - 6.0 - l3.size.y,
                    ),
                    &l3,
                );
                let _ = c;
                return;
            }
            let cell = match c {
                0 => Cell::num(l.date.to_persian_string()),
                1 => Cell::num(to_persian_digits(&l.doc_no.clone().unwrap_or_default())),
                2 => Cell::text(l.desc.clone()),
                3 => Cell::num(if l.debit == 0 {
                    "—".into()
                } else {
                    w::fmt_num(l.debit)
                })
                .color(t.bad),
                4 => Cell::num(if l.credit == 0 {
                    "—".into()
                } else {
                    w::fmt_num(l.credit)
                })
                .color(t.ok),
                _ => Cell::text(l.account.clone().unwrap_or_default()),
            };
            table::draw_cell(ui, rect, egui::Id::unique(("ul", r, c)), &cell, false);
        },
    );
    app.review.table = state;
    if let Some((r, _)) = out.cell_clicks.last() {
        let l = &res.unmatched_ledger[*r];
        *detail = Some(format!(
            "ثبت دفتری بدون مبنای بانکی: {} سند {} «{}» — {} ریال (نیازمند بررسی)",
            l.date.to_persian_string(),
            to_persian_digits(&l.doc_no.clone().unwrap_or_default()),
            l.desc,
            w::fmt_num(l.amount())
        ));
    }
}

fn tab_mismatch(
    app: &mut App,
    ui: &mut egui::Ui,
    res: &ReconciliationResult,
    phone: bool,
    t: crate::theme::Tokens,
    detail: &mut Option<String>,
) {
    let mism: Vec<&mghb_core::models::Match> = res
        .matches
        .iter()
        .filter(|m| m.kind == MatchKind::AmountMismatch)
        .collect();
    let cols = vec![
        Col::fixed("شرح بانک", 200.0),
        Col::fixed("شرح دفتر", 200.0),
        Col::fixed("مبلغ بانک", 110.0),
        Col::fixed("مبلغ دفتر", 110.0),
        Col::fixed("اختلاف", 110.0),
    ];
    let mut state = std::mem::take(&mut app.review.table);
    state.sort = None;
    let h = (ui.available_height() - 200.0).max(160.0);
    let (mut tui, _) = w::sub_ui(ui, egui::vec2(ui.available_width(), h));
    let out = table::show(
        &mut tui,
        "mismatch",
        &cols,
        mism.len(),
        &mut state,
        if phone { 64.0 } else { t.row_height },
        |ui, r, c, rect, _| {
            let m = mism[r];
            let bank = m
                .bank_ids
                .first()
                .and_then(|i| app.project.bank_txns.get(*i));
            let ledger = m
                .ledger_ids
                .first()
                .and_then(|i| app.project.ledger_entries.get(*i));
            if phone {
                let txt = format!(
                    "{} ↔ {}",
                    bank.map(|b| b.desc.clone()).unwrap_or_default(),
                    ledger.map(|l| l.desc.clone()).unwrap_or_default()
                );
                w::label_right(ui, &txt, rect.width() - 16.0, t.type_.body, t.text1);
                let amt = format!(
                    "بانک {} · دفتر {} · اختلاف {}",
                    w::fmt_num(m.amount_bank),
                    w::fmt_num(m.amount_ledger),
                    w::fmt_num(m.amount_diff.abs())
                );
                let l3 = rtl::layout_line(ui.ctx(), &amt, crate::app::font(t.type_.caption), t.bad);
                rtl::paint_line(
                    ui,
                    egui::pos2(
                        rect.right() - 8.0 - l3.size.x,
                        rect.bottom() - 6.0 - l3.size.y,
                    ),
                    &l3,
                );
                let _ = c;
                return;
            }
            let cell = match c {
                0 => Cell::text(bank.map(|b| b.desc.clone()).unwrap_or_default()),
                1 => Cell::text(ledger.map(|l| l.desc.clone()).unwrap_or_default()),
                2 => Cell::num(w::fmt_num(m.amount_bank)),
                3 => Cell::num(w::fmt_num(m.amount_ledger)),
                _ => Cell::num(w::fmt_num(m.amount_diff.abs())).color(t.bad),
            };
            table::draw_cell(ui, rect, egui::Id::unique(("mm", r, c)), &cell, false);
        },
    );
    app.review.table = state;
    if let Some((r, _)) = out.cell_clicks.last() {
        let m = mism[*r];
        *detail = Some(format!(
            "مغایرت مبلغ — بانک {} / دفتر {} / اختلاف {} ریال\n{}",
            w::fmt_num(m.amount_bank),
            w::fmt_num(m.amount_ledger),
            w::fmt_num(m.amount_diff),
            m.evidence.join("\n")
        ));
    }
    let _ = theme::Tone::Neutral;
}

// ---------------------------------------------------------------------------
// گوشی: آمار ۲×۲، تب‌های کوتاه، فهرست کارت‌ها (به‌جای جدول‌های پهن)
// ---------------------------------------------------------------------------

/// کارت نتیجه در گوشی: ۳ سطر راست‌چین + نوار لبه
fn res_card(
    ui: &mut egui::Ui,
    t: crate::theme::Tokens,
    l1: &str,
    l2: &str,
    l3: &str,
    c1: egui::Color32,
    c2: egui::Color32,
    c3: egui::Color32,
    tone: Tone,
    h: f32,
) -> egui::Response {
    let (rect, resp) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), h), egui::Sense::click());
    let p = ui.painter().clone();
    p.rect_filled(rect, t.r_card(), theme::with_alpha(t.text3, 0.05));
    p.rect_stroke(
        rect,
        t.r_card(),
        egui::Stroke::new(1.0, t.card_border),
        egui::StrokeKind::Middle,
    );
    p.rect_filled(
        egui::Rect::from_min_max(
            egui::pos2(rect.right() - 3.0, rect.top() + 6.0),
            egui::pos2(rect.right(), rect.bottom() - 6.0),
        ),
        egui::CornerRadius::same(2),
        t.tone(tone),
    );
    let x_right = rect.right() - 14.0;
    let x_left = rect.left() + 14.0;
    let mut y = rect.top() + 7.0;
    for (text, color, size, bold) in [
        (l1, c1, t.type_.small, false),
        (l2, c2, t.type_.body, false),
        (l3, c3, t.type_.body, true),
    ] {
        let fid = if bold {
            crate::app::font_bold(size)
        } else {
            crate::app::font(size)
        };
        let full =
            egui::Rect::from_min_max(egui::pos2(x_left, y), egui::pos2(x_right, y + size * 1.6));
        w::paint_text_right(ui, full, text, fid, color);
        y += size * 1.6 + 3.0;
    }
    resp
}

/// فهرست کارت‌ها با ارتفاع ثابت
fn card_list(
    ui: &mut egui::Ui,
    id: &str,
    n: usize,
    row_h: f32,
    mut draw: impl FnMut(&mut egui::Ui, usize, f32),
) {
    let width = ui.available_width();
    let top = ui.cursor().min.y.max(ui.max_rect().top());
    let h = (ui.max_rect().bottom() - top - 4.0).max(120.0);
    let rect = egui::Rect::from_min_size(
        egui::pos2(ui.max_rect().left().max(ui.clip_rect().left()), top),
        egui::vec2(width, h),
    );
    let (mut sui, _) = w::sub_ui(ui, egui::vec2(width, h));
    sui.set_clip_rect(rect.intersect(ui.clip_rect()));
    egui::ScrollArea::vertical()
        .id_salt(egui::Id::unique(id))
        .auto_shrink([false, false])
        .show_rows(&mut sui, row_h, n, |ui, range| {
            let w = ui.available_width();
            for r in range {
                draw(ui, r, w);
            }
        });
}

fn phone_show(
    app: &mut App,
    ui: &mut egui::Ui,
    res: &ReconciliationResult,
    t: crate::theme::Tokens,
) {
    let s = &res.stats;
    // آمار ۲×۲
    let stats: [(&str, String, Tone); 4] = [
        (
            "پوشش",
            format!(
                "{}٪",
                to_persian_digits(&format!("{:.0}", s.bank_coverage_pct))
            ),
            Tone::Ok,
        ),
        (
            "تطبیق",
            w::fmt_num((s.ref_exact + s.exact + s.fuzzy) as i64),
            Tone::Ok,
        ),
        (
            "تجمیعی",
            w::fmt_num((s.aggregate_b2l + s.aggregate_l2b) as i64),
            Tone::Info,
        ),
        (
            "مغایرت مبلغ",
            w::fmt_num(s.amount_mismatch as i64),
            Tone::Bad,
        ),
    ];
    for pair in stats.chunks(2) {
        w::row(ui, 28.0, |ui| {
            for (label, val, tone) in pair {
                w::status(ui, &format!("{label} {val}"), *tone);
                ui.add_space(6.0);
            }
        });
    }
    ui.add_space(4.0);
    // تب‌های کوتاه
    let items: [(&str, Option<usize>); 4] = [
        ("تطبیق‌ها", Some(res.matches.len())),
        ("بانک", Some(res.unmatched_bank.len())),
        ("دفتر", Some(res.unmatched_ledger.len())),
        ("مغایرت", Some(s.amount_mismatch)),
    ];
    w::row(ui, t.touch, |ui| {
        let v: Vec<(&str, Option<usize>)> = items.to_vec();
        w::segmented(ui, &v, &mut app.results_tab, "results-tabs");
    });
    ui.add_space(6.0);
    let tab = app.results_tab.min(3);
    let mut detail: Option<String> = None;
    match tab {
        0 => {
            let n = res.matches.len();
            card_list(ui, "ph-matches", n, 92.0, |ui, r, _| {
                let m = &res.matches[r];
                let bank = m
                    .bank_ids
                    .first()
                    .and_then(|i| app.project.bank_txns.get(*i));
                let ledger = m
                    .ledger_ids
                    .first()
                    .and_then(|i| app.project.ledger_entries.get(*i));
                let tone = match m.kind {
                    MatchKind::AmountMismatch => Tone::Bad,
                    MatchKind::Fuzzy => Tone::Info,
                    _ => Tone::Ok,
                };
                let l1 = format!(
                    "{} · {}",
                    m.kind.label_fa(),
                    bank.map(|b| b.date.to_persian_string()).unwrap_or_default()
                );
                let l2 = format!(
                    "{} ↔ {}",
                    bank.map(|b| b.desc.clone()).unwrap_or_default(),
                    ledger.map(|l| l.desc.clone()).unwrap_or_default()
                );
                let l3 = format!(
                    "{} ریال · اطمینان {}٪",
                    w::fmt_num(m.amount_bank),
                    to_persian_digits(&m.confidence.to_string())
                );
                if res_card(
                    ui,
                    t,
                    &l1,
                    &l2,
                    &l3,
                    t.tone(tone),
                    t.text1,
                    t.text1,
                    tone,
                    92.0,
                )
                .clicked()
                {
                    detail = Some(format!(
                        "{} — اطمینان {}٪\n{}",
                        m.kind.label_fa(),
                        to_persian_digits(&m.confidence.to_string()),
                        m.evidence.join("\n")
                    ));
                }
            });
        }
        1 => {
            let n = res.unmatched_bank.len();
            card_list(ui, "ph-ub", n, 88.0, |ui, r, _| {
                let b = &res.unmatched_bank[r];
                let l1 = format!(
                    "{} · {}",
                    b.date.to_persian_string(),
                    b.reference.clone().unwrap_or_default()
                );
                let l3 = if b.deposit != 0 {
                    format!("+{} ریال", w::fmt_num(b.deposit))
                } else {
                    format!("−{} ریال", w::fmt_num(b.withdrawal))
                };
                if res_card(
                    ui,
                    t,
                    &l1,
                    &b.desc,
                    &l3,
                    t.text2,
                    t.text1,
                    if b.deposit != 0 { t.ok } else { t.bad },
                    Tone::Info,
                    88.0,
                )
                .clicked()
                {
                    detail = Some(format!(
                        "{} — واریز {} / برداشت {} ریال",
                        b.desc,
                        w::fmt_num(b.deposit),
                        w::fmt_num(b.withdrawal)
                    ));
                }
            });
        }
        2 => {
            let n = res.unmatched_ledger.len();
            card_list(ui, "ph-ul", n, 88.0, |ui, r, _| {
                let l = &res.unmatched_ledger[r];
                let l1 = format!(
                    "{} · سند {}",
                    l.date.to_persian_string(),
                    to_persian_digits(&l.doc_no.clone().unwrap_or_default())
                );
                let l3 = format!(
                    "{} ریال · {}",
                    w::fmt_num(l.amount()),
                    l.account.clone().unwrap_or_default()
                );
                if res_card(
                    ui,
                    t,
                    &l1,
                    &l.desc,
                    &l3,
                    t.text2,
                    t.text1,
                    t.fix,
                    Tone::Fix,
                    88.0,
                )
                .clicked()
                {
                    detail = Some(format!(
                        "{} — {} ریال (نیازمند بررسی)",
                        l.desc,
                        w::fmt_num(l.amount())
                    ));
                }
            });
        }
        _ => {
            let mism: Vec<&mghb_core::models::Match> = res
                .matches
                .iter()
                .filter(|m| m.kind == MatchKind::AmountMismatch)
                .collect();
            let n = mism.len();
            card_list(ui, "ph-mm", n, 88.0, |ui, r, _| {
                let m = mism[r];
                let bank = m
                    .bank_ids
                    .first()
                    .and_then(|i| app.project.bank_txns.get(*i));
                let ledger = m
                    .ledger_ids
                    .first()
                    .and_then(|i| app.project.ledger_entries.get(*i));
                let l2 = format!(
                    "{} ↔ {}",
                    bank.map(|b| b.desc.clone()).unwrap_or_default(),
                    ledger.map(|l| l.desc.clone()).unwrap_or_default()
                );
                let l3 = format!(
                    "بانک {} · دفتر {} · اختلاف {}",
                    w::fmt_num(m.amount_bank),
                    w::fmt_num(m.amount_ledger),
                    w::fmt_num(m.amount_diff.abs())
                );
                if res_card(
                    ui,
                    t,
                    "مغایرت مبلغ",
                    &l2,
                    &l3,
                    t.bad,
                    t.text1,
                    t.bad,
                    Tone::Bad,
                    88.0,
                )
                .clicked()
                {
                    detail = Some(m.evidence.join("\n"));
                }
            });
        }
    }
    // شواهد
    if let Some(d) = detail {
        let lines: Vec<String> = d.lines().map(|l| l.to_string()).collect();
        w::card(
            ui,
            ui.available_width(),
            0.0,
            Some("شواهد"),
            None,
            |ui| {
                egui::ScrollArea::vertical()
                    .id_salt(egui::Id::unique("ph-evidence"))
                    .max_height(160.0)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        for line in &lines {
                            let sub = crate::pages::truncate_to(
                                ui.ctx(),
                                line,
                                crate::app::font(t.type_.small),
                                ui.available_width().max(80.0),
                            );
                            w::label_s(ui, &sub, t.type_.small, t.text2);
                        }
                    });
            },
        );
    }
    // سندهای پیشنهادی
    ui.add_space(8.0);
    w::section_title(ui, "سندهای پیشنهادی");
    let sug = app.project.suggestions.clone();
    if sug.is_empty() {
        w::label_weak(ui, "سند پیشنهادی‌ای نیست.");
        return;
    }
    let n = sug.len();
    card_list(ui, "ph-sug", n, 84.0, |ui, r, _| {
        let g = &sug[r];
        let l1 = format!(
            "{} · سند {} · اطمینان {}٪",
            g.date.to_persian_string(),
            to_persian_digits(&g.doc_no),
            to_persian_digits(&g.confidence.to_string())
        );
        let l3 = format!(
            "بدهکار {} · بستانکار {} · {} ریال",
            g.debit_account,
            g.credit_account,
            w::fmt_num(g.amount)
        );
        let _ = res_card(
            ui,
            t,
            &l1,
            &g.desc,
            &l3,
            t.text2,
            t.text1,
            t.text1,
            Tone::Neutral,
            84.0,
        );
    });
}
