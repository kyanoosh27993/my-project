//! صفحهٔ «تنظیمات»: تم، بزرگ‌نمایی، کاهش حرکت، پارامترهای موتور تطبیق، دربارهٔ برنامه.
//! تنظیمات با persistence اِفرِیم (ron) ذخیره می‌شوند.

use eframe::egui;
use mghb_core::persian::to_persian_digits;

use crate::app::{App, Settings, ThemeMode, ToastKind, ZOOM_STEPS};
use crate::icons::Icon;
use crate::shell::Breakpoint;
use crate::theme::{self, Tone};
use crate::widgets as w;

/// کلید ذخیرهٔ تنظیمات
pub const SETTINGS_KEY: &str = "mghb-settings";

pub fn load_settings(cc: &eframe::CreationContext<'_>) -> Settings {
    cc.storage
        .and_then(|s| eframe::get_value(s, SETTINGS_KEY))
        .unwrap_or_default()
}

/// ذخیرهٔ فوری تنظیمات (اگر storage در دسترس باشد)
pub fn store_settings(_ctx: &egui::Context, _s: &Settings) {
    // eframe به‌صورت دوره‌ای save() را صدا می‌زند؛ ذخیرهٔ فوری در همین جا لازم نیست
}

/// ذخیرهٔ تنظیمات در storage (از App::save صدا زده می‌شود)
pub fn save_settings(storage: &mut dyn eframe::Storage, s: &Settings) {
    eframe::set_value(storage, SETTINGS_KEY, s);
}

pub fn show(app: &mut App, ui: &mut egui::Ui, _bp: Breakpoint, t: crate::theme::Tokens) {
    crate::pages::page_header(
        app,
        ui,
        "تنظیمات",
        "ظاهر، دسترسی‌پذیری و پارامترهای موتور تطبیق",
        |app, ui| {
            if w::button(ui, "دربارهٔ برنامه", Some(Icon::About), w::Btn::Secondary).clicked()
            {
                app.show_about = true;
            }
        },
    );
    // --- ظاهر
    w::section_title(ui, "ظاهر و دسترسی‌پذیری");
    ui.add_space(4.0);
    w::card(ui, ui.available_width(), 0.0, None, None, |ui| {
        w::row(ui, t.touch, |ui| {
            w::label_s(ui, "تم", t.type_.body, t.text1);
            let modes = [ThemeMode::System, ThemeMode::Light, ThemeMode::Dark];
            let items: Vec<(&str, Option<usize>)> =
                vec![("سیستم", None), ("روشن", None), ("تیره", None)];
            let mut sel = modes
                .iter()
                .position(|m| *m == app.settings.theme)
                .unwrap_or(0);
            w::segmented(ui, &items, &mut sel, "theme");
            if modes[sel] != app.settings.theme {
                app.settings.theme = modes[sel];
                app.bg.motion = if app.settings.reduced_motion {
                    crate::aurora::Motion::Reduced
                } else {
                    crate::aurora::Motion::Full
                };
            }
            let (ir, _) = ui.allocate_exact_size(egui::vec2(20.0, t.touch), egui::Sense::hover());
            Icon::paint(
                match app.settings.theme {
                    ThemeMode::Light => Icon::Sun,
                    ThemeMode::Dark => Icon::Moon,
                    ThemeMode::System => Icon::System,
                },
                ui.painter(),
                ir.shrink2(egui::vec2(0.0, (t.touch - 20.0) / 2.0)),
                t.text2,
                1.75,
            );
        });
        w::row(ui, t.touch, |ui| {
            w::label_s(ui, "بزرگ‌نمایی", t.type_.body, t.text1);
            let mut zi = app.settings.zoom as usize;
            let items: Vec<(&str, Option<usize>)> = crate::shell::ZOOM_PCT
                .iter()
                .map(|p| (pct_label(*p), None))
                .collect();
            w::segmented(ui, &items, &mut zi, "zoom");
            if zi != app.settings.zoom as usize {
                app.settings.zoom = zi as u8;
            }
        });
        let mut reduced = app.settings.reduced_motion;
        w::row(ui, t.touch, |ui| {
            w::label_s(ui, "کاهش حرکت", t.type_.body, t.text1);
            w::label_weak(ui, "آورورا ثابت، بدون بزرگ‌شدن داک");
            ui.add_space(8.0);
            w::switch(ui, &mut reduced);
            if reduced != app.settings.reduced_motion {
                app.settings.reduced_motion = reduced;
                app.bg.motion = if reduced {
                    crate::aurora::Motion::Reduced
                } else {
                    crate::aurora::Motion::Full
                };
            }
        });
    });
    // --- موتور تطبیق
    ui.add_space(12.0);
    w::section_title(ui, "موتور تطبیق");
    ui.add_space(4.0);
    let cfg = app.project.config.clone();
    let mut changed = false;
    w::card(
        ui,
        ui.available_width(),
        0.0,
        Some("پنجره‌های تاریخ و مبلغ"),
        Some("بعد از تغییر، مغایرت‌گیری را دوباره اجرا کنید"),
        |ui| {
            let rows: Vec<(&str, i64)> = vec![
                ("پنجرهٔ تاریخ تطبیق دقیق (روز)", cfg.date_window_exact as i64),
                (
                    "پنجرهٔ تاریخ تطبیق تقریبی (روز)",
                    cfg.date_window_fuzzy as i64,
                ),
                ("تلورانس مبلغ (ریال)", cfg.amount_tolerance),
                ("حداقل شباهت شرح (٪)", (cfg.desc_sim_min * 100.0) as i64),
                ("بازگشت تجمیعی (روز)", cfg.aggregate_back_days as i64),
                ("افق تجمیعی (روز)", cfg.aggregate_fwd_days as i64),
            ];
            for (label, v) in rows {
                let mut val = v;
                w::row(ui, t.touch, |ui| {
                    w::label_s(ui, label, t.type_.body, t.text1);
                    // DragValue در Ui راست‌به‌چپ جا نمی‌شود → بلوک LTR با عرض معلوم؛ در عرض کم کنار برچسب، در عرض زیاد چسبیده به لبهٔ چپ
                    let free = ui.available_width().max(0.0);
                    ui.add_space((free - 150.0 - 120.0).max(0.0));
                    let dw = if free < 320.0 { 110.0 } else { 140.0 };
                    let (mut dui, _) = w::sub_ui_ltr(ui, egui::vec2(dw, t.touch));
                    dui.add(
                        egui::DragValue::new(&mut val)
                            .speed(1)
                            .range(-100_000_000..=100_000_000)
                            .custom_formatter(|x, _| x.to_string())
                            .custom_parser(|s| s.parse::<f64>().ok())
                            .suffix(""),
                    );
                    if val != v {
                        changed = true;
                        match label {
                            "پنجرهٔ تاریخ تطبیق دقیق (روز)" => {
                                app.project.config.date_window_exact = val as i32
                            }
                            "پنجرهٔ تاریخ تطبیق تقریبی (روز)" => {
                                app.project.config.date_window_fuzzy = val as i32
                            }
                            "تلورانس مبلغ (ریال)" => {
                                app.project.config.amount_tolerance = val.max(0)
                            }
                            "حداقل شباهت شرح (٪)" => {
                                app.project.config.desc_sim_min =
                                    (val as f32 / 100.0).clamp(0.0, 1.0)
                            }
                            "بازگشت تجمیعی (روز)" => {
                                app.project.config.aggregate_back_days = val as i32
                            }
                            _ => app.project.config.aggregate_fwd_days = val as i32,
                        }
                    }
                });
            }
        },
    );
    if changed {
        app.run_reconciliation();
        app.push_toast(
            "پارامترها ذخیره و مغایرت‌گیری دوباره اجرا شد.",
            ToastKind::Success,
        );
    }
    // --- پروژه
    ui.add_space(12.0);
    w::section_title(ui, "پروژه");
    ui.add_space(4.0);
    w::card(ui, ui.available_width(), 0.0, None, None, |ui| {
        let mut name = app.project.name.clone();
        w::row(ui, t.touch, |ui| {
            w::label_s(ui, "نام پروژه", t.type_.body, t.text1);
            w::text_field(ui, &mut name, "نام…", 260.0);
            if name != app.project.name && !name.trim().is_empty() {
                app.project.name = name.trim().to_string();
            }
        });
        w::row(ui, t.touch, |ui| {
            w::label_s(ui, "نسخهٔ قالب پروژه", t.type_.body, t.text1);
            w::num_text(
                ui,
                &to_persian_digits(&app.project.format_version.to_string()),
                t.type_.body,
                t.text2,
            );
        });
    });
}

