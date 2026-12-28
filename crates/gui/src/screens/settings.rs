//! صفحه تنظیمات: ویرایش MatchConfig، ذخیره/بارگذاری پروژه JSON و ویرایش قواعد سند پیشنهادی.

use crate::app::{App, ToastKind};
use crate::ui_kit;
use eframe::egui;
use mghb_core::project::Project;
use mghb_core::suggest::SuggestRule;
use std::path::PathBuf;

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    ui.heading("تنظیمات");
    ui.add_space(6.0);

    // ----- پیکربندی موتور تطبیق -----
    ui_kit::section(
        ui,
        "پیکربندی موتور تطبیق (MatchConfig)",
        |ui| {
            config_editor(app, ui);
        },
    );
    ui.add_space(8.0);

    // ----- ذخیره/بارگذاری پروژه -----
    ui_kit::section(ui, "پروژه (JSON)", |ui| {
        project_io(app, ui);
    });
    ui.add_space(8.0);

    // ----- قواعد سند پیشنهادی -----
    ui_kit::section(ui, "قواعد سند پیشنهادی", |ui| {
        rules_editor(app, ui);
    });
}

// ---------------------------------------------------------------------------
// ویرایش کامل MatchConfig
// ---------------------------------------------------------------------------

fn config_editor(app: &mut App, ui: &mut egui::Ui) {
    egui::Grid::new("config_grid")
        .num_columns(2)
        .min_col_width(280.0)
        .striped(true)
        .show(ui, |ui| {
            let cfg = &mut app.project.config;

            drag_row(
                ui,
                "پنجره تاریخ تطبیق دقیق (روز)",
                &mut cfg.date_window_exact,
                0..=60,
                1.0,
            );
            drag_row(
                ui,
                "پنجره تاریخ تطبیق فازی (روز)",
                &mut cfg.date_window_fuzzy,
                0..=60,
                1.0,
            );
            drag_row(
                ui,
                "تلورانس مبلغ (ریال)",
                &mut cfg.amount_tolerance,
                0..=100_000_000,
                1_000.0,
            );
            drag_row(
                ui,
                "حداقل شباهت شرح (۰ تا ۱)",
                &mut cfg.desc_sim_min,
                0.0..=1.0,
                0.01,
            );
            drag_row(
                ui,
                "تجمیعی: روزهای به عقب",
                &mut cfg.aggregate_back_days,
                0..=365,
                1.0,
            );
            drag_row(
                ui,
                "تجمیعی: روزهای به جلو",
                &mut cfg.aggregate_fwd_days,
                0..=90,
                1.0,
            );
            drag_row(
                ui,
                "تجمیعی: حداقل تعداد اقلام",
                &mut cfg.aggregate_min_items,
                2..=50,
                1.0,
            );
            drag_row(
                ui,
                "تجمیعی: حداکثر تعداد اقلام",
                &mut cfg.aggregate_max_items,
                2..=200,
                1.0,
            );
            drag_row(
                ui,
                "زیرمجموعه: حداکثر تعداد اقلام",
                &mut cfg.subset_max_items,
                1..=30,
                1.0,
            );
            drag_row(
                ui,
                "زیرمجموعه: بودجه گره‌ها",
                &mut cfg.subset_node_budget,
                1_000..=5_000_000,
                10_000.0,
            );
        });
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        if ui.small_button("بازنشانی به پیش‌فرض").clicked() {
            app.project.config = mghb_core::matching::MatchConfig::default();
            app.push_toast("تنظیمات موتور تطبیق به پیش‌فرض بازگشت.", ToastKind::Info);
        }
    });
}

fn drag_row<T: egui::emath::Numeric>(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut T,
    range: std::ops::RangeInclusive<T>,
    speed: f64,
) {
    ui.label(label);
    ui.add(egui::DragValue::new(value).range(range).speed(speed));
    ui.end_row();
}

// ---------------------------------------------------------------------------
// ذخیره / بارگذاری پروژه
// ---------------------------------------------------------------------------

