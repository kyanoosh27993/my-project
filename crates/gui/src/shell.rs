//! پوستهٔ شیشه‌ای (سبک Rustyfiles): پنجرهٔ شیشه روی آورورا، نوار تب بالا، سایدبار راست (دسکتاپ پهن)،
//! داک شناور پایین (دسکتاپ) / نوار پایین (تبلت و گوشی)، نوار وضعیت.
//!
//! نقطهٔ شکست: دسکتاپ ≥ 960pt، تبلت ≥ 600pt، گوشی < 600pt. همهٔ چیدمان با مستطیل‌های صریح.

use eframe::egui::{self, Rect, Ui};
use mghb_core::persian::to_persian_digits;

use crate::app::{App, Page};
use crate::icons::Icon;
use crate::rtl;
use crate::theme::{self, Tokens};
use crate::widgets as w;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Breakpoint {
    Desktop,
    Tablet,
    Phone,
}

impl Breakpoint {
    pub fn of_width(width: f32) -> Breakpoint {
        if width >= 960.0 {
            Breakpoint::Desktop
        } else if width >= 600.0 {
            Breakpoint::Tablet
        } else {
            Breakpoint::Phone
        }
    }
}

/// ارتفاع نوار تب
pub fn chrome_height(bp: Breakpoint) -> f32 {
    match bp {
        Breakpoint::Desktop => 52.0,
        Breakpoint::Tablet => 56.0,
        Breakpoint::Phone => 56.0,
    }
}

/// ارتفاع نوار پایین
pub fn bottom_height(bp: Breakpoint) -> f32 {
    match bp {
        Breakpoint::Desktop => 30.0,
        _ => 64.0,
    }
}

/// عرض سایدبار (فقط دسکتاپ پهن)
pub fn sidebar_width(width: f32, bp: Breakpoint) -> f32 {
    if bp == Breakpoint::Desktop && width >= 1180.0 {
        268.0
    } else {
        0.0
    }
}

/// نمایش کل پوسته و صفحهٔ جاری
pub fn show(app: &mut App, root: &mut Ui) {
    let ctx = root.ctx().clone();
    let screen = ctx.content_rect();
    let bp = Breakpoint::of_width(screen.width());
    let t = w::tokens(&ctx);
    let inset = match bp {
        Breakpoint::Desktop => 10.0,
        Breakpoint::Tablet => 6.0,
        Breakpoint::Phone => 0.0,
    };
    let pane = screen.shrink(inset);
    egui::CentralPanel::default()
        .frame(egui::Frame::NONE)
        .show(root, |ui| {
            let p = ui.painter().clone();
            // پنجرهٔ شیشه
            if inset > 0.0 {
                p.rect_filled(pane, t.r_panel(), t.panel_fill);
                p.rect_stroke(
                    pane,
                    t.r_panel(),
                    egui::Stroke::new(1.0, t.card_border),
                    egui::StrokeKind::Middle,
                );
                p.rect_stroke(
                    pane.shrink(1.0),
                    t.r_panel(),
                    egui::Stroke::new(1.0, t.shine),
                    egui::StrokeKind::Inside,
                );
            } else {
                p.rect_filled(screen, 0.0, t.panel_fill);
            }
            let pad = if bp == Breakpoint::Desktop { 6.0 } else { 0.0 };
            let inner = if bp == Breakpoint::Desktop {
                pane.shrink(pad)
            } else {
                pane
            };
            let side_w = sidebar_width(screen.width(), bp);
            // داک شناور (۶۶pt) روی ناحیهٔ محتوا می‌نشیند؛ برایش جا رزرو می‌شود
            let dock_space = if bp == Breakpoint::Desktop { 66.0 } else { 0.0 };
            let content = Rect::from_min_max(
                egui::pos2(inner.left(), inner.top() + chrome_height(bp)),
                egui::pos2(
                    inner.right() - side_w,
                    inner.bottom() - bottom_height(bp) - dock_space,
                ),
            );
            // نوار تب / نوار برنامه
            let mut chrome_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(Rect::from_min_size(
                        inner.min,
                        egui::vec2(inner.width(), chrome_height(bp)),
                    ))
                    .layout(egui::Layout::top_down(egui::Align::Min)),
            );
            chrome(app, &mut chrome_ui, bp, t);
            // صفحه
            let mut content_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(content)
                    .layout(egui::Layout::top_down(egui::Align::Min)),
            );
            if app.prev_crash.is_some() && !app.crash_banner_hidden {
                app.crash_banner(&mut content_ui);
            }
            crate::pages::show(app, &mut content_ui, bp);
            // سایدبار
            if side_w > 0.0 {
                let side = Rect::from_min_max(
                    egui::pos2(inner.right() - side_w, inner.top() + chrome_height(bp)),
                    egui::pos2(inner.right(), inner.bottom() - bottom_height(bp)),
                );
                let mut sui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(side)
                        .layout(egui::Layout::top_down(egui::Align::Min)),
                );
                sidebar(app, &mut sui, t);
            }
            // نوار پایین
            let bottom = Rect::from_min_size(
                egui::pos2(inner.left(), inner.bottom() - bottom_height(bp)),
                egui::vec2(inner.width(), bottom_height(bp)),
            );
            let mut bui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(bottom)
                    .layout(egui::Layout::top_down(egui::Align::Min)),
            );
            bottom_bar(app, &mut bui, bp, t);
        });
    // داک شناور (دسکتاپ)
    if bp == Breakpoint::Desktop {
        dock(app, &ctx, t, pane, bottom_height(bp));
    }
}