fn pct_label(p: u32) -> &'static str {
    match p {
        85 => "۸۵٪",
        100 => "۱۰۰٪",
        115 => "۱۱۵٪",
        130 => "۱۳۰٪",
        _ => "۱۵۰٪",
    }
}

/// مودال «دربارهٔ برنامه»
pub fn about_modal(app: &mut App, ctx: &egui::Context) {
    let t = w::tokens(ctx);
    let mut close = false;
    let mut copy = false;
    egui::Modal::new(egui::Id::unique("mghb-about"))
        .frame(t.frame_float().inner_margin(egui::Margin::symmetric(20, 18)))
        .backdrop_color(theme::with_alpha(t.canvas, 0.6))
        .show(ctx, |ui| {
            ui.set_max_width(480.0);
            w::row(ui, 48.0, |ui| {
                let (r, _) = ui.allocate_exact_size(egui::vec2(40.0, 40.0), egui::Sense::hover());
                ui.painter().rect_filled(r, egui::CornerRadius::same(10), t.accent_fill);
                Icon::Spark.paint(ui.painter(), r.shrink(6.0), t.on_accent, 1.75);
                ui.add_space(8.0);
                w::h1(ui, mghb_core::APP_NAME_FA);
            });
            w::label_s(ui, &format!("نسخه {} · {}", to_persian_digits(mghb_core::VERSION), mghb_core::APP_NAME_EN), t.type_.small, t.text2);
            ui.add_space(8.0);
            w::label_wrap(ui, "مغایرت‌گیری هوشمند گردش حساب بانکی با دفتر حسابداری — کاملاً آفلاین، بدون ارسال داده به هیچ سروری. هر تطبیق با شواهد مستند همراه است.", t.type_.body, t.text1);
            ui.add_space(8.0);
            w::label_s(ui, "اجزای بیرونی: egui/eframe، wgpu، rust_xlsxwriter، krilla/parley، فونت وزیرمتن (SIL OFL).", t.type_.small, t.text3);
            ui.add_space(12.0);
            w::row(ui, t.touch, |ui| {
                if w::button(ui, "کپی گزارش خطا", Some(Icon::Copy), w::Btn::Secondary).clicked() {
                    copy = true;
                }
                if w::button(ui, "بستن", Some(Icon::Check), w::Btn::Primary).clicked() {
                    close = true;
                }
            });
        });
    if close || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.show_about = false;
    }
    if copy {
        let report = crate::crash::load_previous().unwrap_or_else(|| "گزارش خطایی نیست.".into());
        ctx.copy_text(report);
        app.push_toast("گزارش خطا کپی شد.", ToastKind::Success);
    }
    let _ = Tone::Neutral;
    let _ = ZOOM_STEPS;
}
