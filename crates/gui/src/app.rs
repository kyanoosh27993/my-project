//! وضعیت برنامه، پنل‌های مشترک (نوار بالا/منوی راست/نوار پیام) و مدیریت فونت/تم.

use eframe::egui;
use mghb_core::project::Project;
#[cfg(test)]
use mghb_core::APP_NAME_EN;
use mghb_core::APP_NAME_FA;

use crate::crash;
use crate::screens;

pub const VAZIR_REGULAR: &[u8] = include_bytes!("../../../assets/fonts/Vazirmatn-Regular.ttf");
pub const VAZIR_BOLD: &[u8] = include_bytes!("../../../assets/fonts/Vazirmatn-Bold.ttf");
/// فونت‌های مشتق‌شدهٔ «Num»: رقم ASCII → گلیف رقم فارسی (تولید با tools/make_num_fonts.py) —
/// برای شکل‌دهی LTR گارانتی‌شدهٔ قطعه‌های عددی در موتور RTL (بخش rtl.rs).
pub const VAZIR_NUM_REGULAR: &[u8] =
    include_bytes!("../../../assets/fonts/Vazirmatn-Regular-Num.ttf");
pub const VAZIR_NUM_BOLD: &[u8] = include_bytes!("../../../assets/fonts/Vazirmatn-Bold-Num.ttf");

pub const FAMILY_REGULAR: &str = "Vazirmatn";
pub const FAMILY_BOLD: &str = "Vazirmatn-Bold";
pub const FAMILY_NUM_REGULAR: &str = "VazirmatnNum";
pub const FAMILY_NUM_BOLD: &str = "VazirmatnNum-Bold";

/// فونت معمولی رابط با اندازهٔ دلخواه
pub fn font(size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Name(FAMILY_REGULAR.into()))
}
/// فونت بولد رابط با اندازهٔ دلخواه
pub fn font_bold(size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Name(FAMILY_BOLD.into()))
}

// ---------------------------------------------------------------------------
// صفحه‌ها
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Screen {
    #[default]
    Home,
    Data,
    Run,
    Results,
    Suggestions,
    Exports,
    Settings,
    About,
}

impl Screen {
    /// ترتیب آیتم‌های منوی اصلی (بدون «اجرای مغایرت‌گیری» که با دکمه‌های سریع باز می‌شود).
    pub const MENU: [Screen; 7] = [
        Screen::Home,
        Screen::Data,
        Screen::Results,
        Screen::Suggestions,
        Screen::Exports,
        Screen::Settings,
        Screen::About,
    ];

