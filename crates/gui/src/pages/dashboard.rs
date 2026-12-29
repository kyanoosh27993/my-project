//! صفحهٔ «خانه»: KPIهای حسابدار (درصد تطبیق، آیتم‌های باز، مبالغ بی‌مبنا، مغایرت مبلغ، سلول‌های نیازمند اصلاح)،
//! فایل‌های پروژه و «اقدام بعدی» — با شمارش بالارونده و مینی‌نمودار.

use eframe::egui;

use crate::app::{App, Page, ToastKind};
use crate::icons::Icon;
use crate::rtl;
use crate::shell::Breakpoint;
use crate::theme::{self, Tone};
use crate::widgets as w;

pub fn show(app: &mut App, ui: &mut egui::Ui, bp: Breakpoint, t: crate::theme::Tokens) {
    let ctx = ui.ctx().clone();
    crate::pages::page_header(
        app,
        ui,
        "خانه",
        "نمای کلی پروژه: چند درصد تطبیق شد، چه چیزی باز ماند، چقدر پول بی‌مبناست",
        |app, ui| {
            // گوشیِ خالی: CTA فقط در کارت شروع (تکرار نمی‌شود)
            if app.project.scanned.is_empty() && bp == Breakpoint::Phone {
                return;
            }
            if w::button(ui, "افزودن فایل بانک", Some(Icon::Plus), w::Btn::Primary).clicked()
            {
                crate::pages::review::pick_and_scan(app, mghb_core::scan::SourceKind::Bank, &ctx);
            }
            if bp != Breakpoint::Phone
                && w::button(ui, "افزودن فایل دفتر", Some(Icon::Book), w::Btn::Secondary).clicked()
            {
                crate::pages::review::pick_and_scan(app, mghb_core::scan::SourceKind::Ledger, &ctx);
            }
        },
    );
    let empty = app.project.scanned.is_empty();
    if empty {
        flow_card(app, ui, bp, t);
        return;
    }
    // --- KPIها
    let res = app.project.result.as_ref();
    let s = res.map(|r| &r.stats);
    let (nb, nl) = (
        app.project.bank_txns.len(),
        app.project.ledger_entries.len(),
    );
    let matched = s
        .map(|x| x.ref_exact + x.exact + x.fuzzy + x.aggregate_b2l + x.aggregate_l2b)
        .unwrap_or(0);
    let coverage = s.map(|x| x.bank_coverage_pct).unwrap_or(0.0);
    let unmatched_bank = s.map(|x| x.unmatched_bank).unwrap_or(nb);
    let unmatched_ledger = s.map(|x| x.unmatched_ledger).unwrap_or(nl);
    let sum_bank = s
        .map(|x| x.sum_unmatched_bank_deposit + x.sum_unmatched_bank_withdrawal)
        .unwrap_or(0);
    let sum_ledger = s
        .map(|x| x.sum_unmatched_ledger_debit + x.sum_unmatched_ledger_credit)
        .unwrap_or(0);
    let mism = s.map(|x| x.amount_mismatch).unwrap_or(0);
    let mism_sum: i64 = res
        .map(|r| {
            r.matches
                .iter()
                .filter(|m| m.kind == mghb_core::models::MatchKind::AmountMismatch)
                .map(|m| m.amount_diff.abs())
                .sum()
        })
        .unwrap_or(0);
    let (red, amber): (usize, usize) = app
        .project
        .scanned
        .iter()
        .map(|f| (f.totals.red_rows, f.totals.amber_rows))
        .fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
    let mut go: Option<Page> = None;
    let phone = bp == Breakpoint::Phone;
    let cards_w = ui.available_width();
    let card_w = if phone {
        cards_w
    } else {
        (cards_w - 3.0 * 12.0) / 4.0
    };
    let card_h = if phone { 164.0 } else { 150.0 };
    let open_total = unmatched_bank + unmatched_ledger;
    let kpis = [
        Kpi {
            title: "درصد تطبیق",
            value: Value::Pct(coverage),
            sub: format!(
                "تعداد: {} از {}",
                w::fmt_num(matched as i64),
                w::fmt_num(nb as i64)
            ),
            tone: Tone::Ok,
            page: Page::Results,
        },
        Kpi {
            title: "آیتم‌های باز",
            value: Value::Num(open_total as i64, ""),
            sub: format!(
                "بانک {} · دفتر {}",
                w::fmt_num(unmatched_bank as i64),
                w::fmt_num(unmatched_ledger as i64)
            ),
            tone: Tone::Info,
            page: Page::Results,
        },
        Kpi {
            title: "مبالغ بی‌مبنا",
            value: Value::Num(sum_bank + sum_ledger, "ریال"),
            sub: format!(
                "بانک {} · دفتر {} ریال",
                w::fmt_num(sum_bank),
                w::fmt_num(sum_ledger)
            ),
            tone: Tone::Bad,
            page: Page::Results,
        },
        Kpi {
            title: "نیازمند اصلاح",
            value: Value::Num(red as i64, "سلول"),
            sub: format!(
                "کهربا {} · ویرایش‌شده {}",
                w::fmt_num(amber as i64),
                w::fmt_num(
                    app.project
                        .scanned
                        .iter()
                        .map(|f| f.totals.edited_rows)
                        .sum::<usize>() as i64
                )
            ),
            tone: if red > 0 {
                Tone::Bad
            } else if amber > 0 {
                Tone::Fix
            } else {
                Tone::Ok
            },
            page: Page::Review,
        },
    ];
    let mut card_clicks: Vec<Page> = Vec::new();
    if phone {
        for pair in kpis.chunks(2) {
            w::row(ui, card_h, |ui| {
                for k in pair {
                    kpi_card(ui, t, (cards_w - 12.0) / 2.0, card_h, k, &mut card_clicks);
                    ui.add_space(12.0);
                }
            });
        }
    } else {
        w::row(ui, card_h, |ui| {
            for k in &kpis {
                kpi_card(ui, t, card_w, card_h, k, &mut card_clicks);
                ui.add_space(4.0);
            }
        });
    }
    if let Some(p) = card_clicks.last().copied() {
        go = Some(p);
    }
    // --- مغایرت مبلغ (اگر هست)
    if mism > 0 {
        if phone {
            w::row(ui, 40.0, |ui| {
                Icon::Warn.show(ui, 18.0, t.fix);
                w::label_s(
                    ui,
                    &format!(
                        "{} مغایرت مبلغ · {}",
                        w::fmt_num(mism as i64),
                        w::fmt_num(mism_sum)
                    ),
                    t.type_.small,
                    t.text1,
                );
                if w::button(ui, "دیدن", Some(Icon::ChevronLeft), w::Btn::Secondary).clicked() {
                    app.results_tab = 3;
                    go = Some(Page::Results);
                }
            });
        } else {
            w::row(ui, 44.0, |ui| {
                Icon::Warn.show(ui, 20.0, t.fix);
                w::label_s(
                    ui,
                    &format!(
                        "{} تطبیق با اختلاف مبلغ — جمع اختلاف {} ریال",
                        w::fmt_num(mism as i64),
                        w::fmt_num(mism_sum)
                    ),
                    t.type_.body,
                    t.text1,
                );
                if w::button(ui, "دیدن", Some(Icon::ChevronLeft), w::Btn::Secondary).clicked() {
                    app.results_tab = 3;
                    go = Some(Page::Results);
                }
            });
        }
    }
    // --- فایل‌ها + اقدام بعدی
    let files: Vec<(
        String,
        usize,
        usize,
        usize,
        usize,
        mghb_core::scan::SourceKind,
    )> = app
        .project
        .scanned
        .iter()
        .map(|f| {
            (
                f.file_name.clone(),
                f.rows.len(),
                f.totals.red_rows,
                f.totals.amber_rows,
                f.totals.edited_rows,
                f.kind,
            )
        })
        .collect();
    let col_w = if phone {
        cards_w
    } else {
        (cards_w - 12.0) * 0.58
    };
    let side_w = if phone {
        cards_w
    } else {
        cards_w - 12.0 - col_w
    };
    let mut file_go: Option<usize> = None;
    let list_h = (files.len().min(5) as f32 * 48.0 + 72.0).max(120.0);
    w::row(ui, list_h, |ui| {
        w::card(
            ui,
            col_w,
            list_h,
            Some("فایل‌های اسکن‌شده"),
            Some("برای بازبینی کلیک کنید"),
            |ui| {
                for (name, rows, red, amber, edited, kind) in &files {
                    let tone = if *red > 0 {
                        Tone::Bad
                    } else if *amber > 0 {
                        Tone::Fix
                    } else {
                        Tone::Ok
                    };
                    let meta = format!(
                        "{} ردیف · قرمز {} · کهربا {}{}",
                        w::fmt_num(*rows as i64),
                        w::fmt_num(*red as i64),
                        w::fmt_num(*amber as i64),
                        if *edited > 0 {
                            format!(" · ویرایش {}", w::fmt_num(*edited as i64))
                        } else {
                            String::new()
                        }
                    );
                    let resp = w::file_row(
                        ui,
                        46.0,
                        &w::FileRow {
                            name,
                            meta: Some(&meta),
                            kind_icon: if *kind == mghb_core::scan::SourceKind::Bank {
                                Icon::Bank
                            } else {
                                Icon::Book
                            },
                            tone,
                            selected: false,
                        },
                    );
                    if resp.clicked() {
                        file_go = Some(files.iter().position(|(n, ..)| n == name).unwrap_or(0));
                    }
                }
            },
        );
        ui.add_space(12.0);
        next_step_card(app, ui, side_w, list_h, matched, red, amber, t, &mut go);
    });
    if let Some(i) = file_go {
        app.review.selected = Some(i);
        app.review.table.selected = None;
        app.page = Page::Review;
    }
    if let Some(p) = go {
        app.page = p;
    }
}

