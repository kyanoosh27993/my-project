//! گالری طراحی — نمایش ویجت‌های شیشه‌ای برای بازبینی بصری (اسکرین‌شات زیر Xvfb).
//!
//! استفاده: `cargo run -p mghb-gui --example gallery -- --screenshot /tmp/render/g.png [dark|light] [desktop|phone]`

use std::path::PathBuf;
use std::time::Instant;

use eframe::egui::{self, Ui};
use mghb_gui::icons::Icon;
use mghb_gui::theme::{self, Tokens, Tone};
use mghb_gui::widgets as w;
use mghb_gui::{app, aurora, widgets};

struct Gallery {
    start: Instant,
    done: bool,
    path: PathBuf,
    dark: bool,
    phone: bool,
    bg: aurora::Background,
}

impl eframe::App for Gallery {
    fn ui(&mut self, root: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = root.ctx().clone();
        let t = Tokens::new(self.dark, self.phone);
        widgets::set_tokens(&ctx, t);
        ctx.set_theme(if self.dark {
            egui::ThemePreference::Dark
        } else {
            egui::ThemePreference::Light
        });
        t.apply(&ctx);
        let screen = ctx.content_rect();
        self.bg.paint(&ctx, t, screen);

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(root, |ui| {
                // شیشهٔ محتوا با حاشیه ۱۰ از لبهٔ پنجره (سبک Rustyfiles)
                let outer =
                    ui.available_rect_before_wrap()
                        .shrink(if self.phone { 0.0 } else { 10.0 });
                let mut pane = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(outer)
                        .layout(egui::Layout::top_down(egui::Align::Min)),
                );
                let p = pane.painter().clone();
                p.rect_filled(outer, t.r_panel(), t.panel_fill);
                p.rect_stroke(
                    outer,
                    t.r_panel(),
                    egui::Stroke::new(1.0, t.card_border),
                    egui::StrokeKind::Middle,
                );
                p.rect_stroke(
                    outer.shrink(1.0),
                    t.r_panel(),
                    egui::Stroke::new(1.0, t.shine),
                    egui::StrokeKind::Inside,
                );
                // نوار تب بالای شیشه
                let mut chrome = pane.new_child(
                    egui::UiBuilder::new()
                        .max_rect(egui::Rect::from_min_size(
                            outer.left_top(),
                            egui::vec2(outer.width(), 48.0),
                        ))
                        .layout(egui::Layout::right_to_left(egui::Align::Center)),
                );
                chrome.add_space(14.0);
                for (i, (name, icon)) in [
                    ("خانه", Icon::Home),
                    ("فایل‌های اسکن‌شده", Icon::Review),
                    ("نتایج", Icon::Results),
                    ("خروجی‌ها", Icon::Export),
                    ("تنظیمات", Icon::Settings),
                ]
                .iter()
                .enumerate()
                {
                    let sel = i == 1;
                    let (r, resp) = chrome.allocate_exact_size(
                        egui::vec2(w::text_w(&ctx, name, t.type_.body, sel) + 52.0, 34.0),
                        egui::Sense::click(),
                    );
                    let fill = if sel {
                        theme::with_alpha(t.accent, 0.16)
                    } else if resp.hovered() {
                        t.hover
                    } else {
                        egui::Color32::TRANSPARENT
                    };
                    chrome.painter().rect_filled(r, t.r_button(), fill);
                    Icon::paint(
                        *icon,
                        chrome.painter(),
                        egui::Rect::from_center_size(
                            egui::pos2(r.right() - 18.0, r.center().y),
                            egui::vec2(18.0, 18.0),
                        ),
                        if sel { t.accent } else { t.text2 },
                        1.75,
                    );
                    let line = mghb_gui::rtl::layout_line(
                        &ctx,
                        name,
                        if sel {
                            app::font_bold(t.type_.body)
                        } else {
                            app::font(t.type_.body)
                        },
                        if sel { t.text1 } else { t.text2 },
                    );
                    mghb_gui::rtl::paint_line_at(
                        chrome.painter(),
                        egui::pos2(
                            r.right() - 36.0 - line.size.x,
                            r.center().y - line.size.y / 2.0,
                        ),
                        &line,
                    );
                    chrome.add_space(2.0);
                }
                let mut content = pane.new_child(
                    egui::UiBuilder::new()
                        .max_rect(egui::Rect::from_min_max(
                            outer.min + egui::vec2(16.0, 64.0),
                            outer.max - egui::vec2(16.0, 84.0),
                        ))
                        .layout(egui::Layout::top_down(egui::Align::Max)),
                );
                self.gallery(&mut content, t);
                // داک شناور (فقط دسکتاپ)
                if !self.phone {
                    self.dock(&ctx, t, outer);
                }
            });