fn project_io(app: &mut App, ui: &mut egui::Ui) {
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        if ui.button("انتخاب فایل…").clicked() {
            if let Some(p) = ui_kit::pick_save_file("پروژه.json", &["json"]) {
                app.project_path = p.display().to_string();
            }
        }
        let field_width = (ui.available_width() - 220.0).max(200.0);
        ui.add_sized(
            [field_width, 24.0],
            egui::TextEdit::singleline(&mut app.project_path).hint_text("مسیر فایل پروژه (JSON)…"),
        );
        if ui.button("ذخیره پروژه").clicked() {
            let trimmed = app.project_path.trim();
            let path = if trimmed.is_empty() {
                ui_kit::pick_save_file("پروژه.json", &["json"])
            } else {
                Some(PathBuf::from(trimmed))
            };
            match path {
                Some(p) => match app.project.save_to(&p) {
                    Ok(()) => app.push_toast(
                        format!("پروژه ذخیره شد: {}", p.display()),
                        ToastKind::Success,
                    ),
                    Err(e) => app.push_toast(format!("خطای ذخیره پروژه: {e}"), ToastKind::Error),
                },
                None => app.push_toast("مسیر ذخیره مشخص نشده است.", ToastKind::Error),
            }
        }
    });
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        if ui.button("بارگذاری پروژه از فایل…").clicked() {
            let path = if app.project_path.trim().is_empty() {
                ui_kit::pick_open_file("پروژه JSON", &["json"])
            } else {
                Some(PathBuf::from(app.project_path.trim()))
            };
            match path {
                Some(p) => match Project::load_from(&p) {
                    Ok(loaded) => {
                        app.project = loaded;
                        app.bank_summary = None;
                        app.ledger_summary = None;
                        app.screen = crate::app::Screen::Home;
                        app.push_toast(
                            format!("پروژه «{}» بارگذاری شد.", app.project.name),
                            ToastKind::Success,
                        );
                    }
                    Err(e) => app.push_toast(format!("خطای بارگذاری پروژه: {e}"), ToastKind::Error),
                },
                None => app.push_toast("مسیر پروژه مشخص نشده است.", ToastKind::Error),
            }
        }
        ui.label(
            egui::RichText::new(
                "پروژه شامل داده، تنظیمات، قواعد و نتایج است و کاملاً آفلاین ذخیره می‌شود.",
            )
            .weak()
            .small(),
        );
    });
}

// ---------------------------------------------------------------------------
// ویرایش قواعد سند پیشنهادی
// ---------------------------------------------------------------------------

fn rules_editor(app: &mut App, ui: &mut egui::Ui) {
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        if ui.button("افزودن قاعده").clicked() {
            app.project.rules.push(SuggestRule {
                id: format!("rule_{}", app.project.rules.len() + 1),
                keywords: Vec::new(),
                on_withdrawal: ("1101 - حساب بانک".to_string(), "—".to_string()),
                on_deposit: ("1101 - حساب بانک".to_string(), "—".to_string()),
            });
            app.push_toast("قاعده جدید اضافه شد.", ToastKind::Info);
        }
        if ui.button("بازنشانی قواعد پیش‌فرض").clicked() {
            let n = mghb_core::suggest::default_rules().len();
            app.project.rules = mghb_core::suggest::default_rules();
            app.push_toast(
                format!("{} قاعده پیش‌فرض بازیابی شد.", ui_kit::num(n)),
                ToastKind::Info,
            );
        }
    });

    egui::ScrollArea::vertical()
        .max_height(320.0)
        .auto_shrink(false)
        .show(ui, |ui| {
            egui::Grid::new("rules_grid")
                .striped(true)
                .num_columns(6)
                .min_col_width(110.0)
                .show(ui, |ui| {
                    for c in [
                        "شناسه",
                        "کلیدواژه‌ها (با «،» جدا شوند)",
                        "برداشت: بدهکار",
                        "برداشت: بستانکار",
                        "واریز: بدهکار",
                        "واریز: بستانکار",
                    ] {
                        ui.strong(egui::RichText::new(c).size(13.0));
                    }
                    ui.end_row();

                    for i in 0..app.project.rules.len() {
                        let rule = &mut app.project.rules[i];
                        ui.label(egui::RichText::new(&rule.id).weak().small());

                        let mut joined = rule.keywords.join("، ");
                        let resp =
                            ui.add(egui::TextEdit::singleline(&mut joined).desired_width(220.0));
                        if resp.changed() {
                            rule.keywords = joined
                                .split('،')
                                .map(str::trim)
                                .filter(|s| !s.is_empty())
                                .map(String::from)
                                .collect();
                        }

                        ui.add(
                            egui::TextEdit::singleline(&mut rule.on_withdrawal.0)
                                .desired_width(120.0),
                        );
                        ui.add(
                            egui::TextEdit::singleline(&mut rule.on_withdrawal.1)
                                .desired_width(120.0),
                        );
                        ui.add(
                            egui::TextEdit::singleline(&mut rule.on_deposit.0).desired_width(120.0),
                        );
                        ui.add(
                            egui::TextEdit::singleline(&mut rule.on_deposit.1).desired_width(120.0),
                        );
                        ui.end_row();
                    }
                });

            // دکمه حذف جدا از گرید تا تداخل وام پیش نیاید
            ui.add_space(4.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                for i in 0..app.project.rules.len() {
                    let id = app.project.rules[i].id.clone();
                    if ui
                        .small_button(format!("حذف «{id}»"))
                        .on_hover_text("حذف این قاعده")
                        .clicked()
                    {
                        app.project.rules.remove(i);
                        app.push_toast(format!("قاعده «{id}» حذف شد."), ToastKind::Info);
                        break;
                    }
                }
            });
        });
}
