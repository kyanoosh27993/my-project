//! نقطه‌های ورود مشترک: دسکتاپ (ویندوز/لینوکس) و اندروید.
//!
//! اصل طراحی پس از رفع کرش‌ها:
//! - panic hook همیشه و خیلی زود نصب می‌شود (گزارش خطا به کاربر نمایش داده می‌شود).
//! - انتخاب رندرکننده (wgpu/glow) با «پرُب» قبل از ساخت event loop انجام می‌شود،
//!   چون fallback پس از ساخت event loop به خطای `RecreationAttempt` می‌خورد.
//! - هر خطای راه‌اندازی به‌صورت پیام واضح (و روی ویندوز با پنجرهٔ پیام) نمایش
//!   داده می‌شود و در فایل گزارش ثبت می‌گردد — هیچ خروج بی‌صدایی وجود ندارد.

use crate::app::App;
use crate::crash;
use eframe::egui;
use mghb_core::APP_NAME_FA;

fn make_opts(renderer: eframe::Renderer) -> eframe::NativeOptions {
    eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(APP_NAME_FA)
            .with_inner_size([1200.0, 800.0])
            .with_min_inner_size([900.0, 600.0]),
        renderer,
        ..Default::default()
    }
}

#[allow(clippy::needless_pass_by_value)]
fn run_app(
    native: eframe::NativeOptions,
    screenshot: Option<std::path::PathBuf>,
    demo: bool,
    demo_pdf: bool,
) -> eframe::Result<()> {
    eframe::run_native(
        APP_NAME_FA,
        native,
        Box::new(move |cc| {
            Ok(Box::new(App::new(
                cc,
                demo,
                demo_pdf,
                screenshot.clone(),
            )) as Box<dyn eframe::App>)
        }),
    )
}

// ---------------------------------------------------------------------------
// انتخاب رندرکننده با پرُب (بدون ساخت event loop)
// ---------------------------------------------------------------------------

/// اگر adapter گرافیکی برای wgpu پیدا شد true — این بررسی قبل از ساخت event
/// loop انجام می‌شود تا fallback امن باشد.
#[cfg(not(target_os = "android"))]
fn probe_wgpu() -> bool {
    // اجازهٔ override برای عیب‌یابی: MGHB_RENDERER=glow|wgpu
    match std::env::var("MGHB_RENDERER").as_deref() {
        Ok("glow") => return false,
        Ok("wgpu") => return true,
        _ => {}
    }
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let ok = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::LowPower,
        ..Default::default()
    }))
    .is_ok();
    if !ok {
        crash::push("پرُب wgpu: هیچ adapter گرافیکی پیدا نشد؛ رندرکنندهٔ glow انتخاب شد.");
    }
    ok
}

#[cfg(not(target_os = "android"))]
fn pick_renderer() -> eframe::Renderer {
    if probe_wgpu() {
        eframe::Renderer::Wgpu
    } else {
        eframe::Renderer::Glow
    }
}

// ---------------------------------------------------------------------------
// دسکتاپ
// ---------------------------------------------------------------------------