/// نوار بالا: نشان برنامه + تب‌ها (راست)، تم/درباره (چپ)
fn chrome(app: &mut App, ui: &mut Ui, bp: Breakpoint, t: Tokens) {
    let ctx = ui.ctx().clone();
    let h = chrome_height(bp);
    w::row(ui, h, |ui| {
        // گوشی/تبلت (inset صفر): حاشیهٔ راست برای نشان برنامه (به لبهٔ صفحه نمی‌چسبد)
        if bp != Breakpoint::Desktop {
            ui.add_space(6.0);
        }
        // نشان برنامه
        let (mark, _) =
            ui.allocate_exact_size(egui::vec2(h - 16.0, h - 16.0), egui::Sense::hover());
        ui.painter()
            .rect_filled(mark, egui::CornerRadius::same(8), t.accent_fill);
        Icon::Spark.paint(ui.painter(), mark.shrink(3.0), t.on_accent, 1.75);
        if bp == Breakpoint::Phone {
            // گوشی: فقط عنوان صفحهٔ جاری (نام برنامه جا نمی‌شود)
            ui.add_space(8.0);
            let pl = app.page.label_fa();
            let fid = crate::app::font_bold(t.type_.body + 1.0);
            let line = rtl::layout_line(&ctx, pl, fid.clone(), t.text1);
            let avail = ui.available_width().max(0.0) - 2.0 * (t.touch + 4.0) - 8.0;
            if line.size.x <= avail {
                let (r, _) = ui.allocate_exact_size(line.size, egui::Sense::hover());
                rtl::paint_line_at(ui.painter(), r.min, &line);
            } else {
                let (r, _) =
                    ui.allocate_exact_size(egui::vec2(avail, line.size.y), egui::Sense::hover());
                w::paint_text_right(ui, r, pl, fid, t.text1);
            }
            return;
        }
        ui.add_space(10.0);
        let name = mghb_core::APP_NAME_FA;
        let title_w = rtl::measure(&ctx, name, crate::app::font_bold(t.type_.body)).x;
        let title_h = rtl::ctx_row_height(&ctx, &crate::app::font_bold(t.type_.body));
        let (tr, _) = ui.allocate_exact_size(egui::vec2(title_w, title_h), egui::Sense::hover());
        let line = rtl::layout_line(&ctx, name, crate::app::font_bold(t.type_.body), t.text1);
        rtl::paint_line_at(ui.painter(), tr.min, &line);
        ui.add_space(12.0);
        // تب‌ها
        if bp != Breakpoint::Phone {
            for page in Page::ALL {
                let sel = app.page == page;
                let label = page.label_fa();
                let size = t.type_.body;
                let tw = rtl::measure(&ctx, label, crate::app::font(size)).x;
                let (r, resp) =
                    ui.allocate_exact_size(egui::vec2(tw + 56.0, h - 12.0), egui::Sense::click());
                let hov = ctx.animate_bool_with_time(resp.id, resp.hovered() && !sel, 0.08);
                let fill = if sel {
                    theme::with_alpha(t.accent, 0.16)
                } else {
                    theme::mix(egui::Color32::TRANSPARENT, t.hover, hov)
                };
                ui.painter().rect_filled(r, t.r_button(), fill);
                if sel {
                    // نشانگر 2pt در پایین تب
                    let bar = Rect::from_min_max(
                        egui::pos2(r.left() + 12.0, r.bottom() - 1.0),
                        egui::pos2(r.right() - 12.0, r.bottom() + 1.0),
                    );
                    ui.painter()
                        .rect_filled(bar, egui::CornerRadius::same(1), t.accent);
                }
                Icon::paint(
                    page.icon(),
                    ui.painter(),
                    egui::Rect::from_center_size(
                        egui::pos2(r.right() - 18.0, r.center().y),
                        egui::vec2(18.0, 18.0),
                    ),
                    if sel { t.accent } else { t.text2 },
                    1.75,
                );
                let line = rtl::layout_line(
                    &ctx,
                    label,
                    if sel {
                        crate::app::font_bold(size)
                    } else {
                        crate::app::font(size)
                    },
                    if sel { t.text1 } else { t.text2 },
                );
                rtl::paint_line_at(
                    ui.painter(),
                    egui::pos2(
                        r.right() - 36.0 - line.size.x,
                        r.center().y - line.size.y / 2.0,
                    ),
                    &line,
                );
                if resp.clicked() {
                    app.page = page;
                }
                ui.add_space(2.0);
            }
        }
    });
    // دکمه‌های چپ (در مستطیل جدا تا در گوشه بمانند)
    let left_w = 2.0 * (t.touch + 4.0) + 16.0;
    let rect = Rect::from_min_max(
        egui::pos2(ui.max_rect().left() + 8.0, ui.max_rect().top()),
        egui::pos2(ui.max_rect().left() + 8.0 + left_w, ui.max_rect().bottom()),
    );
    let mut lui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    let dark = ctx.theme() == egui::Theme::Dark;
    let theme_icon = if dark { Icon::Sun } else { Icon::Moon };
    let theme_tip = if dark {
        "تم روشن"
    } else {
        "تم تیره"
    };
    if w::icon_button(&mut lui, theme_icon, theme_tip).clicked() {
        app.settings.theme = if dark {
            crate::app::ThemeMode::Light
        } else {
            crate::app::ThemeMode::Dark
        };
        crate::pages::settings::store_settings(&ctx, &app.settings);
    }
    if w::icon_button(&mut lui, Icon::About, "دربارهٔ برنامه").clicked() {
        app.show_about = true;
    }
}

