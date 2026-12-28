//! نقطه ورود رابط گرافیکی «مغایرت‌گیری هوشمند بانکی».
//!
//! پشتیبانی از دسکتاپ (X11/Wayland) و اندروید؛ پارامترهای خط فرمان:
//! - `--demo` : بارگذاری داده نمونه و اجرای مغایرت‌گیری در شروع
//! - `--screenshot <path>` : گرفتن اسکرین‌شات پس از ~۱.۵ ثانیه و خروج

mod app;
mod screens;
mod ui_kit;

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
) -> eframe::Result<()> {
    eframe::run_native(
        APP_NAME_FA,
        native,
        Box::new(move |cc| {
            Ok(Box::new(app::App::new(
                cc,
                demo,
                screenshot.clone(),
            )) as Box<dyn eframe::App>)
        }),
    )
}

fn main() -> eframe::Result<()> {
    let mut screenshot: Option<std::path::PathBuf> = None;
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
            other => eprintln!("آرگومان ناشناخته نادیده گرفته شد: {other}"),
        }
        i += 1;
    }

    // اول با wgpu تلاش می‌کنیم؛ اگر درایور Vulkan/OpenGL در دسترس نبود
    // (مثلاً داخل Xvfb) به‌طور خودکار با رندرکننده glow ادامه می‌دهیم.
    #[cfg(not(target_os = "android"))]
    {
        match run_app(make_opts(eframe::Renderer::Wgpu), screenshot.clone(), demo) {
            Ok(()) => return Ok(()),
            Err(err) => {
                eprintln!("رندر wgpu در دسترس نیست ({err})؛ تلاش با glow …");
            }
        }
        return run_app(make_opts(eframe::Renderer::Glow), screenshot, demo);
    }

    #[cfg(target_os = "android")]
    run_app(make_opts(eframe::Renderer::Glow), screenshot, demo)
}