    pub fn label_fa(self) -> &'static str {
        match self {
            Screen::Home => "خانه",
            Screen::Data => "ورود داده",
            Screen::Run => "اجرای مغایرت‌گیری",
            Screen::Results => "نتایج مغایرت‌گیری",
            Screen::Suggestions => "سندهای پیشنهادی",
            Screen::Exports => "خروجی‌ها",
            Screen::Settings => "تنظیمات",
            Screen::About => "درباره",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ResultsTab {
    #[default]
    Matches,
    UnmatchedBank,
    UnmatchedLedger,
    AmountMismatch,
}

impl ResultsTab {
    pub const ALL: [(ResultsTab, &'static str); 4] = [
        (ResultsTab::Matches, "تطبیق‌ها"),
        (ResultsTab::UnmatchedBank, "بانک بدون ثبت"),
        (ResultsTab::UnmatchedLedger, "دفتر بدون مبنا"),
        (ResultsTab::AmountMismatch, "مغایرت مبلغ"),
    ];
}

// ---------------------------------------------------------------------------
// پیام‌ها (Toast)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Success,
    Error,
}

#[derive(Debug, Clone)]
pub struct Toast {
    pub text: String,
    pub kind: ToastKind,
    pub age: f32,
}

// ---------------------------------------------------------------------------
// خلاصه واردات (مشاهده‌ای؛ در فایل پروژه ذخیره نمی‌شود)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default)]
pub struct ImportSummary {
    pub file_name: String,
    pub rows: usize,
    pub encoding: Option<String>,
    pub delimiter: Option<char>,
    pub confidence: f32,
    pub rationale: Vec<String>,
    pub warnings: Vec<String>,
    /// شواهد استخراج PDF (D19) — جدا از هشدارها نمایش داده می‌شود
    pub pdf_evidence: Vec<String>,
    pub skipped_rows: usize,
}

impl ImportSummary {
    pub fn from_bank(pb: &mghb_core::import::ParsedBank) -> Self {
        let is_pdf = pb.source_file.to_lowercase().ends_with(".pdf");
        let (warnings, pdf_evidence) = split_pdf_evidence(&pb.warnings, is_pdf);
        Self {
            file_name: pb.source_file.clone(),
            rows: pb.txns.len(),
            encoding: if is_pdf {
                Some("PDF (استخراج جدول)".to_string())
            } else {
                pb.encoding.map(|e| e.label_fa().to_string())
            },
            delimiter: pb.delimiter,
            confidence: pb.mapping.confidence,
            rationale: pb.mapping.rationale.clone(),
            warnings,
            pdf_evidence,
            skipped_rows: pb.skipped_rows,
        }
    }

    pub fn from_ledger(pl: &mghb_core::import::ParsedLedger) -> Self {
        let is_pdf = pl.source_file.to_lowercase().ends_with(".pdf");
        let (warnings, pdf_evidence) = split_pdf_evidence(&pl.warnings, is_pdf);
        Self {
            file_name: pl.source_file.clone(),
            rows: pl.entries.len(),
            encoding: if is_pdf {
                Some("PDF (استخراج جدول)".to_string())
            } else {
                pl.encoding.map(|e| e.label_fa().to_string())
            },
            delimiter: pl.delimiter,
            confidence: pl.mapping.confidence,
            rationale: pl.mapping.rationale.clone(),
            warnings,
            pdf_evidence,
            skipped_rows: pl.skipped_rows,
        }
    }
}

/// جداکردن شواهد استخراج PDF از هشدارهای واقعی (هشدار مانده و ردیف‌های نادیده همیشه هشدارند)
fn split_pdf_evidence(all: &[String], is_pdf: bool) -> (Vec<String>, Vec<String>) {
    if !is_pdf {
        return (all.to_vec(), Vec::new());
    }
    let mut warnings = Vec::new();
    let mut evidence = Vec::new();
    for w in all {
        if w.starts_with("کنترل مانده") || w.contains("نادیده گرفته شد") {
            warnings.push(w.clone());
        } else {
            evidence.push(w.clone());
        }
    }
    (warnings, evidence)
}

// ---------------------------------------------------------------------------
// وضعیت اسکرین‌شات
// ---------------------------------------------------------------------------

pub struct ShotState {
    pub started: std::time::Instant,
    pub requested: bool,
    pub path: std::path::PathBuf,
}

// ---------------------------------------------------------------------------
// برنامه
// ---------------------------------------------------------------------------

pub struct App {
    pub project: Project,
    pub screen: Screen,
    pub results_tab: ResultsTab,
    pub dark: bool,
    pub toasts: Vec<Toast>,

    pub bank_summary: Option<ImportSummary>,
    pub ledger_summary: Option<ImportSummary>,
    pub bank_path: String,
    pub ledger_path: String,

    pub project_path: String,
    pub xlsx_path: String,
    pub csv_dir: String,
    pub html_path: String,
    pub pdf_path: String,

    pub shot: Option<ShotState>,

    /// گزارش کرش اجرای قبلی (از فایل لاگ) — در بالای صفحه نمایش داده می‌شود
    pub prev_crash: Option<String>,
    /// کاربر بنر گزارش را برای این نشست بست
    pub crash_banner_hidden: bool,
}

impl App {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        demo: bool,
        demo_pdf: bool,
        screenshot: Option<std::path::PathBuf>,
    ) -> Self {
        install_fonts(&cc.egui_ctx);
        tweak_styles(&cc.egui_ctx);

        let mut app = Self {
            project: Project::new("پروژه بدون نام"),
            screen: Screen::Home,
            results_tab: ResultsTab::default(),
            dark: false,
            toasts: Vec::new(),
            bank_summary: None,
            ledger_summary: None,
            bank_path: String::new(),
            ledger_path: String::new(),
            project_path: String::new(),
            xlsx_path: String::new(),
            csv_dir: String::new(),
            html_path: String::new(),
            pdf_path: String::new(),
            shot: screenshot.map(|path| ShotState {
                started: std::time::Instant::now(),
                requested: false,
                path,
            }),
            prev_crash: crash::load_previous(),
            crash_banner_hidden: false,
        };
        if demo {
            app.load_sample();
        }
        if demo_pdf {
            app.load_pdf_sample();
            app.run_reconciliation();
            app.screen = Screen::Results;
        }
        app
    }

    /// بارگذاری داده نمونه داخلی و اجرای کامل مغایرت‌گیری.
    pub fn load_sample(&mut self) {
        let ds = mghb_core::sample::dataset();
        self.project.bank_txns = ds.bank;
        self.project.ledger_entries = ds.ledger;
        self.project.bank_source = "داده نمونه داخلی".to_string();
        self.project.ledger_source = "داده نمونه داخلی".to_string();
        self.run_reconciliation();
        self.push_toast(
            "داده نمونه بارگذاری و مغایرت‌گیری اجرا شد.",
            ToastKind::Success,
        );
    }

    /// بارگذاری نمونه PDF فارسی (بانک + دفتر) — تولید با krilla و واردات با موتور موج ۶.
    pub fn load_pdf_sample(&mut self) {
        let ds = mghb_core::sample::dataset();
        let dir = std::env::temp_dir().join("mghb-pdf-sample");
        if std::fs::create_dir_all(&dir).is_err() {
            self.push_toast("ساخت پوشه موقت ممکن نشد.".to_string(), ToastKind::Error);
            return;
        }
        let bank_path = dir.join("bank_statement.pdf");
        let ledger_path = dir.join("ledger.pdf");
        match (
            mghb_core::pdf::sample_pdf::bank_statement_pdf(&ds),
            mghb_core::pdf::sample_pdf::ledger_pdf(&ds),
        ) {
            (Ok(b), Ok(l)) => {
                if std::fs::write(&bank_path, b).is_err()
                    || std::fs::write(&ledger_path, l).is_err()
                {
                    self.push_toast(
                        "نوشتن فایل نمونه PDF ممکن نشد.".to_string(),
                        ToastKind::Error,
                    );
                    return;
                }
                self.import_bank_from(&bank_path);
                self.import_ledger_from(&ledger_path);
                self.push_toast(
                    "نمونه PDF فارسی (بانک + دفتر) تولید و بارگذاری شد.".to_string(),
                    ToastKind::Success,
                );
            }
            _ => self.push_toast("تولید نمونه PDF شکست خورد.".to_string(), ToastKind::Error),
        }
    }

    /// بارگذاری فایل گردش حساب بانکی (CSV/Excel/PDF) با استنتاج ستون‌ها.
    pub fn import_bank_from(&mut self, path: &std::path::Path) {
        match mghb_core::import::import_bank(path) {
            Ok(pb) => {
                let summary = ImportSummary::from_bank(&pb);
                let rows = summary.rows;
                self.project.bank_txns = pb.txns;
                self.project.bank_source = path.display().to_string();
                self.bank_summary = Some(summary);
                self.push_toast(
                    format!("فایل بانک وارد شد: {} ردیف", crate::ui_kit::num(rows)),
                    ToastKind::Success,
                );
            }
            Err(e) => {
                self.push_toast(format!("خطای ورود فایل بانک: {e}"), ToastKind::Error);
            }
        }
    }

    /// بارگذاری فایل گردش دفتر حسابداری (CSV/Excel) با استنتاج ستون‌ها.
    pub fn import_ledger_from(&mut self, path: &std::path::Path) {
        match mghb_core::import::import_ledger(path) {
            Ok(pl) => {
                let summary = ImportSummary::from_ledger(&pl);
                let rows = summary.rows;
                self.project.ledger_entries = pl.entries;
                self.project.ledger_source = path.display().to_string();
                self.ledger_summary = Some(summary);
                self.push_toast(
                    format!("فایل دفتر وارد شد: {} ردیف", crate::ui_kit::num(rows)),
                    ToastKind::Success,
                );
            }
            Err(e) => {
                self.push_toast(format!("خطای ورود فایل دفتر: {e}"), ToastKind::Error);
            }
        }
    }

    /// اجرای موتور تطبیق + سند پیشنهادی روی داده فعلی.
    pub fn run_reconciliation(&mut self) {
        let cfg = self.project.config.clone();
        let result = mghb_core::matching::reconcile(
            &self.project.bank_txns,
            &self.project.ledger_entries,
            &cfg,
        );
        self.project.suggestions = mghb_core::suggest::suggest_entries(
            &result,
            &self.project.rules,
            &self.project.bank_txns,
            &self.project.ledger_entries,
        );
        self.project.result = Some(result);
    }

    pub fn push_toast(&mut self, text: impl Into<String>, kind: ToastKind) {
        let text = text.into();
        // خطاها در گزارش عیب‌یابی هم ثبت می‌شوند تا در صورت نیاز کاربر بتواند بفرستد
        if kind == ToastKind::Error {
            crash::push(&text);
        }
        self.toasts.push(Toast {
            text,
            kind,
            age: 0.0,
        });
        if self.toasts.len() > 50 {
            let overflow = self.toasts.len() - 50;
            self.toasts.drain(0..overflow);
        }
    }

    fn tick_toasts(&mut self, dt: f32) {
        for t in &mut self.toasts {
            t.age += dt;
        }
        self.toasts.retain(|t| t.age < 6.0);
    }

    fn apply_theme(&mut self, ctx: &egui::Context) {
        let want = if self.dark {
            egui::Theme::Dark
        } else {
            egui::Theme::Light
        };
        if ctx.theme() != want {
            ctx.set_theme(want);
        }
    }

    fn handle_screenshot(&mut self, ctx: &egui::Context) {
        let Some(shot) = &mut self.shot else { return };
        if shot.requested {
            return;
        }
        let elapsed = shot.started.elapsed().as_secs_f32();
        if elapsed >= 1.5 {
            shot.requested = true;
            let path = shot.path.clone();
            if let Some(dir) = path.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            ctx.request_screenshot(move |img: std::sync::Arc<egui::ColorImage>| {
                match save_color_image_png(&img, &path) {
                    Ok(()) => {
                        eprintln!("screenshot saved: {}", path.display());
                        std::process::exit(0);
                    }
                    Err(e) => {
                        eprintln!("screenshot save failed: {e}");
                        std::process::exit(1);
                    }
                }
            });
            ctx.request_repaint();
        } else {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }

    // -----------------------------------------------------------------------
    // پنل‌ها (در egui 0.38 پنل‌ها داخل Ui ریشه ساخته می‌شوند)
    // -----------------------------------------------------------------------

    // -----------------------------------------------------------------------
    // بنر گزارش خطای اجرای قبلی (عیب‌یابی)
    // -----------------------------------------------------------------------

    fn crash_banner(&mut self, root: &mut egui::Ui) {
        if self.crash_banner_hidden {
            return;
        }
        let Some(report) = self.prev_crash.clone() else {
            return;
        };
        egui::Panel::top("crash_report_banner").show(root, |ui| {
            egui::Frame::new()
                .fill(egui::Color32::from_rgb(88, 18, 18))
                .inner_margin(8.0)
                .show(ui, |ui| {
                    ui.with_layout(egui::Layout::top_down(egui::Align::RIGHT), |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new("⚠ گزارش خطای اجرای قبلی برنامه")
                                    .size(16.0)
                                    .strong()
                                    .color(egui::Color32::from_rgb(255, 205, 205)),
                            );
                            if ui
                                .button(
                                    egui::RichText::new("کپی گزارش")
                                        .color(egui::Color32::from_rgb(255, 255, 255)),
                                )
                                .clicked()
                            {
                                ui.ctx().copy_text(report.clone());
                                self.push_toast(
                                    "گزارش خطا کپی شد — آن را برای پشتیبانی بفرستید.",
                                    ToastKind::Success,
                                );
                            }
                            if ui.button("پاک‌کردن گزارش").clicked() {
                                crash::clear_files();
                                self.prev_crash = None;
                                self.push_toast("گزارش خطا پاک شد.", ToastKind::Info);
                            }
                            if ui.button("بستن").clicked() {
                                self.crash_banner_hidden = true;
                            }
                        });
                        ui.add_space(4.0);
                        if let Some(path) = crash::primary_path() {
                            ui.label(
                                egui::RichText::new(format!(
                                    "فایل گزارش: {} (این فایل را می‌توانید ضمیمهٔ پیام کنید)",
                                    path.display()
                                ))
                                .small()
                                .color(egui::Color32::from_rgb(255, 230, 230)),
                            );
                        }
                        let mut shown = report.clone();
                        ui.with_layout(egui::Layout::left_to_right(egui::Align::TOP), |ui| {
                            egui::ScrollArea::vertical()
                                .max_height(140.0)
                                .show(ui, |ui| {
                                    ui.add(
                                        egui::TextEdit::multiline(&mut shown)
                                            .desired_rows(4)
                                            .desired_width(ui.available_width())
                                            // فونت پیش‌فرض (وزیرمتن) — Monospace گلیف فارسی ندارد
                                            .font(egui::FontSelection::Default)
                                            .interactive(false),
                                    );
                                });
                        });
                    });
                });
        });
    }

    fn top_panel(&mut self, root: &mut egui::Ui) {
        egui::Panel::top("top_bar").show(root, |ui| {
            ui.add_space(6.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(APP_NAME_FA)
                        .size(19.0)
                        .family(egui::FontFamily::Name("Vazirmatn-Bold".into())),
                );
                ui.separator();
                let (nb, nl) = (
                    self.project.bank_txns.len(),
                    self.project.ledger_entries.len(),
                );
                let status = if nb == 0 && nl == 0 {
                    "پروژه خالی — از «ورود داده» شروع کنید".to_string()
                } else {
                    format!(
                        "تراکنش بانکی: {} | ثبت دفتری: {} | نتیجه: {}",
                        crate::ui_kit::num(nb),
                        crate::ui_kit::num(nl),
                        if self.project.result.is_some() {
                            "دارد"
                        } else {
                            "ندارد"
                        }
                    )
                };
                ui.label(egui::RichText::new(status).weak());
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    let lbl = if self.dark {
                        "تم روشن ☀"
                    } else {
                        "تم تاریک 🌙"
                    };
                    if ui.button(lbl).clicked() {
                        self.dark = !self.dark;
                    }
                });
            });
            ui.add_space(4.0);
        });
    }

    fn side_panel_menu(&mut self, root: &mut egui::Ui) {
        egui::Panel::right("main_menu")
            .resizable(false)
            .exact_size(190.0)
            .show(root, |ui| {
                ui.add_space(8.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.heading("منوی اصلی");
                    ui.add_space(4.0);
                    ui.separator();
                    ui.add_space(4.0);
                    for s in Screen::MENU {
                        let selected = self.screen == s;
                        let resp = ui.add_sized(
                            [ui.available_width(), 30.0],
                            egui::Button::new(egui::RichText::new(s.label_fa()).size(15.0))
                                .selected(selected),
                        );
                        if resp.clicked() {
                            self.screen = s;
                        }
                        ui.add_space(2.0);
                    }
                });
            });
    }

    fn central_panel(&mut self, root: &mut egui::Ui) {
        egui::CentralPanel::default().show(root, |ui| {
            ui.with_layout(egui::Layout::top_down(egui::Align::RIGHT), |ui| {
                // چیدمان راست‌چینِ top_down در egui لبه چپِ -inf می‌دهد؛ بدون سقفِ عرض،
                // مقدار بی‌نهایت به Frame/Grid می‌رسد و در بیلد دیباگ NaN می‌شود.
                let clip = ui.clip_rect();
                let w = ui.available_width();
                let w = if w.is_finite() && w > 0.0 {
                    w
                } else {
                    clip.width()
                };
                ui.set_max_width(w);
                match self.screen {
                    Screen::Home => screens::home::show(self, ui),
                    Screen::Data => screens::data::show(self, ui),
                    Screen::Run => screens::run::show(self, ui),
                    Screen::Results => screens::results::show(self, ui),
                    Screen::Suggestions => screens::suggestions::show(self, ui),
                    Screen::Exports => screens::exports::show(self, ui),
                    Screen::Settings => screens::settings::show(self, ui),
                    Screen::About => screens::about::show(self, ui),
                }
            });
        });
    }
}