/// سایدبار راست: پروژه، اقدام‌های سریع، فایل‌های اسکن‌شده، چیپ‌های وضعیت
fn sidebar(app: &mut App, ui: &mut Ui, t: Tokens) {
    let ctx = ui.ctx().clone();
    let width = ui.available_width();
    ui.set_clip_rect(ui.max_rect());
    // جداکنندهٔ عمودی در لبهٔ راست سایدبار
    let sep = Rect::from_min_max(
        egui::pos2(ui.max_rect().right(), ui.max_rect().top()),
        egui::pos2(ui.max_rect().right() + 1.0, ui.max_rect().bottom()),
    );
    ui.painter().rect_filled(sep, 0.0, t.card_border);
    let col = w::column(ui, egui::vec2(width - 8.0, ui.max_rect().height()), |ui| {
        ui.add_space(10.0);
        // پروژه
        let name = app.project.name.clone();
        let proj_label = if app
            .project_path
            .as_ref()
            .map(|p| p.display().to_string())
            .is_some()
        {
            name.clone()
        } else {
            format!("{name} (ذخیره‌نشده)")
        };
        w::label_b(ui, "پروژه", t.type_.small, t.text3);
        w::label_s(ui, &proj_label, t.type_.body, t.text1);
        let nb = app.project.bank_txns.len();
        let nl = app.project.ledger_entries.len();
        w::label_s(
            ui,
            &format!(
                "بانک {} ردیف · دفتر {} ردیف",
                to_persian_digits(&nb.to_string()),
                to_persian_digits(&nl.to_string())
            ),
            t.type_.small,
            t.text2,
        );
        ui.add_space(8.0);
        // اقدام‌های سریع
        w::row(ui, t.touch, |ui| {
            if w::button(ui, "اجرای مغایرت‌گیری", Some(Icon::Play), w::Btn::Primary).clicked()
            {
                app.run_reconciliation();
                app.page = Page::Results;
                app.push_toast("مغایرت‌گیری اجرا شد.", crate::app::ToastKind::Success);
            }
        });
        w::row(ui, t.touch, |ui| {
            if w::button(ui, "ذخیره پروژه", Some(Icon::Save), w::Btn::Secondary).clicked()
            {
                crate::pages::exports::save_project_dialog(app, &ctx);
            }
            if w::icon_button_kind(ui, Icon::Folder, w::Btn::Secondary, "بازکردن پروژه").clicked()
            {
                crate::pages::exports::open_project_dialog(app, &ctx);
            }
        });
        ui.add_space(6.0);
        w::divider(ui);
        ui.add_space(6.0);
        // فایل‌های اسکن‌شده
        w::row(ui, t.type_.body * 1.6, |ui| {
            w::h3(ui, "فایل‌های اسکن‌شده");
            ui.add_space(4.0);
            w::label_weak(
                ui,
                &to_persian_digits(&app.project.scanned.len().to_string()),
            );
            if w::icon_button_kind(
                ui,
                Icon::Plus,
                w::Btn::Secondary,
                "افزودن فایل بانک (CSV/Excel/PDF)",
            )
            .clicked()
            {
                crate::pages::review::pick_and_scan(app, mghb_core::scan::SourceKind::Bank, &ctx);
            }
            if w::icon_button_kind(
                ui,
                Icon::Book,
                w::Btn::Secondary,
                "افزودن فایل دفتر (CSV/Excel)",
            )
            .clicked()
            {
                crate::pages::review::pick_and_scan(app, mghb_core::scan::SourceKind::Ledger, &ctx);
            }
        });
        let files: Vec<(
            String,
            mghb_core::scan::SourceKind,
            usize,
            usize,
            usize,
            usize,
        )> = app
            .project
            .scanned
            .iter()
            .map(|f| {
                (
                    f.file_name.clone(),
                    f.kind,
                    f.totals.red_rows,
                    f.totals.amber_rows,
                    f.totals.ready,
                    f.rows.len(),
                )
            })
            .collect();
        let mut go: Option<usize> = None;
        egui::ScrollArea::vertical()
            .id_salt(egui::Id::unique("side-files"))
            .max_height(200.0)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                for (i, (name, kind, red, amber, ready, rows)) in files.iter().enumerate() {
                    let tone = if *red > 0 {
                        theme::Tone::Bad
                    } else if *amber > 0 {
                        theme::Tone::Fix
                    } else {
                        theme::Tone::Ok
                    };
                    let meta = format!(
                        "{} ردیف · آماده {}",
                        w::fmt_num(*rows as i64),
                        w::fmt_num(*ready as i64)
                    );
                    let resp = w::file_row(
                        ui,
                        44.0,
                        &w::FileRow {
                            name,
                            meta: Some(&meta),
                            kind_icon: if *kind == mghb_core::scan::SourceKind::Bank {
                                Icon::Bank
                            } else {
                                Icon::Book
                            },
                            tone,
                            selected: app.review.selected == Some(i),
                        },
                    );
                    if resp.clicked() {
                        go = Some(i);
                    }
                    w::tip(
                        &resp,
                        &format!(
                            "آماده {} · قرمز {} · کهربا {}",
                            to_persian_digits(&ready.to_string()),
                            to_persian_digits(&red.to_string()),
                            to_persian_digits(&amber.to_string())
                        ),
                    );
                }
            });
        if let Some(i) = go {
            app.review.selected = Some(i);
            app.review.table.selected = None;
            app.page = Page::Review;
        }
        ui.add_space(6.0);
        // چیپ‌های وضعیت → فیلتر بازبینی
        let (red, amber): (usize, usize) = app
            .project
            .scanned
            .iter()
            .map(|f| (f.totals.red_rows, f.totals.amber_rows))
            .fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
        let mut filter: Option<crate::pages::review::Filter> = None;
        w::row_w(ui, width - 8.0, 30.0, |ui| {
            if w::chip(
                ui,
                "همه",
                theme::Tone::Neutral,
                app.page == Page::Review && app.review.filter == crate::pages::review::Filter::All,
            )
            .clicked()
            {
                filter = Some(crate::pages::review::Filter::All);
            }
            if w::chip(
                ui,
                &format!("قرمز {}", w::fmt_num(red as i64)),
                theme::Tone::Bad,
                false,
            )
            .clicked()
            {
                filter = Some(crate::pages::review::Filter::Red);
            }
            if w::chip(
                ui,
                &format!("کهربا {}", w::fmt_num(amber as i64)),
                theme::Tone::Fix,
                false,
            )
            .clicked()
            {
                filter = Some(crate::pages::review::Filter::Amber);
            }
        });
        if let Some(f) = filter {
            app.review.filter = f;
            app.review.table.selected = None;
            app.page = Page::Review;
        }
    });
    let _ = col;
}

