//! وضعیت برنامه (v3): پروژه، صفحه‌ها، کارهای پس‌زمینه، پیام‌ها، تنظیمات، اسکرین‌شات.
//!
//! پوسته و صفحه‌ها در `shell.rs` و `pages/` هستند؛ این فایل فقط «وضعیت + خدمات» است:
//! افزودن فایل (اسکن در رشتهٔ کاری)، اجرای مغایرت‌گیری، ذخیره/بارگذاری پروژه، Toast،
//! نصب فونت‌ها و ذخیرهٔ اسکرین‌شات.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender};
use std::time::Instant;

use eframe::egui;
use mghb_core::project::Project;
use serde::{Deserialize, Serialize};

#[cfg(test)]
use mghb_core::APP_NAME_EN;
#[cfg(test)]
use mghb_core::APP_NAME_FA;

use crate::crash;
use crate::pages::review::ReviewState;
use mghb_core::scan;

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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Page {
    #[default]
    Dashboard,
    Review,
    Results,
    Exports,
    Settings,
}

impl Page {
    pub const ALL: [Page; 5] = [
        Page::Dashboard,
        Page::Review,
        Page::Results,
        Page::Exports,
        Page::Settings,
    ];

    pub fn label_fa(self) -> &'static str {
        match self {
            Page::Dashboard => "خانه",
            Page::Review => "فایل‌های اسکن‌شده",
            Page::Results => "نتایج مغایرت‌گیری",
            Page::Exports => "خروجی‌ها",
            Page::Settings => "تنظیمات",
        }
    }
    /// برچسب کوتاه برای نوار ناوبری گوشی (ستون‌های ۸۰pt؛ برچسب کامل روی هم می‌افت)
    pub fn short_label_fa(self) -> &'static str {
        match self {
            Page::Dashboard => "خانه",
            Page::Review => "اسکن‌شده‌ها",
            Page::Results => "مغایرت‌ها",
            Page::Exports => "خروجی",
            Page::Settings => "تنظیمات",
        }
    }
    pub fn icon(self) -> crate::icons::Icon {
        use crate::icons::Icon;
        match self {
            Page::Dashboard => Icon::Home,
            Page::Review => Icon::Review,
            Page::Results => Icon::Results,
            Page::Exports => Icon::Export,
            Page::Settings => Icon::Settings,
        }
    }
}

// ---------------------------------------------------------------------------
// تنظیمات (ذخیره‌شده با eframe persistence)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ThemeMode {
    #[default]
    System,
    Light,
    Dark,
}

impl ThemeMode {
    pub fn label_fa(self) -> &'static str {
        match self {
            ThemeMode::System => "سیستم",
            ThemeMode::Light => "روشن",
            ThemeMode::Dark => "تیره",
        }
    }
}

/// پله‌های بزرگ‌نمایی
pub const ZOOM_STEPS: [f32; 5] = [0.85, 1.0, 1.15, 1.3, 1.5];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    #[serde(default)]
    pub theme: ThemeMode,
    /// اندیس در ZOOM_STEPS
    #[serde(default = "zoom_default")]
    pub zoom: u8,
    /// کاهش حرکت (آورورا ثابت، بدون بزرگ‌شدن داک)
    #[serde(default)]
    pub reduced_motion: bool,
    /// آخرین پوشهٔ گفت‌وگو (دسکتاپ)
    #[serde(default)]
    pub last_dir: String,
}

fn zoom_default() -> u8 {
    1
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            theme: ThemeMode::System,
            zoom: 1,
            reduced_motion: false,
            last_dir: String::new(),
        }
    }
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
// کارهای پس‌زمینه
// ---------------------------------------------------------------------------

/// نتیجهٔ یک کار پس‌زمینه (از رشتهٔ کاری به UI)
pub enum JobMsg {
    /// اسکن یک فایل تمام شد
    Scanned {
        kind: mghb_core::scan::SourceKind,
        name: String,
        result: Result<mghb_core::scan::ScannedFile, String>,
    },
    /// خروجی ساخته شد
    Exported {
        path: PathBuf,
        result: Result<usize, String>,
    },
    /// اسکن دوبارهٔ یک فایل با Overrideهای جدید
    Rescanned {
        idx: usize,
        result: Result<mghb_core::scan::ScannedFile, String>,
    },
    /// بارگذاری پروژه (ذخیره فقط پیام می‌دهد)
    Project {
        path: PathBuf,
        result: Result<Option<Project>, String>,
    },
    /// فقط بیدارکردن حلقهٔ رندر (اندروید: تغییر inset پنجره از رشتهٔ UI جاوا)
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    Wake,
}