impl eframe::App for App {
    fn ui(&mut self, root: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = root.ctx().clone();
        let dt = ctx.input(|i| i.stable_dt);
        self.tick_toasts(dt);
        self.apply_theme(&ctx);
        self.handle_screenshot(&ctx);

        self.crash_banner(root);
        self.top_panel(root);
        self.side_panel_menu(root);

        // نوار پیام پایین (Toast / وضعیت)
        egui::Panel::bottom("status_bar").show(root, |ui| {
            ui.separator();
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let recent: Vec<(String, ToastKind)> = self
                    .toasts
                    .iter()
                    .rev()
                    .take(3)
                    .map(|t| (t.text.clone(), t.kind))
                    .collect();
                if recent.is_empty() {
                    ui.label(
                        egui::RichText::new("آماده — آخرین پیام‌ها اینجا نمایش داده می‌شوند.")
                            .weak()
                            .small(),
                    );
                }
                for (text, kind) in recent {
                    ui.label(
                        egui::RichText::new(format!("• {text}"))
                            .small()
                            .color(crate::ui_kit::toast_color(kind)),
                    );
                }
            });
            ui.add_space(2.0);
        });

        self.central_panel(root);
    }
}

// ---------------------------------------------------------------------------
// فونت و استایل
// ---------------------------------------------------------------------------

pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "Vazirmatn-Regular".to_owned(),
        std::sync::Arc::new(egui::FontData::from_static(VAZIR_REGULAR)),
    );
    fonts.font_data.insert(
        "Vazirmatn-Bold".to_owned(),
        std::sync::Arc::new(egui::FontData::from_static(VAZIR_BOLD)),
    );
    fonts.font_data.insert(
        "VazirmatnNum-Regular".to_owned(),
        std::sync::Arc::new(egui::FontData::from_static(VAZIR_NUM_REGULAR)),
    );
    fonts.font_data.insert(
        "VazirmatnNum-Bold".to_owned(),
        std::sync::Arc::new(egui::FontData::from_static(VAZIR_NUM_BOLD)),
    );
    fonts.families.insert(
        egui::FontFamily::Name(FAMILY_NUM_REGULAR.into()),
        vec![
            "VazirmatnNum-Regular".to_owned(),
            "Vazirmatn-Regular".to_owned(),
        ],
    );
    fonts.families.insert(
        egui::FontFamily::Name(FAMILY_NUM_BOLD.into()),
        vec!["VazirmatnNum-Bold".to_owned(), "Vazirmatn-Bold".to_owned()],
    );
    // خانواده اختصاصی «Vazirmatn» (معمولی + بولد)
    fonts.families.insert(
        egui::FontFamily::Name("Vazirmatn".into()),
        vec!["Vazirmatn-Regular".to_owned(), "Vazirmatn-Bold".to_owned()],
    );
    // خانواده بولد برای عناوین
    fonts.families.insert(
        egui::FontFamily::Name("Vazirmatn-Bold".into()),
        vec!["Vazirmatn-Bold".to_owned()],
    );
    // فونت اصلی رابط: وزیرمتن در اولویت، سپس فونت‌های پیش‌فرض به‌عنوان پشتیبان
    let prop = fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default();
    prop.insert(0, "Vazirmatn-Regular".to_owned());
    ctx.set_fonts(fonts);
}