struct Kpi {
    title: &'static str,
    value: Value,
    sub: String,
    tone: Tone,
    page: Page,
}

enum Value {
    Pct(f32),
    Num(i64, &'static str),
}

/// کارت KPI با شمارش بالارونده (۷۰۰ms) — کلیک = رفتن به صفحهٔ مربوط
fn kpi_card(
    ui: &mut egui::Ui,
    t: crate::theme::Tokens,
    width: f32,
    height: f32,
    k: &Kpi,
    clicks: &mut Vec<Page>,
) {
    let ctx = ui.ctx().clone();
    let mut clicked = false;
    let id = egui::Id::unique("kpi").with(k.title);
    w::card(ui, width, height, Some(k.title), None, |ui| {
        let (rect, resp) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 64.0), egui::Sense::click());
        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        let (num, suffix) = match k.value {
            Value::Pct(p) => {
                let shown = ctx.animate_value_with_time(id, p, 0.7);
                // حلقهٔ پوشش
                let c = egui::pos2(rect.right() - 32.0, rect.center().y);
                ui.painter().circle_stroke(
                    c,
                    26.0,
                    egui::Stroke::new(5.0, theme::with_alpha(t.tone(k.tone), 0.18)),
                );
                let n = 48;
                let mut pts = Vec::with_capacity(n + 1);
                for i in 0..=n {
                    let a = -std::f32::consts::FRAC_PI_2
                        + std::f32::consts::TAU
                            * (shown / 100.0).clamp(0.0, 1.0)
                            * (i as f32 / n as f32);
                    pts.push(egui::pos2(c.x + 26.0 * a.cos(), c.y + 26.0 * a.sin()));
                }
                if shown > 0.0 {
                    ui.painter().add(egui::Shape::line(
                        pts,
                        egui::Stroke::new(5.0, t.tone(k.tone)),
                    ));
                }
                (w::fmt_num(shown.round() as i64), "٪")
            }
            Value::Num(v, s) => {
                let shown = ctx.animate_value_with_time(id, v as f32, 0.7) as i64;
                (w::fmt_num(shown), s)
            }
        };
        let big = w::num_font(t.type_.kpi, true);
        let line = rtl::layout_line(&ctx, &format!("{num} {suffix}"), big, t.text1);
        // عدد در لبهٔ راست؛ برای کارت درصد، جای حلقه (۷۲) رزرو می‌شود
        let reserve = if matches!(k.value, Value::Pct(_)) {
            72.0
        } else {
            0.0
        };
        rtl::paint_line(
            ui,
            egui::pos2(
                rect.right() - reserve - line.size.x,
                rect.center().y - line.size.y / 2.0,
            ),
            &line,
        );
        if resp.clicked() {
            clicked = true;
        }
        let sub_r = egui::Rect::from_min_max(
            egui::pos2(rect.left(), rect.bottom() + 2.0),
            egui::pos2(rect.right(), rect.bottom() + 2.0 + t.type_.small * 1.6),
        );
        w::paint_text_right(ui, sub_r, &k.sub, crate::app::font(t.type_.small), t.text2);
        let _ = ui.allocate_rect(sub_r, egui::Sense::hover());
        if matches!(k.value, Value::Pct(p) if p > 0.0) {
            if let Value::Pct(p) = k.value {
                w::bar(ui, p / 100.0, t.tone(k.tone));
            }
        }
    });
    if clicked {
        clicks.push(k.page);
    }
}