pub struct Jobs {
    tx: Sender<JobMsg>,
    pub rx: Receiver<JobMsg>,
    /// تعداد کارهای در جریان
    pub pending: Vec<(String, Instant)>,
}

impl Default for Jobs {
    fn default() -> Self {
        let (tx, rx) = std::sync::mpsc::channel();
        // اندروید: SAF نتیجه را از رشتهٔ کاری با همین کانال به UI می‌فرستد
        #[cfg(target_os = "android")]
        crate::android::set_sender(tx.clone());
        Jobs {
            tx,
            rx,
            pending: Vec::new(),
        }
    }
}

// «یک TextEdit همین فریم فوکوس داشت» — برای نمایش/پنهان‌کردن صفحه‌کلید اندروید
#[cfg(target_os = "android")]
thread_local! {
    static TEXT_FOCUSED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// ثبت فوکوس یک TextEdit (از ویجت‌های متنی صدا زده می‌شود؛ فقط اندروید اثر دارد)
#[cfg(target_os = "android")]
pub fn note_text_focus(has_focus: bool) {
    TEXT_FOCUSED.with(|c| c.set(c.get() || has_focus));
}

#[cfg(not(target_os = "android"))]
pub fn note_text_focus(_has_focus: bool) {}

// ---------------------------------------------------------------------------
// وضعیت اسکرین‌شات
// ---------------------------------------------------------------------------

pub struct ShotState {
    pub started: Instant,
    pub requested: bool,
    pub path: PathBuf,
    /// صفحه/حالت درخواستی (برای اسکرین‌شات‌های تأیید در CI)
    pub scene: Option<Scene>,
}

/// صحنه‌های قابل اسکرین‌شات (CI): `--scene dashboard|review|results|exports|settings|about`
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scene {
    Dashboard,
    Review,
    Results,
    Exports,
    Settings,
}

impl Scene {
    pub fn parse(s: &str) -> Option<Scene> {
        Some(match s {
            "dashboard" | "home" => Scene::Dashboard,
            "review" => Scene::Review,
            "results" => Scene::Results,
            "exports" => Scene::Exports,
            "settings" => Scene::Settings,
            _ => return None,
        })
    }
}

// ---------------------------------------------------------------------------
// برنامه
// ---------------------------------------------------------------------------

pub struct App {
    pub project: Project,
    pub page: Page,
    pub settings: Settings,
    pub toasts: Vec<Toast>,
    pub bg: crate::aurora::Background,

    /// مسیر فایل پروژه (خالی = ذخیره نشده)
    pub project_path: Option<PathBuf>,
    /// رشتهٔ در حال اجرا روی صفحه‌ها (اجرا/ذخیره)
    pub running: bool,
    pub jobs: Jobs,

    pub review: ReviewState,
    pub results_tab: usize,
    pub exports_paths: crate::pages::exports::ExportPaths,
    pub show_about: bool,
    /// کلید بازگشت اندروید (در raw_input_hook ثبت؛ در ui_frame مصرف)
    pub back_requested: bool,
    /// نام رندرکنندهٔ فعال (wgpu/glow) برای گزارش FRAME_OK
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    pub renderer_name: &'static str,
    /// اولین فریم ترسیم شد؟ (اندروید: سیگنال «رندر واقعی» برای آزمون CI)
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    pub frame_logged: bool,

    pub shot: Option<ShotState>,
    pub demo: bool,

    /// گزارش کرش اجرای قبلی (از فایل لاگ) — در بالای صفحه نمایش داده می‌شود
    pub prev_crash: Option<String>,
    pub crash_banner_hidden: bool,
}

impl App {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        demo: bool,
        screenshot: Option<std::path::PathBuf>,
        scene: Option<Scene>,
    ) -> Self {
        install_fonts(&cc.egui_ctx);
        let mut app = Self {
            project: Project::new("پروژه بدون نام"),
            page: Page::Dashboard,
            settings: crate::pages::settings::load_settings(cc),
            toasts: Vec::new(),
            bg: crate::aurora::Background::default(),
            project_path: None,
            running: false,
            jobs: Jobs::default(),
            review: ReviewState::default(),
            results_tab: 0,
            exports_paths: Default::default(),
            show_about: false,
            back_requested: false,
            renderer_name: if cc.wgpu_render_state.is_some() {
                "wgpu"
            } else {
                "glow"
            },
            frame_logged: false,
            shot: screenshot.map(|path| ShotState {
                started: Instant::now(),
                requested: false,
                path,
                scene,
            }),
            demo,
            prev_crash: crash::load_previous(),
            crash_banner_hidden: false,
        };
        app.bg.motion = if app.settings.reduced_motion {
            crate::aurora::Motion::Reduced
        } else {
            crate::aurora::Motion::Full
        };
        if demo {
            app.load_sample();
        }
        if let Some(s) = scene {
            app.page = match s {
                Scene::Dashboard => Page::Dashboard,
                Scene::Review => Page::Review,
                Scene::Results => {
                    app.page = Page::Results;
                    Page::Results
                }
                Scene::Exports => Page::Exports,
                Scene::Settings => Page::Settings,
            };
            if s == Scene::Review {
                app.load_review_sample();
            }
            if s == Scene::Results {
                app.load_sample();
            }
        }
        app
    }

    /// بارگذاری داده نمونه به‌صورت دو فایل اسکن‌شده (همان مسیر فایل واقعی کاربر)
    pub fn load_sample(&mut self) {
        let ds = mghb_core::sample::dataset();
        let bank_csv = mghb_core::sample::bank_csv(&ds.bank);
        let ledger_csv = mghb_core::sample::ledger_csv(&ds.ledger);
        let mut ok = 0;
        if let Ok(f) = mghb_core::scan::scan_bytes(
            mghb_core::scan::SourceKind::Bank,
            bank_csv.as_bytes(),
            "گردش حساب نمونه.csv",
        ) {
            self.project.scanned.push(f);
            ok += 1;
        }
        if let Ok(f) = mghb_core::scan::scan_bytes(
            mghb_core::scan::SourceKind::Ledger,
            ledger_csv.as_bytes(),
            "دفتر روزنامه نمونه.csv",
        ) {
            self.project.scanned.push(f);
            ok += 1;
        }
        self.project.sync_from_scanned();
        self.run_reconciliation();
        self.review.selected = self.project.scanned.len().checked_sub(1);
        if ok == 0 {
            self.push_toast("ساخت دادهٔ نمونه ممکن نشد.", ToastKind::Error);
        }
    }

    /// نمونهٔ «بازبینی» با خرابی‌های واقعی (تاریخ خراب، مبلغ معکوس، بدون مبلغ) برای اسکرین‌شات/آزمون
    pub fn load_review_sample(&mut self) {
        let csv = "تاریخ,شرح,واریز,برداشت,مانده\n\
                   ۱۴۰۳/۰۵/۱۲,واریز کارتخوان ۱۲۳۴۵۶,۵٬۰۰۰٬۰۰۰,,۵٬۰۰۰٬۰۰۰\n\
                   ۱۴۰۳-05-13,برداشت چک ۴۲۱,,۴.000.000,۱٬۰۰۰٬۰۰۰\n\
                   ۱۴۰۴/۱۲/۳۰,اسفند غیرکبیسه,۱۰۰۰,,۱٬۰۰۱٬۰۰۰\n\
                   ۱۴۰۳/۱۳/۴۵,تاریخ خراب,۵۰۰,,۱٬۰۰۱٬۵۰۰\n\
                   ۱۴۰۳/۰۵/۱۵,معکوس,000.000.5,,۶٬۰۰۱٬۵۰۰\n\
                   ۱۴۰۳/۰۵/۱۶,بدون مبلغ,,,\n\
                   ۱۴۰۳/۰۵/۱۷,خالی نیست,۲۰۰,,۶٬۰۰۱٬۷۰۰\n\
                   ۱۴۰۳/۰۵/۱۸,شارژ آنلاین,۲٬۵۰۰٬۰۰۰,,۸٬۵۰۱٬۷۰۰\n\
                   ۱۴۰۳/۰۵/۱۹,انتقال به حساب دیگر,,۱٬۲۰۰٬۰۰۰,۷٬۳۰۱٬۷۰۰\n\
                   ۱۴۰۳/۰۵/۲۰,خرید تجهیزات,,۸۵۰٬۰۰۰,۶٬۴۵۱٬۷۰۰\n\
                   \n";
        if let Ok(f) = mghb_core::scan::scan_bytes(
            mghb_core::scan::SourceKind::Bank,
            csv.as_bytes(),
            "گردش-بانک-مهر.csv",
        ) {
            self.project.scanned.push(f);
            self.project.sync_from_scanned();
            self.review.selected = Some(self.project.scanned.len() - 1);
        }
    }

    /// افزودن فایل از مسیر: خواندن بایت‌ها و اسکن در رشتهٔ کاری
    pub fn scan_file(
        &mut self,
        kind: mghb_core::scan::SourceKind,
        path: &Path,
        ctx: &egui::Context,
    ) {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| path.display().to_string());
        match std::fs::read(path) {
            Ok(bytes) => self.scan_bytes_async(kind, bytes, name, ctx),
            Err(e) => self.push_toast(format!("خواندن فایل ممکن نشد: {e}"), ToastKind::Error),
        }
    }

    /// اسکن بایت‌های یک فایل در رشتهٔ کاری (بدون انجماد UI)
    pub fn scan_bytes_async(
        &mut self,
        kind: mghb_core::scan::SourceKind,
        bytes: Vec<u8>,
        name: String,
        ctx: &egui::Context,
    ) {
        let tx = self.jobs.tx.clone();
        let ctx2 = ctx.clone();
        self.jobs
            .pending
            .push((format!("اسکن {name}"), Instant::now()));
        std::thread::spawn(move || {
            let result = mghb_core::scan::scan_bytes(kind, bytes.as_slice(), &name)
                .map_err(|e| e.to_string());
            let _ = tx.send(JobMsg::Scanned { kind, name, result });
            ctx2.request_repaint();
        });
        ctx.request_repaint_after(std::time::Duration::from_millis(50));
    }

    /// دریافت نتایج کارها (هر فریم)
    pub fn poll_jobs(&mut self, ctx: &egui::Context) {
        while let Ok(msg) = self.jobs.rx.try_recv() {
            if matches!(msg, JobMsg::Wake) {
                ctx.request_repaint();
                continue;
            }
            self.jobs.pending.pop();
            match msg {
                JobMsg::Scanned { kind, name, result } => match result {
                    Ok(file) => {
                        let rows = file.rows.len();
                        let red = file.totals.red_rows;
                        let amber = file.totals.amber_rows;
                        self.project.scanned.push(file);
                        self.project.sync_from_scanned();
                        self.review.selected = Some(self.project.scanned.len() - 1);
                        self.page = Page::Review;
                        self.run_reconciliation();
                        self.push_toast(
                            format!(
                                "{} اسکن شد: {} ردیف، {} قرمز، {} کهربا",
                                kind.label_fa(),
                                crate::widgets::fmt_num(rows as i64),
                                crate::widgets::fmt_num(red as i64),
                                crate::widgets::fmt_num(amber as i64)
                            ),
                            ToastKind::Success,
                        );
                    }
                    Err(e) => {
                        self.push_toast(format!("اسکن {name} ممکن نشد: {e}"), ToastKind::Error)
                    }
                },
                JobMsg::Rescanned { idx, result } => match result {
                    Ok(mut nf) => {
                        if let Some(old) = self.project.scanned.get(idx) {
                            nf.bytes = old.bytes.clone();
                        }
                        if self.project.scanned.len() > idx {
                            self.project.scanned[idx] = nf;
                            self.project.sync_from_scanned();
                            self.review.table.selected = None;
                            self.run_reconciliation();
                            self.push_toast(
                                "فایل با نقش‌های جدید دوباره اسکن شد.",
                                ToastKind::Success,
                            );
                        }
                    }
                    Err(e) => {
                        self.push_toast(format!("اسکن دوباره ممکن نشد: {e}"), ToastKind::Error)
                    }
                },
                JobMsg::Exported { path, result } => match result {
                    Ok(n) => self.push_toast(
                        format!(
                            "خروجی ذخیره شد ({} ردیف): {}",
                            crate::widgets::fmt_num(n as i64),
                            path.display()
                        ),
                        ToastKind::Success,
                    ),
                    Err(e) => self.push_toast(format!("خطای خروجی: {e}"), ToastKind::Error),
                },
                JobMsg::Project { path, result } => match result {
                    Ok(Some(p)) => {
                        self.project = p;
                        self.project.sync_from_scanned();
                        self.review.selected = self.project.scanned.len().checked_sub(1);
                        self.run_reconciliation();
                        self.push_toast(
                            format!("پروژه بارگذاری شد: {}", path.display()),
                            ToastKind::Success,
                        );
                    }
                    Ok(None) => self.push_toast(
                        format!("پروژه ذخیره شد: {}", path.display()),
                        ToastKind::Success,
                    ),
                    Err(e) => self.push_toast(format!("خطای فایل پروژه: {e}"), ToastKind::Error),
                },
                JobMsg::Wake => {}
            }
        }
        if !self.jobs.pending.is_empty() {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
        self.running = !self.jobs.pending.is_empty();
    }

    /// اعمال ویرایش روی فایل انتخاب‌شده (سپس همگام‌سازی تراکنش‌ها)
    pub fn apply_edit(
        &mut self,
        file_idx: usize,
        edit: mghb_core::scan::Edit,
    ) -> Result<(), String> {
        let Some(f) = self.project.scanned.get_mut(file_idx) else {
            return Err("فایلی انتخاب نشده".into());
        };
        mghb_core::scan::apply_edits(f, &[edit])?;
        self.project.sync_from_scanned();
        Ok(())
    }

    /// اسکن دوبارهٔ یک فایل با Overrideهای فعلی (پس از تغییر نقش ستون‌ها) در رشتهٔ کاری
    pub fn rescan_file_async(&mut self, file_idx: usize, ctx: &egui::Context) {
        let Some(f) = self.project.scanned.get(file_idx) else {
            return;
        };
        let Ok(mut snapshot) = scan::rescan_snapshot(f) else {
            self.push_toast(
                "بایت‌های منبع در حافظه نیستند؛ فایل را دوباره وارد کنید.",
                ToastKind::Error,
            );
            return;
        };
        snapshot.overrides = f.overrides.clone();
        self.spawn_job(
            ctx,
            format!("اسکن دوباره {}", f.file_name),
            move || crate::app::JobMsg::Rescanned {
                idx: file_idx,
                result: mghb_core::scan::scan_bytes_with(
                    snapshot.kind,
                    &snapshot.bytes,
                    &snapshot.file_name,
                    &snapshot.overrides,
                    &[],
                )
                .map_err(|e| e.to_string()),
            },
        );
    }

    /// اجرای موتور تطبیق + سند پیشنهادی روی داده فعلی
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

    /// ذخیرهٔ پروژه (در رشتهٔ کاری)
    pub fn save_project(&mut self, path: PathBuf, ctx: &egui::Context) {
        let json = match serde_json::to_string_pretty(&self.project) {
            Ok(j) => j,
            Err(e) => {
                self.push_toast(format!("ساخت فایل پروژه ممکن نشد: {e}"), ToastKind::Error);
                return;
            }
        };
        self.project_path = Some(path.clone());
        let tx = self.jobs.tx.clone();
        let ctx2 = ctx.clone();
        self.jobs
            .pending
            .push((format!("ذخیره {}", path.display()), Instant::now()));
        std::thread::spawn(move || {
            let r = std::fs::write(&path, json).map_err(|e| e.to_string());
            let _ = tx.send(JobMsg::Project {
                path: path.clone(),
                result: r.map(|_| None),
            });
            ctx2.request_repaint();
        });
    }

    /// بارگذاری پروژه (در رشتهٔ کاری)
    pub fn load_project(&mut self, path: PathBuf, ctx: &egui::Context) {
        let tx = self.jobs.tx.clone();
        let ctx2 = ctx.clone();
        self.jobs
            .pending
            .push((format!("بارگذاری {}", path.display()), Instant::now()));
        std::thread::spawn(move || {
            let r = Project::load_from(&path).map(Some);
            let _ = tx.send(JobMsg::Project { path, result: r });
            ctx2.request_repaint();
        });
    }

    /// اجرای یک کار پس‌زمینه و دریافت نتیجه در poll_jobs
    pub fn spawn_job(
        &mut self,
        ctx: &egui::Context,
        label: String,
        job: impl FnOnce() -> JobMsg + Send + 'static,
    ) {
        let tx = self.jobs.tx.clone();
        let ctx2 = ctx.clone();
        self.jobs.pending.push((label, Instant::now()));
        std::thread::spawn(move || {
            let msg = job();
            let _ = tx.send(msg);
            ctx2.request_repaint();
        });
        ctx.request_repaint_after(std::time::Duration::from_millis(50));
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
        if self.toasts.len() > 4 {
            let overflow = self.toasts.len() - 4;
            self.toasts.drain(0..overflow);
        }
    }

    fn tick_toasts(&mut self, dt: f32) {
        for t in &mut self.toasts {
            t.age += dt;
        }
        // خطا ماندگار تا بسته شود؛ بقیه ۶ ثانیه
        self.toasts
            .retain(|t| t.kind == ToastKind::Error || t.age < 6.0);
    }

    fn apply_theme_and_zoom(&mut self, ctx: &egui::Context) {
        // تم: هر فریم تنظیم می‌شود (ارزان؛ فقط ترجیح را در حافظه می‌گذارد)
        let pref = match self.settings.theme {
            ThemeMode::System => egui::ThemePreference::System,
            ThemeMode::Light => egui::ThemePreference::Light,
            ThemeMode::Dark => egui::ThemePreference::Dark,
        };
        ctx.set_theme(pref);
        let zoom = ZOOM_STEPS[(self.settings.zoom as usize).min(ZOOM_STEPS.len() - 1)];
        if (ctx.zoom_factor() - zoom).abs() > 0.001 {
            ctx.set_zoom_factor(zoom);
        }
    }

    /// توکن‌های فریم: تم فعلی + نقطهٔ شکست
    pub fn tokens(&self, ctx: &egui::Context) -> crate::theme::Tokens {
        let bp = crate::shell::Breakpoint::of_width(ctx.content_rect().width());
        crate::theme::Tokens::new(
            ctx.theme() == egui::Theme::Dark,
            bp == crate::shell::Breakpoint::Phone,
        )
    }

    fn handle_screenshot(&mut self, ctx: &egui::Context) {
        let Some(shot) = &mut self.shot else { return };
        if shot.requested {
            return;
        }
        let elapsed = shot.started.elapsed().as_secs_f32();
        if elapsed
            >= (if self.jobs.pending.is_empty() {
                1.5
            } else {
                6.0
            })
        {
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
    // بنر گزارش خطای اجرای قبلی (عیب‌یابی)
    // -----------------------------------------------------------------------
    pub fn crash_banner(&mut self, ui: &mut egui::Ui) {
        if self.crash_banner_hidden {
            return;
        }
        let Some(report) = self.prev_crash.clone() else {
            return;
        };
        let t = crate::widgets::tokens(ui.ctx());
        let mut shown = report.clone();
        let h = 96.0;
        crate::widgets::row(ui, h, |ui| {
            let p = ui.painter().clone();
            // پس‌زمینه از max_rect ردیف (بدون تخصیص) — widgets بعدی در همان ردیف جای می‌گیرند
            let rect = ui.max_rect();
            p.rect_filled(rect, t.r_card(), crate::theme::with_alpha(t.bad, 0.22));
            p.rect_stroke(
                rect,
                t.r_card(),
                egui::Stroke::new(1.0, crate::theme::with_alpha(t.bad, 0.6)),
                egui::StrokeKind::Middle,
            );
            ui.add_space(8.0);
            crate::widgets::label_b(ui, "گزارش خطای اجرای قبلی برنامه", t.type_.body, t.bad);
            if crate::widgets::button(
                ui,
                "کپی گزارش",
                Some(crate::icons::Icon::Copy),
                crate::widgets::Btn::Secondary,
            )
            .clicked()
            {
                ui.ctx().copy_text(report.clone());
                self.push_toast(
                    "گزارش خطا کپی شد — آن را برای پشتیبانی بفرستید.",
                    ToastKind::Success,
                );
            }
            if crate::widgets::button(
                ui,
                "پاک‌کردن گزارش",
                Some(crate::icons::Icon::Trash),
                crate::widgets::Btn::Secondary,
            )
            .clicked()
            {
                crash::clear_files();
                self.prev_crash = None;
                self.push_toast("گزارش خطا پاک شد.", ToastKind::Info);
            }
            if crate::widgets::icon_button(ui, crate::icons::Icon::Close, "بستن").clicked() {
                self.crash_banner_hidden = true;
            }
            // در ردیف RTL فقط با allocate_exact_size جای می‌گیریم (cursor().min.x برابر −∞ است!)
            let (r, _) = ui.allocate_exact_size(
                egui::vec2(ui.available_width().max(80.0), h - 8.0),
                egui::Sense::hover(),
            );
            let mut child = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(r)
                    .layout(egui::Layout::top_down(egui::Align::Min)),
            );
            child.set_clip_rect(r);
            let _ = child.add(
                egui::TextEdit::multiline(&mut shown)
                    .desired_rows(3)
                    .desired_width(r.width())
                    .font(egui::FontSelection::Default)
                    .interactive(false),
            );
            // متن گزارش با موتور RTL (TextEdit ارقام تاریخ را برعکس می‌کند) در یک ناحیهٔ اسکرول
            let (r, _) = ui.allocate_exact_size(
                egui::vec2(ui.available_width().max(80.0), h - 8.0),
                egui::Sense::hover(),
            );
            let mut child = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(r)
                    .layout(egui::Layout::top_down(egui::Align::Min)),
            );
            child.set_clip_rect(r.intersect(ui.clip_rect()));
            let lines: Vec<String> = report.lines().take(40).map(|l| l.to_string()).collect();
            egui::ScrollArea::vertical()
                .id_salt(egui::Id::unique("crash-report"))
                .auto_shrink([false, false])
                .show(&mut child, |ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    for l in lines {
                        crate::widgets::label_s(ui, &l, t.type_.small, t.text2);
                    }
                });
        });
    }

    pub fn ui_frame(&mut self, root: &mut egui::Ui) {
        let ctx = root.ctx().clone();
        let dt = ctx.input(|i| i.stable_dt);
        self.tick_toasts(dt);
        #[cfg(target_os = "android")]
        self.handle_back(&ctx);
        // اندروید: صفحه‌کلید نرم‌افزاری فقط وقتی یک فیلد متنی (TextEdit) فوکوس دارد
        #[cfg(target_os = "android")]
        {
            let focused = TEXT_FOCUSED.with(|c| c.get());
            TEXT_FOCUSED.with(|c| c.set(false));
            crate::android::ime::set_visible(focused);
        }
        self.poll_jobs(&ctx);
        self.apply_theme_and_zoom(&ctx);
        self.handle_screenshot(&ctx);
        // اندروید: اکتیویتی در حال destroy → حلقه را ببند (رشتهٔ native باید بایستد؛ وگرنه ANR)
        #[cfg(target_os = "android")]
        if crate::android::destroyed() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        let t = self.tokens(&ctx);
        crate::widgets::set_tokens(&ctx, t);
        t.apply(&ctx);
        if !ctx.input(|i| i.pointer.any_down()) && ctx.input(|i| i.pointer.latest_pos()).is_some() {
            self.bg.last_interaction = Instant::now();
        }
        let screen = ctx.content_rect();
        self.bg.paint(&ctx, t, screen);
        crate::shell::show(self, root);
        crate::widgets::toasts(&ctx, &mut self.toasts);
        // اندروید: گواه رندر واقعی (eframe با android_app گم‌شده پنجره نمی‌ساخت ولی پروسه
        // زنده می‌ماند → آزمون CI FRAME_OK را الزام می‌کند)
        #[cfg(target_os = "android")]
        if !self.frame_logged {
            self.frame_logged = true;
            let sz = ctx.content_rect().size();
            crash::push(format!(
                "FRAME_OK renderer={} {}x{} ppp={:.2} mobile={}",
                self.renderer_name,
                sz.x as i32,
                sz.y as i32,
                ctx.pixels_per_point(),
                t.mobile
            ));
        }
        self.bg.request_repaint(&ctx, t.mobile);
        if self.show_about {
            crate::pages::settings::about_modal(self, &ctx);
        }
    }
}

