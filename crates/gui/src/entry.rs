//! نقطه‌های ورود مشترک: دسکتاپ (با fallback رندرکننده) و اندروید.

use crate::app::App;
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

/// ورود دسکتاپ: تجزیه آرگومان‌ها و fallback خودکار wgpu→glow
pub fn run_desktop() -> eframe::Result<()> {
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

    // اول با wgpu تلاش می‌کنیم؛ اگر درایور Vulkan/OpenGL در دسترس نبود
    // (مثلاً داخل Xvfb) به‌طور خودکار با رندرکننده glow ادامه می‌دهیم.
    match run_app(make_opts(eframe::Renderer::Wgpu), screenshot.clone(), demo, demo_pdf) {
        Ok(()) => Ok(()),
        Err(err) => {
            eprintln!("رندر wgpu در دسترس نیست ({err})؛ تلاش با glow …");
            run_app(make_opts(eframe::Renderer::Glow), screenshot, demo, demo_pdf)
        }
    }
}

/// ورود اندروید: AndroidApp باید به NativeOptions داده شود (الزام eframe/winit)
#[cfg(target_os = "android")]
pub fn run_android(app: android_activity::AndroidApp) {
    let opts = eframe::NativeOptions {
        android_app: Some(app),
        ..make_opts(eframe::Renderer::Glow)
    };
    if let Err(err) = run_app(opts, None, false, false) {
        eprintln!("خطای اجرای اندروید: {err}");
    }
}