/// نوار پایین: دسکتاپ = وضعیت؛ تبلت/گوشی = ناوبری ۵ آیکن
fn bottom_bar(app: &mut App, ui: &mut Ui, bp: Breakpoint, t: Tokens) {
    let h = bottom_height(bp);
    if bp == Breakpoint::Desktop {
        let res = app.project.result.as_ref();
        let cov = res.map(|r| r.stats.bank_coverage_pct).unwrap_or(0.0);
        let nb = app.project.bank_txns.len();
        let nl = app.project.ledger_entries.len();
        let right = format!(
            "آفلاین · نسخه {} · بزرگ‌نمایی {}٪",
            to_persian_digits(mghb_core::VERSION),
            to_persian_digits(&format!("{}", (ZOOM_PCT[app.settings.zoom as usize])))
        );
        let left = if app.running {
            format!(
                "در حال کار… ({})",
                app.jobs
                    .pending
                    .iter()
                    .map(|(n, _)| n.as_str())
                    .collect::<Vec<_>>()
                    .join("، ")
            )
        } else if let Some((label, _)) = app.jobs.pending.last() {
            label.clone()
        } else {
            format!(
                "بانک {} · دفتر {} · پوشش {}٪",
                w::fmt_num(nb as i64),
                w::fmt_num(nl as i64),
                to_persian_digits(&format!("{cov:.0}"))
            )
        };
        w::row(ui, h, |ui| {
            w::label_s(ui, &right, t.type_.caption, t.text3);
            w::label_s(
                ui,
                &left,
                t.type_.caption,
                if app.running { t.accent } else { t.text2 },
            );
            if app.running {
                let (r, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
                let time = ui.ctx().input(|i| i.time) as f32;
                ui.painter().circle_filled(
                    r.center(),
                    4.0 + 2.0 * (time * 4.0).sin().abs(),
                    theme::with_alpha(t.accent, 0.8),
                );
            }
        });
    } else {
        // نوار ناوبری: ۵ آیکن با برچسب
        let n = Page::ALL.len() as f32;
        let item_w = ui.available_width() / n;
        w::row(ui, h, |ui| {
            for page in Page::ALL {
                let sel = app.page == page;
                let (r, resp) =
                    ui.allocate_exact_size(egui::vec2(item_w, h - 4.0), egui::Sense::click());
                // برچسب کامل اگر از ستون بلندتر است → برچسب کوتاه (روی هم نمی‌افت)
                let fid = crate::app::font(t.type_.caption);
                let full_w = rtl::measure(&ui.ctx().clone(), page.label_fa(), fid.clone()).x;
                let label = if full_w > item_w - 6.0 {
                    page.short_label_fa()
                } else {
                    page.label_fa()
                };
                let line = rtl::layout_line(
                    &ui.ctx().clone(),
                    label,
                    crate::app::font(t.type_.caption),
                    if sel { t.accent } else { t.text2 },
                );
                Icon::paint(
                    page.icon(),
                    ui.painter(),
                    egui::Rect::from_center_size(
                        egui::pos2(r.center().x, r.top() + 18.0),
                        egui::vec2(24.0, 24.0),
                    ),
                    if sel { t.accent } else { t.text2 },
                    1.75,
                );
                rtl::paint_line_at(
                    ui.painter(),
                    egui::pos2(
                        r.center().x - line.size.x / 2.0,
                        r.bottom() - line.size.y - 2.0,
                    ),
                    &line,
                );
                if resp.clicked() {
                    app.page = page;
                }
            }
        });
    }
}

/// درصد بزرگ‌نمایی برای نمایش
pub const ZOOM_PCT: [u32; 5] = [85, 100, 115, 130, 150];

/// داک شناور با بزرگ‌شدن گاوسی (σ=52pt، قطع در 3σ) — فقط دسکتاپ
pub fn dock(app: &mut App, ctx: &egui::Context, t: Tokens, pane: Rect, bottom_h: f32) {
    let items = Page::ALL;
    let slot = 48.0;
    let width = items.len() as f32 * slot + 16.0;
    let anchor = egui::pos2(
        pane.center().x - width / 2.0,
        pane.bottom() - bottom_h - 66.0,
    );
    egui::Area::new(egui::Id::unique("mghb-dock"))
        .order(egui::Order::Foreground)
        .fixed_pos(anchor)
        .show(ctx, |ui| {
            let frame = t.frame_float().inner_margin(egui::Margin::symmetric(8, 8));
            let resp = frame.show(ui, |ui| {
                w::row(ui, 50.0, |ui| {
                    let mouse = if app.settings.reduced_motion {
                        None
                    } else {
                        ui.input(|i| i.pointer.hover_pos())
                    };
                    let mut click: Option<Page> = None;
                    for (i, page) in items.iter().enumerate() {
                        let (r, resp) =
                            ui.allocate_exact_size(egui::vec2(slot, 48.0), egui::Sense::click());
                        let g = mouse
                            .map(|m| (-((m.x - r.center().x) / 52.0).powi(2)).exp())
                            .unwrap_or(0.0);
                        let g = ctx.animate_value_with_time(resp.id, g, 0.08);
                        let size = 24.0 + 6.0 * g;
                        let cy = r.center().y - 6.0 * g;
                        let sel = app.page == *page;
                        let hov = resp.hovered();
                        let fill = if sel {
                            theme::with_alpha(t.accent, 0.18)
                        } else if hov {
                            t.pressed
                        } else {
                            egui::Color32::TRANSPARENT
                        };
                        ui.painter().rect_filled(
                            egui::Rect::from_center_size(
                                egui::pos2(r.center().x, r.center().y),
                                egui::vec2(40.0, 40.0),
                            ),
                            t.r_button(),
                            fill,
                        );
                        Icon::paint(
                            page.icon(),
                            ui.painter(),
                            egui::Rect::from_center_size(
                                egui::pos2(r.center().x, cy),
                                egui::vec2(size, size),
                            ),
                            if sel || hov { t.accent } else { t.text1 },
                            1.75,
                        );
                        // نشانگر انتخاب: نقطهٔ 4pt زیر آیکن
                        if sel {
                            ui.painter().circle_filled(
                                egui::pos2(r.center().x, r.bottom() - 2.0),
                                2.5,
                                t.accent,
                            );
                        }
                        w::tip(&resp, page.label_fa());
                        if resp.clicked() {
                            click = Some(*page);
                        }
                        let _ = i;
                    }
                    click
                })
            });
            let rect = resp.response.rect;
            w::paint_shine(ui, rect, t.r_float(), t);
            if let Some(page) = resp.inner.inner {
                app.page = page;
            }
        });
}