impl App {
    /// کلید بازگشت اندروید: برگه/مودال باز → بستن؛ صفحه ≠ خانه → خانه؛ خانه → خروج
    #[cfg(target_os = "android")]
    fn handle_back(&mut self, ctx: &egui::Context) {
        if !self.back_requested {
            return;
        }
        self.back_requested = false;
        crate::crash::push("Back → ناوبری داخل برنامه");
        if self.show_about {
            self.show_about = false;
            return;
        }
        if self.review.sheet || self.review.banner_sheet {
            self.review.sheet = false;
            self.review.banner_sheet = false;
            return;
        }
        if self.review.num.is_some() || self.review.text.is_some() {
            self.review.num = None;
            self.review.text = None;
            return;
        }
        if self.page != Page::Dashboard {
            self.page = Page::Dashboard;
            return;
        }
        crate::android::finish_app();
        let _ = ctx;
    }
}

impl eframe::App for App {
    fn ui(&mut self, root: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.ui_frame(root);
    }

    /// پیش از هر فریم: رویدادهای IME اندروید و کلید بازگشت به egui تزریق می‌شوند
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        #[cfg(target_os = "android")]
        {
            use crate::android::ime;
            let mut repaint = false;
            for ev in ime::take() {
                repaint = true;
                match ev {
                    ime::ImeEvent::Back => {
                        self.back_requested = true;
                    }
                    ime::ImeEvent::Text(t) => raw.events.push(egui::Event::Text(t)),
                    ime::ImeEvent::Enter => raw.events.push(egui::Event::Key {
                        key: egui::Key::Enter,
                        physical_key: Some(egui::Key::Enter),
                        pressed: true,
                        repeat: false,
                        modifiers: egui::Modifiers::NONE,
                    }),
                    ime::ImeEvent::Delete { before, after } => {
                        let key = if before > 0 {
                            egui::Key::Backspace
                        } else {
                            egui::Key::Delete
                        };
                        for _ in 0..before.max(after) {
                            raw.events.push(egui::Event::Key {
                                key,
                                physical_key: Some(key),
                                pressed: true,
                                repeat: false,
                                modifiers: egui::Modifiers::NONE,
                            });
                            raw.events.push(egui::Event::Key {
                                key,
                                physical_key: Some(key),
                                pressed: false,
                                repeat: false,
                                modifiers: egui::Modifiers::NONE,
                            });
                        }
                    }
                }
            }
            // insetهای پنجره (پیکسل): بالا = نوار وضعیت، پایین = صفحه‌کلید/ناوبری →
            // مستطیل محتوای برنامه کوچک می‌شود تا کروم زیر نوار سیستم نرود
            let top_px = ime::top_inset();
            let bottom_px = ime::inset();
            if top_px > 0.0 || bottom_px > 0.0 {
                let ppp = raw
                    .viewports
                    .get(&egui::ViewportId::ROOT)
                    .and_then(|v| v.native_pixels_per_point)
                    .unwrap_or(1.0)
                    .max(0.5);
                // پیکسل فیزیکی → نقطهٔ منطقی
                let top = (top_px / ppp).round();
                let bottom = (bottom_px / ppp).round();
                if let Some(vp) = raw.viewports.get_mut(&egui::ViewportId::ROOT) {
                    if let Some(r) = vp.outer_rect {
                        if r.is_finite() {
                            let mut r2 = r;
                            r2.min.y = (r2.min.y + top).min(r2.max.y - 200.0);
                            r2.max.y = (r2.max.y - bottom).max(r2.min.y + 200.0);
                            vp.outer_rect = Some(r2);
                        }
                    }
                }
                // مستطیل صفحه‌ای که egui می‌بیند هم کوچک شود
                if let Some(mut r) = raw.screen_rect {
                    if r.is_finite() {
                        r.min.y = (r.min.y + top).min(r.max.y - 200.0);
                        r.max.y = (r.max.y - bottom).max(r.min.y + 200.0);
                        raw.screen_rect = Some(r);
                    }
                }
            }
            if repaint {
                ctx.request_repaint();
            }
            // کلید بازگشت: popup/برگه باز → ببند؛ صفحه ≠ خانه → خانه؛ خانه → خروج
            raw.events.retain(|e| {
                if let egui::Event::Key {
                    key: egui::Key::BrowserBack,
                    pressed: true,
                    ..
                } = e
                {
                    self.back_requested = true;
                    false
                } else {
                    true
                }
            });
        }
        #[cfg(not(target_os = "android"))]
        let _ = (ctx, raw);
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        crate::pages::settings::save_settings(storage, &self.settings);
    }

    fn auto_save_interval(&self) -> std::time::Duration {
        std::time::Duration::from_secs(10)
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
    fn pages_have_persian_labels_and_icons() {
        assert_eq!(Page::default(), Page::Dashboard);
        assert_eq!(Page::ALL.len(), 5);
        for p in Page::ALL {
            assert!(!p.label_fa().is_empty());
            assert!(p.label_fa().chars().any(char::is_alphabetic));
        }
        assert_eq!(Page::Review.label_fa(), "فایل‌های اسکن‌شده");
    }

    #[test]
    fn settings_default_and_scene_parse() {
        let s = Settings::default();
        assert_eq!(s.theme, ThemeMode::System);
        assert_eq!(ZOOM_STEPS[s.zoom as usize], 1.0);
        assert_eq!(Scene::parse("review"), Some(Scene::Review));
        assert_eq!(Scene::parse("nope"), None);
        let json = serde_json::to_string(&ThemeMode::Dark).unwrap();
        assert!(json.contains("Dark"));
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