/// ورود دسکتاپ: پرُب رندرکننده + نمایش واضح هر خطا
#[cfg(not(target_os = "android"))]
pub fn run_desktop() -> eframe::Result<()> {
    // اول از همه: ثبت کرش‌ها — مسیر گزارش در پوشهٔ موقت سیستم
    crash::install_hook();
    crash::set_log_paths(vec![std::env::temp_dir().join(crash::CRASH_LOG_NAME)]);

    let mut screenshot: Option<std::path::PathBuf> = None;
    let mut demo = false;
    let mut demo_pdf = false;
    let args: Vec<String> = std::env::args().collect();
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--screenshot" => {
                screenshot = args.get(i + 1).map(std::path::PathBuf::from);
                i += 1;
            }
            "--demo" => demo = true,
            "--demo-pdf" => demo_pdf = true,
            other => eprintln!("آرگومان ناشناخته نادیده گرفته شد: {other}"),
        }
        i += 1;
    }

    // رندرکنندهٔ اول بر اساس پرُب انتخاب می‌شود (نه آزمون‌وخطا با event loop)
    let first = pick_renderer();
    match run_app(make_opts(first), screenshot.clone(), demo, demo_pdf) {
        Ok(()) => Ok(()),
        Err(first_err) => {
            crash::push(&format!(
                "رندرکنندهٔ اول ({first_err_renderer}) شکست خورد: {first_err}؛ تلاش با رندرکنندهٔ دوم …",
                first_err_renderer = if first == eframe::Renderer::Wgpu { "wgpu" } else { "glow" }
            ));
            let second = if first == eframe::Renderer::Wgpu {
                eframe::Renderer::Glow
            } else {
                eframe::Renderer::Wgpu
            };
            match run_app(make_opts(second), screenshot, demo, demo_pdf) {
                Ok(()) => Ok(()),
                Err(second_err) => {
                    let msg = format!(
                        "راه‌اندازی رابط گرافیکی ناموفق بود!\n\n\
                         رندرکنندهٔ ۱ ({}): {first_err}\n\
                         رندرکنندهٔ ۲ ({}): {second_err}\n\n\
                         راه‌حل‌های پیشنهادی:\n\
                         • درایور گرافیک را به‌روز کنید.\n\
                         • با متغیر محیطی MGHB_RENDERER=glow یا MGHB_RENDERER=wgpu رندرکننده را اجباری کنید.\n\n\
                         این خطا در فایل گزارش ذخیره شد؛ آن را برای پشتیبانی ارسال کنید.",
                        if first == eframe::Renderer::Wgpu { "wgpu" } else { "glow" },
                        if second == eframe::Renderer::Wgpu { "wgpu" } else { "glow" },
                    );
                    crash::push(&msg);
                    show_desktop_error(&msg);
                    Err(second_err)
                }
            }
        }
    }
}

/// نمایش پیام خطا به کاربر دسکتاپ: ویندوز → پنجرهٔ پیام؛ لینوکس/مک → stderr کافی است
#[cfg(not(target_os = "android"))]
fn show_desktop_error(msg: &str) {
    eprintln!("{msg}");
    #[cfg(target_os = "windows")]
    {
        let log_path = crash::primary_path()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| crash::CRASH_LOG_NAME.to_string());
        let _ = std::thread::scope(|s| {
            s.spawn(|| {
                rfd::MessageDialog::new()
                    .set_level(rfd::MessageLevel::Error)
                    .set_title("خطای راه‌اندازی — مغایرت‌گیری هوشمند بانکی")
                    .set_description(format!("{msg}\n\nمسیر فایل گزارش:\n{log_path}"))
                    .show();
            });
            std::thread::sleep(std::time::Duration::from_secs(5));
        });
    }
}

// ---------------------------------------------------------------------------
// اندروید
// ---------------------------------------------------------------------------

/// ورود اندروید: ثبت کرش در مسیرهای دادهٔ اپ + NativeOptions با AndroidApp
#[cfg(target_os = "android")]
pub fn run_android(app: android_activity::AndroidApp) {
    // اول از همه: مسیرهای گزارش — internal همیشه نوشتنی است؛
    // external (Android/data/…) از برنامهٔ «فایل‌ها»ی گوشی قابل کپی است.
    crash::install_hook();
    let mut log_paths = Vec::new();
    if let Some(p) = app.internal_data_path() {
        log_paths.push(p.join(crash::CRASH_LOG_NAME));
    }
    if let Some(p) = app.external_data_path() {
        log_paths.push(p.join(crash::CRASH_LOG_NAME));
    }
    if log_paths.is_empty() {
        // fallback: مسیر استاندارد دیتای اپ
        log_paths.push(
            std::path::PathBuf::from("/data/data/ir.kyanoosh.mghb/files").join(crash::CRASH_LOG_NAME),
        );
        let _ = std::fs::create_dir_all(log_paths[0].parent().unwrap());
    }
    crash::set_log_paths(log_paths);
    let sdk_ver = android_activity::AndroidApp::sdk_version();
    crash::push(&format!(
        "اجرای برنامه — نسخهٔ {} — اندروید SDK {}",
        env!("CARGO_PKG_VERSION"),
        sdk_ver
    ));

    let opts = eframe::NativeOptions {
        android_app: Some(app),
        ..make_opts(eframe::Renderer::Glow)
    };
    if let Err(err) = run_app(opts, None, false, false) {
        crash::push(&format!("خطای اجرای اندروید: {err}"));
        eprintln!("خطای اجرای اندروید: {err}");
    }
}
