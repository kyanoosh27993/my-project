//! آزمایشگاه متن — رندر کنترل‌شدهٔ رشته‌های ترکیبی (فارسی + عدد + لاتین) برای بررسی
//! رفتار موتور متن egui و راستی‌آزمایی موتور RTL خودم. اجرا:
//! `cargo run -p mghb-gui --example textlab -- <out.png> [engine]`
//! engine = `plain` (لیبل معمولی egui) یا `rtl` (موتور RTL خودم).

#![allow(dead_code)]

use eframe::egui;
use mghb_core::persian;
use std::path::PathBuf;
use std::time::Instant;

fn cases() -> Vec<(&'static str, String)> {
    if std::env::var("TEXTLAB_PROBES").is_ok() {
        return vec![
            ("P1 persian digits plain", "۱۲۳۴۵۶۷۸۹۰".into()),
            ("P2 persian digits with slash", "۱۲۳/۴۵۶".into()),
            ("P3 ascii digits", "1234567890".into()),
            ("P4 date", "۱۴۰۳/۰۵/۱۲".into()),
            ("P5 latin then persian digits", "abc ۱۲۳".into()),
            ("P6 persian digits then latin", "۱۲۳ abc".into()),
            ("P7 persian digits with ascii comma", "۱,۲۳۴,۵۶۷".into()),
            ("P8 persian digits with U+066C", "۱٬۲۳۴٬۵۶۷".into()),
            ("P9 amount with rial", "۵٬۰۰۰٬۰۰۰ ریال".into()),
            ("P10 label then amount", "جمع: ۵٬۰۰۰٬۰۰۰".into()),
            ("P11 arabic-indic digits", "١٢٣٤٥".into()),
            ("P12 mixed persian ascii", "۱۲۳456".into()),
        ];
    }
    vec![
        (
            "A amount+rial (U+066C)",
            format!(
                "جمع واریز: {} ریال",
                persian::format_number(5_000_000, true)
            ),
        ),
        (
            "B amount+rial (ascii comma)",
            format!(
                "جمع واریز: {} ریال",
                persian::format_number(5_000_000, false).replace(',', ",")
            ),
        ),
        (
            "C amount alone (U+066C)",
            persian::format_number(5_000_000, true),
        ),
        (
            "D rial before amount",
            format!("ریال {}", persian::format_number(29_500_000, true)),
        ),
        ("E date alone", "۱۴۰۳/۰۵/۱۲".to_string()),
        ("F date with label", "تاریخ: ۱۴۰۳/۰۵/۱۲".to_string()),
        ("G mixed digits date", "۱۴۰۳-05-12".to_string()),
        ("H iso date", "2024-08-12".to_string()),
        (
            "I desc with number",
            "واریز کارتخوان ۱۲۳۴۵۶ شعبه ۳".to_string(),
        ),
        ("J paren amount", "(۵۰۰,۰۰۰)".to_string()),
        ("K decimal", "۱٬۲۵۰٫۵۰".to_string()),
        ("L percent", "پوشش: ۹۵٪".to_string()),
        ("M latin+ref", "ABC123 واریز".to_string()),
        ("N zwnj", "برنامهٔ مغایرت‌گیری هوشمند بانکی".to_string()),
        ("O english", "Smart Bank Reconciliation v2.1".to_string()),
        (
            "P mixed sentence",
            "واریز از حساب 5897 به بانک ملت".to_string(),
        ),
        (
            "Q negative amount",
            persian::format_number(-1_250_000, true),
        ),
        ("R time after date", "۱۴۰۳/۰۵/۱۲ ۱۴:۳۵".to_string()),
        ("S range", "از ۱۰ تا ۲۰ مهر".to_string()),
        (
            "T slash-date in sentence",
            "تاریخ تراکنش ۱۴۰۳/۰۵/۱۲ ثبت شد".to_string(),
        ),
    ]
}