        if !self.done && self.start.elapsed().as_secs_f32() > 1.2 {
            self.done = true;
            let path = self.path.clone();
            if let Some(dir) = path.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            ctx.request_screenshot(move |img: std::sync::Arc<egui::ColorImage>| {
                match app::save_color_image_png(&img, &path) {
                    Ok(()) => {
                        eprintln!("gallery saved: {}", path.display());
                        std::process::exit(0);
                    }
                    Err(e) => {
                        eprintln!("gallery save failed: {e}");
                        std::process::exit(1);
                    }
                }
            });
            ctx.request_repaint();
        } else {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }
}

impl Gallery {
    fn gallery(&mut self, ui: &mut Ui, t: Tokens) {
        let h_touch = t.touch;
        let h_text = |ui: &mut Ui, size: f32| {
            mghb_gui::rtl::ctx_row_height(ui.ctx(), &app::font(size)) + 4.0
        };
        w::h1(ui, "گالری طراحی — شیشه‌ای");
        w::label_weak(ui, "همهٔ متن از موتور RTL می‌گذرد؛ ارقام با فونت Num جدولی");
        w::gap(ui, 3);
        // اعداد
        let h_num = h_text(ui, 28.0) + 8.0;
        w::row(ui, h_num, |ui| {
            w::num_b(ui, 4_000_000, 28.0, t.text1);
            w::label(ui, "ریال");
            ui.separator();
            w::num(ui, -1_234_567, 20.0, t.bad);
            ui.separator();
            w::num_text(ui, "۱۴۰۳/۰۵/۱۲", 20.0, t.text1);
            ui.separator();
            w::label(ui, &w::fmt_pct(87.6));
            ui.separator();
            w::label(ui, "سند ۱۴۰۳/۰۵/۱۲ به مبلغ ۵٬۰۰۰٬۰۰۰ ریال");
        });
        w::gap(ui, 3);
        // دکمه‌ها
        w::row(ui, h_touch, |ui| {
            w::button(ui, "افزودن فایل", Some(Icon::Plus), w::Btn::Primary);
            w::button(ui, "ذخیره", Some(Icon::Save), w::Btn::Secondary);
            w::button(ui, "بازبینی", None, w::Btn::Secondary);
            w::button(ui, "خالی", Some(Icon::Import), w::Btn::Ghost);
            w::button(ui, "حذف", Some(Icon::Trash), w::Btn::Danger);
            w::icon_button(ui, Icon::Sun, "تم روشن");
            w::icon_button_kind(ui, Icon::Refresh, w::Btn::Secondary, "اجرای دوباره");
        });
        w::gap(ui, 2);
        // چیپ‌ها
        let h_chip = if t.mobile { 34.0 } else { 26.0 };
        w::row(ui, h_chip, |ui| {
            w::chip(ui, "همهٔ ردیف‌ها", Tone::Neutral, true);
            w::chip(ui, "نیازمند اصلاح", Tone::Bad, false);
            w::chip(ui, "بازبینی", Tone::Fix, false);
            w::chip(ui, "سالم", Tone::Ok, false);
            ui.add_space(12.0);
            w::status(ui, "سالم", Tone::Ok);
            w::status(ui, "کهربا — بازبینی", Tone::Fix);
            w::status(ui, "قرمز", Tone::Bad);
            w::status(ui, "اطلاع", Tone::Info);
        });
        w::gap(ui, 3);
        // کارت‌ها (سه کارت هم‌ارتفاع)
        let card_h = 150.0;
        let card_w = if t.mobile {
            (ui.available_width() - 16.0) / 2.0
        } else {
            230.0
        };
        w::row_w(ui, ui.available_width(), card_h, |ui| {
            w::card(
                ui,
                card_w,
                card_h,
                Some("درصد تطبیق"),
                Some("تعداد"),
                |ui| {
                    w::row(ui, 64.0, |ui| {
                        w::ring(ui, 0.87, 56.0, t.ok);
                        w::num_b(ui, 87, 28.0, t.text1);
                        w::label(ui, "٪");
                    });
                    w::bar(ui, 0.87, t.ok);
                },
            );
            ui.add_space(8.0);
            w::card(
                ui,
                card_w,
                card_h,
                Some("مبالغ بی‌مبنا"),
                Some("ریال"),
                |ui| {
                    w::num_b(ui, 12_450_000, 28.0, t.bad);
                    w::label_weak(ui, "۴ مورد");
                    w::bar(ui, 0.42, t.bad);
                },
            );
            if !t.mobile {
                ui.add_space(8.0);
                w::card(ui, card_w, card_h, Some("جمع‌ها"), None, |ui| {
                    w::row(ui, 28.0, |ui| {
                        w::label(ui, "واریز");
                        w::num(ui, 5_000_500, 20.0, t.ok);
                    });
                    w::row(ui, 28.0, |ui| {
                        w::label(ui, "برداشت");
                        w::num(ui, 4_000_000, 20.0, t.bad);
                    });
                });
            }
        });
        w::gap(ui, 3);
        w::section_title(ui, "فیلدها");
        w::gap(ui, 2);
        w::row(ui, h_touch, |ui| {
            let mut s = String::from("۱۴۰۳/۰۵/۱۲");
            w::text_field(ui, &mut s, "نام…", 200.0);
            let mut q = String::new();
            w::search_box(ui, &mut q, "جستجو…");
            let mut on = true;
            w::switch(ui, &mut on);
            let mut sel = 0usize;
            w::select(
                ui,
                &[
                    "گزینهٔ یک ۱۴۰۳".to_string(),
                    "گزینهٔ دو".to_string(),
                    "گزینهٔ سه".to_string(),
                ],
                &mut sel,
                "sel1",
            );
        });
        w::gap(ui, 2);
        w::row(ui, h_touch, |ui| {
            let mut seg = 1usize;
            w::segmented(
                ui,
                &[("تطبیق‌ها", Some(12)), ("باز", Some(3)), ("همه", None)],
                &mut seg,
                "seg1",
            );
            w::label_b(ui, "بولد ۱۴۰۳", 16.0, t.text1);
            w::label_s(ui, "ثانویه ۱۲۳", 14.0, t.text2);
            w::label_s(ui, "ضعیف ۴۵۶", 13.0, t.text3);
        });
        w::gap(ui, 2);
        w::skeleton(ui, "در حال خواندن فایل…");
        w::divider(ui);
        w::gap(ui, 1);
        w::label_wrap(ui, "متن چندخطی: هیچ ردیفی حذف نمی‌شود؛ موارد مشکوک رنگی می‌شوند و قابل اصلاح‌اند. جمع ستون‌ها با هر اصلاح به‌روز می‌شود (۵٬۰۰۰٬۰۰۰ ریال).", 14.0, t.text2);
        w::gap(ui, 2);
        // آیکن‌ها
        let icons_w: f32 = 46.0 * 28.0;
        w::row_w(ui, icons_w.min(ui.available_width()), 28.0, |ui| {
            for i in [
                Icon::Home,
                Icon::Review,
                Icon::Results,
                Icon::Export,
                Icon::Settings,
                Icon::About,
                Icon::Plus,
                Icon::Import,
                Icon::Trash,
                Icon::Search,
                Icon::Edit,
                Icon::Check,
                Icon::Close,
                Icon::Undo,
                Icon::Redo,
                Icon::Filter,
                Icon::Sort,
                Icon::Refresh,
                Icon::Save,
                Icon::Play,
                Icon::Copy,
                Icon::Eye,
                Icon::Columns,
                Icon::Warn,
                Icon::Error,
                Icon::Info,
                Icon::Ok,
                Icon::Sun,
                Icon::Moon,
                Icon::System,
                Icon::Doc,
                Icon::Sheet,
                Icon::Pdf,
                Icon::Csv,
                Icon::Folder,
                Icon::ChevronLeft,
                Icon::ChevronRight,
                Icon::ChevronUp,
                Icon::ChevronDown,
                Icon::More,
                Icon::Bank,
                Icon::Book,
                Icon::Calendar,
                Icon::Hash,
                Icon::Clock,
                Icon::Spark,
            ] {
                i.show(ui, 22.0, t.text1);
            }
        });
    }