/// کارت «اقدام بعدی»: پیشنهاد یک کار مشخص بر اساس وضعیت
fn next_step_card(
    app: &mut App,
    ui: &mut egui::Ui,
    width: f32,
    height: f32,
    matched: usize,
    red: usize,
    amber: usize,
    t: crate::theme::Tokens,
    go: &mut Option<Page>,
) {
    w::card(ui, width, height, Some("اقدام بعدی"), None, |ui| {
        let steps: Vec<(&'static str, bool, String)> = vec![
            (
                "۱. ورود فایل‌ها",
                !app.project.scanned.is_empty(),
                "فایل‌ها اضافه شد".into(),
            ),
            (
                "۲. بازبینی",
                red == 0,
                if red > 0 {
                    format!("{} سلول قرمز باید اصلاح شود", w::fmt_num(red as i64))
                } else {
                    "همهٔ موارد بحرانی اصلاح شد".into()
                },
            ),
            (
                "۳. مغایرت‌گیری",
                app.project.result.is_some(),
                if app.project.result.is_some() {
                    "اجرا شد".into()
                } else {
                    "هنوز اجرا نشده".into()
                },
            ),
            (
                "۴. خروجی",
                app.project.result.is_some(),
                if app.project.result.is_some() {
                    "آماده".into()
                } else {
                    "پس از مغایرت‌گیری".into()
                },
            ),
        ];
        for (i, (title, done, note)) in steps.iter().enumerate() {
            let tone = if *done {
                Tone::Ok
            } else if i == 1 && red > 0 {
                Tone::Bad
            } else {
                Tone::Neutral
            };
            w::row(ui, 36.0, |ui| {
                Icon::paint(
                    if *done { Icon::Ok } else { Icon::More },
                    ui.painter(),
                    egui::Rect::from_center_size(
                        egui::pos2(ui.cursor().max.x - 10.0, ui.cursor().center().y),
                        egui::vec2(16.0, 16.0),
                    ),
                    t.tone(tone),
                    1.75,
                );
                ui.add_space(8.0);
                w::label_s(
                    ui,
                    title,
                    t.type_.body,
                    if *done { t.text2 } else { t.text1 },
                );
                w::label_weak(ui, &note.to_string());
            });
        }
        w::divider(ui);
        let mut run = false;
        let mut review = false;
        w::row(ui, t.touch, |ui| {
            if red > 0 {
                if w::button(ui, "رفتن به بازبینی", Some(Icon::Review), w::Btn::Primary).clicked()
                {
                    review = true;
                }
                w::label_weak(
                    ui,
                    &format!(
                        "{} قرمز · {} کهربا",
                        w::fmt_num(red as i64),
                        w::fmt_num(amber as i64)
                    ),
                );
            } else if app.project.result.is_none() {
                if w::button(ui, "اجرای مغایرت‌گیری", Some(Icon::Play), w::Btn::Primary).clicked()
                {
                    run = true;
                }
            } else {
                w::num_b(ui, matched as i64, t.type_.heading, t.ok);
                w::label(ui, "تطبیق");
                if w::button(ui, "دیدن نتایج", Some(Icon::Results), w::Btn::Primary).clicked()
                {
                    *go = Some(Page::Results);
                }
            }
        });
        if run {
            app.run_reconciliation();
            app.push_toast("مغایرت‌گیری اجرا شد.", ToastKind::Success);
            *go = Some(Page::Results);
        }
        if review {
            *go = Some(Page::Review);
        }
    });
}

