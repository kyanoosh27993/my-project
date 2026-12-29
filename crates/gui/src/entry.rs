//! نقطه‌های ورود مشترک: دسکتاپ (ویندوز/لینوکس) و اندروید.
//!
//! اصل طراحی:
//! - panic hook همیشه و خیلی زود نصب می‌شود (گزارش خطا به کاربر نمایش داده می‌شود).
//! - رندرکنندهٔ پیش‌فرض wgpu با backendهای DX12|VULKAN|GL و ترجیح LowPower (اجماع کارشناسان:
//!   در نشست RDP/بدون GPU فقط DX12→WARP کار می‌کند و OpenGL فقط ۱.1 است؛ glow شکست می‌خورد).
//!   بدون «پرُب» (ساخت Instance دوم کُند و روی درایور باگ‌دار شکننده بود)؛ ترتیب تلاش:
//!   wgpu → glow → پیام خطا. Override: `MGHB_RENDERER=glow|wgpu`.
//! - هر خطای راه‌اندازی به‌صورت پیام واضح (و روی ویندوز با پنجرهٔ پیام) نمایش
//!   داده می‌شود و در فایل گزارش ثبت می‌گردد — هیچ خروج بی‌صدایی وجود ندارد.

use crate::crash;
use eframe::egui;
use mghb_core::APP_NAME_FA;

/// ساخت NativeOptions: wgpu با backendهای ویندوز/لینوکس/اندروید و LowPower، حداقل ۷۲۰×۴۸۰
fn make_opts(renderer: eframe::Renderer) -> eframe::NativeOptions {
    use eframe::{egui_wgpu, wgpu};
    // backendهای DX12|VULKAN|GL + ترجیح LowPower (پیش‌فرض egui HighPerformance است)
    let mut setup = egui_wgpu::WgpuSetupCreateNew::without_display_handle();
    setup.instance_descriptor.backends =
        wgpu::Backends::DX12 | wgpu::Backends::VULKAN | wgpu::Backends::GL;
    setup.power_preference = wgpu::PowerPreference::LowPower;
    let wgpu_options = egui_wgpu::WgpuConfiguration {
        wgpu_setup: egui_wgpu::WgpuSetup::CreateNew(setup),
        ..Default::default()
    };
    eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(APP_NAME_FA)
            .with_inner_size([1200.0, 800.0])
            .with_min_inner_size([720.0, 480.0]),
        renderer,
        wgpu_options,
        ..Default::default()
    }
}

#[allow(clippy::needless_pass_by_value)]
fn run_app(
    native: eframe::NativeOptions,
    screenshot: Option<std::path::PathBuf>,
    scene: Option<crate::app::Scene>,
    demo: bool,
) -> eframe::Result<()> {
    eframe::run_native(
        APP_NAME_FA,
        native,
        Box::new(move |cc| {
            Ok(
                Box::new(crate::app::App::new(cc, demo, screenshot.clone(), scene))
                    as Box<dyn eframe::App>,
            )
        }),
    )
}

// ---------------------------------------------------------------------------
// انتخاب رندرکنندهٔ اول (بدون پرُب): override محیطی، وگرنه wgpu
// ---------------------------------------------------------------------------

#[cfg(not(target_os = "android"))]
fn pick_renderer() -> eframe::Renderer {
    match std::env::var("MGHB_RENDERER").as_deref() {
        Ok("glow") => eframe::Renderer::Glow,
        Ok("wgpu") => eframe::Renderer::Wgpu,
        _ => eframe::Renderer::Wgpu,
    }
}

// ---------------------------------------------------------------------------
// دسکتاپ
// ---------------------------------------------------------------------------