    /// داک شناور با بزرگ‌شدن گاوسی (روی hover)
    fn dock(&mut self, ctx: &egui::Context, t: Tokens, outer: egui::Rect) {
        egui::Area::new(egui::Id::unique("gallery-dock"))
            .order(egui::Order::Foreground)
            .fixed_pos(egui::pos2(outer.center().x - 150.0, outer.bottom() - 80.0))
            .show(ctx, |ui| {
                let frame = t.frame_float().inner_margin(egui::Margin::symmetric(10, 8));
                let resp = frame.show(ui, |ui| {
                    w::row(ui, 60.0, |ui| {
                        let mouse = ui.input(|i| i.pointer.hover_pos());
                        for icon in [
                            Icon::Home,
                            Icon::Review,
                            Icon::Results,
                            Icon::Export,
                            Icon::Settings,
                        ] {
                            let (r, resp) = ui
                                .allocate_exact_size(egui::vec2(48.0, 48.0), egui::Sense::click());
                            // بزرگ‌شدن: g = exp(−(d/52)²)
                            let g = mouse
                                .map(|m| (-((m.x - r.center().x) / 52.0).powi(2)).exp())
                                .unwrap_or(0.0);
                            let g = ctx.animate_value_with_time(resp.id, g, 0.08);
                            let size = 26.0 + 6.0 * g;
                            let cy = r.center().y - 6.0 * g;
                            let hover = resp.hovered();
                            let fill = if hover {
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
                                icon,
                                ui.painter(),
                                egui::Rect::from_center_size(
                                    egui::pos2(r.center().x, cy),
                                    egui::vec2(size, size),
                                ),
                                if hover { t.accent } else { t.text1 },
                                1.75,
                            );
                        }
                    })
                });
                w::paint_shine(ui, resp.response.rect, t.r_float(), t);
            });
    }
}

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let (p_idx, m_idx) = if args.get(1).map(String::as_str) == Some("--screenshot") {
        (2, 3)
    } else {
        (1, 2)
    };
    let path = PathBuf::from(
        args.get(p_idx)
            .map(String::as_str)
            .unwrap_or("/tmp/render/gallery.png"),
    );
    let mode = args.get(m_idx).cloned().unwrap_or_else(|| "dark".into());
    let (dark, phone) = match mode.as_str() {
        "light" => (false, false),
        "phone" => (true, true),
        "phone-light" => (false, true),
        _ => (true, false),
    };
    let native = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("gallery")
            .with_inner_size(if phone {
                [400.0, 860.0]
            } else {
                [1200.0, 800.0]
            })
            .with_resizable(false),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    eframe::run_native(
        "gallery",
        native,
        Box::new(move |cc| {
            app::install_fonts(&cc.egui_ctx);
            let t = Tokens::new(dark, phone);
            t.apply(&cc.egui_ctx);
            cc.egui_ctx.set_theme(if dark {
                egui::ThemePreference::Dark
            } else {
                egui::ThemePreference::Light
            });
            Ok(Box::new(Gallery {
                start: Instant::now(),
                done: false,
                path,
                dark,
                phone,
                bg: aurora::Background::default(),
            }) as Box<dyn eframe::App>)
        }),
    )
}