/// حالت خالی: جریان ۴ مرحله‌ای + دکمه‌های شروع
fn flow_card(app: &mut App, ui: &mut egui::Ui, bp: Breakpoint, t: crate::theme::Tokens) {
    let ctx = ui.ctx().clone();
    let width = ui.available_width().min(760.0);
    // گوشی/باریک: فهرست عمودی مراحل (۴ ستونِ ۹۰pt زیر هم می‌رفت — اسکرین‌شات امولاتور)
    let vertical = bp == Breakpoint::Phone || width < 560.0;
    let mut bank = false;
    let mut ledger = false;
    let mut demo = false;
    let steps = [
        (
            "ورود",
            Icon::Import,
            "گردش حساب بانک (CSV/Excel/PDF) و دفتر روزنامه",
        ),
        (
            "بازبینی",
            Icon::Review,
            "موارد ناشناخته رنگی؛ اصلاح درجا با جمع زنده",
        ),
        ("مغایرت‌گیری", Icon::Results, "تطبیق هوشمند با شواهد"),
        ("خروجی", Icon::Export, "Excel، PDF، HTML، CSV"),
    ];
    w::card(
        ui,
        width,
        if vertical { 0.0 } else { 300.0 },
        Some("شروع: چهار قدم تا گزارش مغایرت‌گیری"),
        Some(if vertical {
            ""
        } else {
            "همه‌چیز آفلاین و روی دستگاه شما"
        }),
        |ui| {
            if vertical {
                // هر مرحله یک ردیف: کاشی آیکن ۴۴ در راست، عنوان + توضیح در چپ آن
                let inner = ui.available_width();
                let text_w = (inner - 44.0 - 10.0).max(80.0);
                let fid_desc = crate::app::font(t.type_.caption);
                let fid_title = crate::app::font_bold(t.type_.body);
                for (i, (title, icon, desc)) in steps.iter().enumerate() {
                    let n = crate::rtl::wrap(ui.ctx(), desc, fid_desc.clone(), t.text3, text_w)
                        .len()
                        .max(1);
                    let row_h = crate::rtl::ctx_row_height(ui.ctx(), &fid_desc) * n as f32
                        + crate::rtl::ctx_row_height(ui.ctx(), &fid_title)
                        + 14.0;
                    w::row(ui, row_h, |ui| {
                        let (rect, _) =
                            ui.allocate_exact_size(egui::vec2(44.0, 44.0), egui::Sense::hover());
                        ui.painter().rect_filled(
                            rect,
                            t.r_card(),
                            theme::with_alpha(t.accent, 0.08),
                        );
                        Icon::paint(
                            *icon,
                            ui.painter(),
                            egui::Rect::from_center_size(rect.center(), egui::vec2(24.0, 24.0)),
                            t.accent,
                            1.75,
                        );
                        ui.add_space(10.0);
                        w::block(ui, egui::vec2(text_w, row_h), |ui| {
                            w::label_b(ui, title, t.type_.body, t.text1);
                            w::label_wrap(ui, desc, t.type_.caption, t.text3);
                        });
                    });
                    if i + 1 < steps.len() {
                        ui.add_space(6.0);
                    }
                }
                ui.add_space(10.0);
            } else {
                let n = steps.len() as f32;
                let cw = (ui.available_width() - (n - 1.0) * 8.0) / n;
                w::row(ui, 96.0, |ui| {
                    for (title, icon, desc) in steps {
                        let r = w::block(ui, egui::vec2(cw, 96.0), |ui| {
                            let (rect, _) =
                                ui.allocate_exact_size(egui::vec2(cw, 60.0), egui::Sense::hover());
                            ui.painter().rect_filled(
                                rect,
                                t.r_card(),
                                theme::with_alpha(t.accent, 0.08),
                            );
                            Icon::paint(
                                icon,
                                ui.painter(),
                                egui::Rect::from_center_size(rect.center(), egui::vec2(28.0, 28.0)),
                                t.accent,
                                1.75,
                            );
                            w::label_b(ui, title, t.type_.body, t.text1);
                            w::label_wrap(ui, desc, t.type_.caption, t.text3);
                        });
                        let _ = r;
                        ui.add_space(8.0);
                    }
                });
                ui.add_space(8.0);
            }
            w::row(ui, t.touch, |ui| {
                if w::button(ui, "افزودن فایل بانک", Some(Icon::Plus), w::Btn::Primary).clicked()
                {
                    bank = true;
                }
                if bp != Breakpoint::Phone
                    && w::button(ui, "افزودن فایل دفتر", Some(Icon::Book), w::Btn::Secondary)
                        .clicked()
                {
                    ledger = true;
                }
                if w::button(ui, "دادهٔ نمونه", Some(Icon::Spark), w::Btn::Ghost).clicked()
                {
                    demo = true;
                }
            });
        },
    );
    if bank {
        crate::pages::review::pick_and_scan(app, mghb_core::scan::SourceKind::Bank, &ctx);
    }
    if ledger {
        crate::pages::review::pick_and_scan(app, mghb_core::scan::SourceKind::Ledger, &ctx);
    }
    if demo {
        app.load_sample();
        app.review.filter = crate::pages::review::Filter::All;
        app.page = Page::Review;
        app.push_toast(
            "دادهٔ نمونه به‌صورت دو فایل اسکن‌شده بارگذاری شد.",
            ToastKind::Success,
        );
    }
}