fn tweak_styles(ctx: &egui::Context) {
    ctx.all_styles_mut(|style| {
        use egui::{FontId, TextStyle};
        let ts = &mut style.text_styles;
        ts.insert(TextStyle::Small, FontId::proportional(13.0));
        ts.insert(TextStyle::Body, FontId::proportional(15.0));
        ts.insert(TextStyle::Button, FontId::proportional(15.0));
        ts.insert(
            TextStyle::Heading,
            FontId::new(20.0, egui::FontFamily::Name("Vazirmatn-Bold".into())),
        );
        ts.insert(TextStyle::Monospace, FontId::monospace(14.0));
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.button_padding = egui::vec2(10.0, 5.0);
    });
}

// ---------------------------------------------------------------------------
// ذخیره اسکرین‌شات (PNG)
// ---------------------------------------------------------------------------

pub fn save_color_image_png(img: &egui::ColorImage, path: &std::path::Path) -> Result<(), String> {
    let (w, h) = (img.width(), img.height());
    if w == 0 || h == 0 {
        return Err("ابعاد تصویر صفر است".to_string());
    }
    let mut buf = Vec::with_capacity(img.pixels().len() * 4);
    for c in img.pixels() {
        buf.extend_from_slice(&c.to_srgba_unmultiplied());
    }
    let image = image::RgbaImage::from_raw(w as u32, h as u32, buf)
        .ok_or_else(|| "ساخت تصویر ناموفق بود".to_string())?;
    image
        .save(path)
        .map_err(|e| format!("ذخیره PNG ناموفق بود: {e}"))
}