/// ورود دسکتاپ: wgpu → glow + نمایش واضح هر خطا
#[cfg(not(target_os = "android"))]
pub fn run_desktop() -> eframe::Result<()> {
    // اول از همه: ثبت کرش‌ها — مسیر گزارش در پوشهٔ موقت سیستم
    crash::install_hook();
    crash::set_log_paths(vec![std::env::temp_dir().join(crash::CRASH_LOG_NAME)]);

    let mut screenshot: Option<std::path::PathBuf> = None;
    let mut scene: Option<crate::app::Scene> = None;
    let mut demo = false;
    let args: Vec<String> = std::env::args().collect();
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--screenshot" => {
                screenshot = args.get(i + 1).map(std::path::PathBuf::from);
                i += 1;
            }
            "--demo" => demo = true,
            "--scene" => {
                if let Some(s) = args.get(i + 1).and_then(|s| crate::app::Scene::parse(s)) {
                    scene = Some(s);
                    demo = true;
                } else {
                    eprintln!(
                        "--scene نامعتبر؛ مقدارهای مجاز: dashboard|review|results|exports|settings"
                    );
                }
                i += 1;
            }
            other => eprintln!("آرگومان ناشناخته نادیده گرفته شد: {other}"),
        }
        i += 1;
    }

    // رندرکنندهٔ اول: wgpu (پیش‌فرض) یا glow با MGHB_RENDERER. پانیکِ تلاش اول «گزارش کرش»
    // نیست (fallback عادی است) → در حالت سکوت
    let first = pick_renderer();
    crash::set_silent(true);
    let attempt = run_app(make_opts(first), screenshot.clone(), scene, demo);
    crash::set_silent(false);
    match attempt {
        Ok(()) => Ok(()),
        Err(first_err) => {
            crash::push(format!(
                "رندرکنندهٔ اول ({first_err_renderer}) شکست خورد: {first_err}؛ تلاش با رندرکنندهٔ دوم …",
                first_err_renderer = if first == eframe::Renderer::Wgpu { "wgpu" } else { "glow" }
            ));
            let second = if first == eframe::Renderer::Wgpu {
                eframe::Renderer::Glow
            } else {
                eframe::Renderer::Wgpu
            };
            match run_app(make_opts(second), screenshot, scene, demo) {
                Ok(()) => Ok(()),
                Err(second_err) => {
                    let msg = format!(
                        "راه‌اندازی رابط گرافیکی ناموفق بود!\n\n\
                         رندرکنندهٔ ۱ ({}): {first_err}\n\
                         رندرکنندهٔ ۲ ({}): {second_err}\n\n\
                         راه‌حل‌های پیشنهادی:\n\
                         • درایور گرافیک را به‌روز کنید.\n\
                         • با متغیر محیطی MGHB_RENDERER=glow یا MGHB_RENDERER=wgpu رندرکننده را اجباری کنید.\n\
                         • با WGPU_BACKEND=dx12|vulkan|opengl و WGPU_POWER_PREF=low|high تنظیم کنید.\n\n\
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
///
/// نکتهٔ حیاتی: eframe روی اندروید بدون `NativeOptions.android_app` هر دو رندرکننده را
/// رد می‌کند («missing required android_app») و پروسهٔ اپ بدون پنجره زنده می‌ماند —
/// یک «شکست بی‌صدای» که در آزمون امولاتورِ قبلی مثبت کاذب داد. هر تلاش باید clone خودش
/// را بدهد چون eframe مقدار را `take()` می‌کند.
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
            std::path::PathBuf::from("/data/data/ir.kyanoosh.mghb/files")
                .join(crash::CRASH_LOG_NAME),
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

    let opts = |renderer: eframe::Renderer| {
        let mut o = make_opts(renderer);
        o.android_app = Some(app.clone());
        o
    };
    // اندروید: wgpu (backend GL/GLES 3.0+) → fallback glow
    crash::set_silent(true);
    let first = run_app(opts(eframe::Renderer::Wgpu), None, None, false);
    crash::set_silent(false);
    if let Err(err) = first {
        crash::push(format!("wgpu روی اندروید شکست خورد: {err}؛ تلاش با glow …"));
        if let Err(err2) = run_app(opts(eframe::Renderer::Glow), None, None, false) {
            let msg = format!(
                "راه‌اندازی رابط گرافیکی روی اندروید ناموفق بود!\n\n\
                 رندرکنندهٔ ۱ (wgpu): {err}\n\
                 رندرکنندهٔ ۲ (glow): {err2}\n\n\
                 این خطا در فایل گزارش ذخیره شد؛ آن را برای پشتیبانی ارسال کنید."
            );
            crash::push(&msg);
            eprintln!("خطای اجرای اندروید: {msg}");
            // هیچ خروج بی‌صدی: پیام روی صفحهٔ گوشی نمایش داده می‌شود
            crate::android::show_error(&msg);
        }
    }
}