struct Lab {
    start: Instant,
    done: bool,
    path: PathBuf,
    engine: String,
}

impl eframe::App for Lab {
    fn ui(&mut self, root: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = root.ctx().clone();
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(egui::Color32::from_gray(245)))
            .show(root, |ui| {
                ui.add_space(8.0);
                for (title, text) in cases() {
                    ui.separator();
                    ui.label(egui::RichText::new(title).small().weak());
                    match self.engine.as_str() {
                        "rtl" => {
                            // row 1: RTL engine (wrapped-aware painter, right aligned)
                            let font = egui::FontId::proportional(22.0);
                            if std::env::var("TEXTLAB_DEBUG").is_ok() {
                                for seg in mghb_gui::rtl::segments(text.as_str()) {
                                    let line = mghb_gui::rtl::layout_line(
                                        ui.ctx(),
                                        seg.text,
                                        font.clone(),
                                        egui::Color32::BLACK,
                                    );
                                    let _ = line
                                        .runs
                                        .iter()
                                        .map(|r| {
                                            let g: String = r
                                                .galley
                                                .rows
                                                .first()
                                                .map(|row| {
                                                    row.glyphs.iter().map(|gl| gl.chr).collect()
                                                })
                                                .unwrap_or_default();
                                            eprintln!(
                                                "DBG seg={:?} dir={:?} job_text={:?} glyphs={:?}",
                                                seg.text, seg.dir, r.galley.job.text, g
                                            );
                                            0
                                        })
                                        .sum::<i32>();
                                }
                            }
                            egui::Frame::new()
                                .fill(egui::Color32::from_gray(225))
                                .inner_margin(6.0)
                                .show(ui, |ui| {
                                    let width = ui.available_width().min(1000.0);
                                    ui.set_min_width(width);
                                    mghb_gui::rtl::label(
                                        ui,
                                        text.as_str(),
                                        font,
                                        egui::Color32::from_gray(20),
                                    );
                                });
                        }
                        "segments" => {
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    for seg in mghb_gui::rtl::segments(text.as_str()) {
                                        ui.label(egui::RichText::new(seg.text).size(22.0));
                                    }
                                },
                            );
                        }
                        "probe" => {
                            ui.label(egui::RichText::new(text.as_str()).size(40.0));
                        }
                        _ => {
                            ui.label(egui::RichText::new(text.as_str()).size(22.0));
                        }
                    }
                }
            });

        if !self.done && self.start.elapsed().as_secs_f32() > 1.0 {
            self.done = true;
            let path = self.path.clone();
            if let Some(dir) = path.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            ctx.request_screenshot(move |img: std::sync::Arc<egui::ColorImage>| {
                match mghb_gui::app::save_color_image_png(&img, &path) {
                    Ok(()) => {
                        eprintln!("textlab saved: {}", path.display());
                        std::process::exit(0);
                    }
                    Err(e) => {
                        eprintln!("textlab save failed: {e}");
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

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    // هر دو قرارداد: `textlab <out.png> [engine]` و `textlab --screenshot <out.png> [engine]`
    let (p_idx, e_idx) = if args.get(1).map(String::as_str) == Some("--screenshot") {
        (2, 3)
    } else {
        (1, 2)
    };
    let path = PathBuf::from(
        args.get(p_idx)
            .map(String::as_str)
            .unwrap_or("/tmp/render/textlab.png"),
    );
    let engine = args
        .get(e_idx)
        .cloned()
        .unwrap_or_else(|| "plain".to_string());
    let native = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("textlab")
            .with_inner_size([1100.0, 1700.0])
            .with_resizable(false),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    eframe::run_native(
        "textlab",
        native,
        Box::new(move |cc| {
            mghb_gui::app::install_fonts(&cc.egui_ctx);
            Ok(Box::new(Lab {
                start: Instant::now(),
                done: false,
                path,
                engine,
            }) as Box<dyn eframe::App>)
        }),
    )
}