// ---------------------------------------------------------------------------
// آزمون‌ها
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screen_default_is_home_and_menu_labels_are_persian() {
        assert_eq!(Screen::default(), Screen::Home);
        assert_eq!(Screen::MENU.len(), 7);
        for s in Screen::MENU {
            assert!(!s.label_fa().is_empty());
            assert!(s.label_fa().chars().any(char::is_alphabetic));
        }
        assert_eq!(Screen::Results.label_fa(), "نتایج مغایرت‌گیری");
        assert_eq!(ResultsTab::default(), ResultsTab::Matches);
    }

    #[test]
    fn money_helpers_produce_persian_digits() {
        // ۱۲۳۴۵۶۷ → ۱٬۲۳۴٬۵۶۷ (با جداکننده) + پسوند ریال
        let rial = crate::ui_kit::ial(1_234_567);
        assert!(rial.contains('۱') && rial.contains('۲'), "rial={rial}");
        assert!(rial.contains("ریال"), "rial={rial}");
        let n = crate::ui_kit::num(42);
        assert!(n.contains('۴'), "num={n}");
        let p = crate::ui_kit::pct(87.6);
        assert!(p.contains('٪'), "pct={p}");
    }

    #[test]
    fn project_config_roundtrip_via_save_load() {
        let mut p = Project::new("پروژه آزمون");
        p.config.date_window_fuzzy = 7;
        p.config.amount_tolerance = 1_500;
        p.config.aggregate_back_days = 30;
        let path = std::env::temp_dir().join(format!(
            "mghb_gui_test_{}_{}.json",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or_default()
        ));
        p.save_to(&path).expect("save_to must succeed");
        let loaded = Project::load_from(&path).expect("load_from must succeed");
        assert_eq!(loaded.name, "پروژه آزمون");
        assert_eq!(loaded.config.date_window_fuzzy, 7);
        assert_eq!(loaded.config.amount_tolerance, 1_500);
        assert_eq!(loaded.config.aggregate_back_days, 30);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn sample_dataset_runs_reconciliation_and_suggestions() {
        let ds = mghb_core::sample::dataset();
        assert!(!ds.bank.is_empty() && !ds.ledger.is_empty());
        let cfg = mghb_core::matching::MatchConfig::default();
        let res = mghb_core::matching::reconcile(&ds.bank, &ds.ledger, &cfg);
        assert!(!res.matches.is_empty(), "sample data must produce matches");
        let sug = mghb_core::suggest::suggest_entries(
            &res,
            &mghb_core::suggest::default_rules(),
            &ds.bank,
            &ds.ledger,
        );
        assert!(!sug.is_empty(), "sample data must produce suggestions");
    }

    #[test]
    fn app_name_constants_are_consistent() {
        assert_eq!(APP_NAME_FA, "مغایرت‌گیری هوشمند بانکی");
        assert!(!APP_NAME_EN.is_empty());
    }
}
